use crate::{
    domain::{
        AllpError, AllpResult, BackendCategory, BackendOperationRecord, BackendSearchReport,
        Capability, DeveloperTarget, ExecutionPlan, InstalledPackage, MaintenancePlan,
        NativeCommand, PackageCandidate, PackageDomain, PackageInfo, RuntimePrivilegeContext,
    },
    execution::ProcessRunner,
    platform::PlatformContext,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};

pub type CommandMap = BTreeMap<String, PathBuf>;

#[derive(Debug, Clone)]
pub enum InstallPreflight {
    Continue,
    UseCandidate {
        candidate: Box<PackageCandidate>,
        warnings: Vec<InstallPreflightWarning>,
    },
    AlreadyInstalled {
        package_id: String,
        installed_version: Option<String>,
        candidate_version: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct InstallPreflightWarning {
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct InstallPreflightStatus {
    pub stage: String,
    pub command: NativeCommand,
    pub display_command: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallPreflightRecovery {
    RetryValidation,
    RetrySearch,
    TryAlternativeInstallers,
    Cancelled,
}

const SYSTEM_DOMAINS: &[PackageDomain] = &[PackageDomain::System];
const UNIVERSAL_DOMAINS: &[PackageDomain] = &[PackageDomain::Universal];
const DEVELOPMENT_DOMAINS: &[PackageDomain] = &[
    PackageDomain::Homebrew,
    PackageDomain::Python,
    PackageDomain::Node,
    PackageDomain::Rust,
    PackageDomain::Go,
    PackageDomain::Php,
];

#[derive(Debug, Clone, Copy)]
pub struct CommandRequirement {
    pub key: &'static str,
    pub alternatives: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendOperationCapability {
    MetadataRefresh,
    InstalledPackageUpgrade,
    CombinedRefreshAndUpgrade,
    SelfUpdate,
    Unsupported,
}

pub trait Backend: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn category(&self) -> BackendCategory;
    fn capabilities(&self) -> &'static [Capability];
    fn command_requirements(&self) -> &'static [CommandRequirement];
    fn optional_command_requirements(&self) -> &'static [CommandRequirement] {
        &[]
    }
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }
    fn package_domains(&self) -> &'static [PackageDomain] {
        match self.category() {
            BackendCategory::System => SYSTEM_DOMAINS,
            BackendCategory::Universal => UNIVERSAL_DOMAINS,
            BackendCategory::Development => DEVELOPMENT_DOMAINS,
        }
    }

    /// Return a user-facing reason when this backend must not be used on the
    /// detected host platform. Discovery reports the backend as unavailable
    /// instead of exposing unsafe native commands for that platform.
    fn platform_incompatibility(&self, _platform: &PlatformContext) -> Option<String> {
        None
    }

    fn has_capability(&self, capability: Capability) -> bool {
        self.capabilities().contains(&capability)
    }

    fn operation_capability(&self, capability: Capability) -> BackendOperationCapability {
        match capability {
            Capability::Update if self.has_capability(Capability::Update) => {
                BackendOperationCapability::MetadataRefresh
            }
            Capability::Upgrade if self.has_capability(Capability::Upgrade) => {
                BackendOperationCapability::InstalledPackageUpgrade
            }
            _ => BackendOperationCapability::Unsupported,
        }
    }

    fn operation_not_applicable_message(
        &self,
        capability: Capability,
        operation_capability: BackendOperationCapability,
    ) -> String {
        let operation = capability.label().to_ascii_lowercase();
        match operation_capability {
            BackendOperationCapability::Unsupported => format!("{operation} is not supported"),
            BackendOperationCapability::MetadataRefresh => {
                format!("{operation} only refreshes metadata for this backend")
            }
            BackendOperationCapability::InstalledPackageUpgrade => {
                format!("{operation} only upgrades installed packages for this backend")
            }
            BackendOperationCapability::CombinedRefreshAndUpgrade => {
                format!("{operation} is handled as a combined refresh and upgrade operation")
            }
            BackendOperationCapability::SelfUpdate => {
                format!("{operation} is handled by Allp self-update")
            }
        }
    }

    fn requires_metadata_refresh_before_upgrade(&self) -> bool {
        false
    }

    /// Other backend plans that must succeed first when included in the same
    /// maintenance run. Explicitly selecting this backend does not add them.
    fn maintenance_dependencies(&self, _capability: Capability) -> &'static [&'static str] {
        &[]
    }

    /// Preserve native review prompts/editors instead of placing them inside
    /// the live dashboard.
    fn maintenance_requires_terminal(&self) -> bool {
        false
    }

    /// Delay upgrade inspection until a required metadata refresh has executed successfully.
    fn plan_upgrade_after_metadata_refresh(&self) -> bool {
        false
    }

    /// Apply a backend-native noninteractive flag after Allp authorization.
    fn authorize_noninteractive(&self, _plan: &mut ExecutionPlan) {}

    fn probe(&self, _commands: &CommandMap, _runner: &dyn ProcessRunner) -> AllpResult<()> {
        Ok(())
    }

    fn search(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _query: &str,
    ) -> AllpResult<BackendSearchReport> {
        Err(self.unsupported("search"))
    }

    fn plan_search_prerequisite(
        &self,
        _commands: &CommandMap,
    ) -> AllpResult<Option<ExecutionPlan>> {
        Ok(None)
    }

    fn verify_search_prerequisite(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
    ) -> AllpResult<bool> {
        Ok(false)
    }

    fn list_installed(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
    ) -> AllpResult<Vec<InstalledPackage>> {
        Err(self.unsupported("list"))
    }

    fn list_installed_with_selector(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        _selector: Option<&str>,
    ) -> AllpResult<Vec<InstalledPackage>> {
        self.list_installed(commands, runner)
    }

    fn info(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _package_id: &str,
    ) -> AllpResult<PackageInfo> {
        Err(self.unsupported("info"))
    }

    fn raw_info(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _package_id: &str,
    ) -> AllpResult<String> {
        Err(self.unsupported("raw info"))
    }

    fn preflight_plan_install(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _candidate: &PackageCandidate,
    ) -> AllpResult<InstallPreflight> {
        Ok(InstallPreflight::Continue)
    }

    fn install_preflight_status(
        &self,
        _commands: &CommandMap,
        _candidate: &PackageCandidate,
    ) -> AllpResult<Option<InstallPreflightStatus>> {
        Ok(None)
    }

    fn recover_install_preflight_failure(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _candidate: &PackageCandidate,
        error: AllpError,
        _no_interactive: bool,
    ) -> AllpResult<InstallPreflightRecovery> {
        Err(error)
    }

    /// Coalesce equivalent choices for installs without an explicit installation target.
    fn filter_default_install_candidates(&self, _candidates: &mut Vec<PackageCandidate>) {}

    fn plan_install(
        &self,
        _commands: &CommandMap,
        _candidate: &PackageCandidate,
    ) -> AllpResult<ExecutionPlan> {
        Err(self.unsupported("install"))
    }

    fn preflight_install(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _candidate: &PackageCandidate,
        _context: &RuntimePrivilegeContext,
    ) -> AllpResult<()> {
        Ok(())
    }

    /// Revalidate backend runtime identity immediately before a mutating plan is spawned.
    fn validate_before_execution(
        &self,
        _plan: &ExecutionPlan,
        _runner: &dyn ProcessRunner,
        _context: &RuntimePrivilegeContext,
    ) -> AllpResult<()> {
        Ok(())
    }

    /// Starts optional, read-only progress reporting for an interactive maintenance plan.
    fn watch_maintenance_progress(
        &self,
        _plan: &ExecutionPlan,
    ) -> Option<Receiver<Option<String>>> {
        None
    }

    fn classify_execution_failure(
        &self,
        _plan: &ExecutionPlan,
        _status: &crate::execution::ProcessStatus,
        _command: &str,
    ) -> Option<AllpError> {
        None
    }

    fn classify_execution_success(
        &self,
        _plan: &ExecutionPlan,
        _status: &crate::execution::ProcessStatus,
        _command: &str,
    ) -> Option<Vec<BackendOperationRecord>> {
        None
    }

    fn post_execution_verification(
        &self,
        _plan: &ExecutionPlan,
        _runner: &dyn ProcessRunner,
    ) -> AllpResult<Option<BackendOperationRecord>> {
        Ok(None)
    }

    fn plan_remove(
        &self,
        _commands: &CommandMap,
        _package: &InstalledPackage,
    ) -> AllpResult<ExecutionPlan> {
        Err(self.unsupported("remove"))
    }

    fn plan_update(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _selector: Option<&str>,
        _target: Option<DeveloperTarget>,
    ) -> AllpResult<MaintenancePlan> {
        Err(self.unsupported("update"))
    }

    fn plan_upgrade(
        &self,
        _commands: &CommandMap,
        _runner: &dyn ProcessRunner,
        _selector: Option<&str>,
        _target: Option<DeveloperTarget>,
    ) -> AllpResult<MaintenancePlan> {
        Err(self.unsupported("upgrade"))
    }

    fn unsupported(&self, operation: &str) -> AllpError {
        AllpError::UnsupportedOperation {
            backend: self.display_name().to_owned(),
            operation: operation.to_owned(),
        }
    }
}

pub fn backend_matches_filter(backend: &dyn Backend, filter: &str) -> bool {
    backend.id().eq_ignore_ascii_case(filter)
        || backend
            .aliases()
            .iter()
            .any(|alias| alias.eq_ignore_ascii_case(filter))
}

pub fn command_path<'a>(
    backend: &dyn Backend,
    commands: &'a CommandMap,
    key: &str,
) -> AllpResult<&'a Path> {
    commands
        .get(key)
        .map(PathBuf::as_path)
        .ok_or_else(|| AllpError::BackendNotDetected(format!("{} ({key})", backend.id())))
}
