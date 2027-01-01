//! Composer's global project belongs to the invoking user. Keep project
//! dependencies, plugins and lifecycle scripts out of host maintenance.
use crate::{
    backends::{
        contract::command_path,
        util::{capture_checked_with_privilege, match_kind},
        Backend, CommandMap, CommandRequirement,
    },
    domain::{
        AllpError, AllpResult, BackendCategory, BackendSearchReport, Capability, DeveloperTarget,
        ExecutionPlan, InstalledPackage, MaintenancePlan, NativeCommand, OperationKind,
        OperationStatus, PackageCandidate, PackageDomain, PackageInfo, PrivilegeRequirement,
    },
    execution::ProcessRunner,
};
use serde::Deserialize;

pub struct PhpBackend;
const USER: PrivilegeRequirement = PrivilegeRequirement::OriginalUserRequired;
const SOURCE: &str = "Composer global repositories";
const SCOPE: &str = "global user packages";
const KIND: &str = "PHP package";

#[derive(Deserialize)]
struct Package {
    name: String,
    description: Option<String>,
    version: Option<String>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Inventory {
    Direct { installed: Vec<Package> },
    Empty([(); 0]),
}

fn parse<T: serde::de::DeserializeOwned>(output: &str) -> AllpResult<T> {
    serde_json::from_str(output).map_err(|e| AllpError::Parse {
        backend: "Composer".into(),
        message: e.to_string(),
    })
}

fn validate(name: &str) -> AllpResult<()> {
    if name.split('/').count() != 2
        || !name.split('/').all(|part| {
            part.as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return Err(AllpError::InvalidInput(
            "Composer expects a vendor/package name".into(),
        ));
    }
    Ok(())
}

impl PhpBackend {
    fn command(&self, commands: &CommandMap, action: &str) -> AllpResult<NativeCommand> {
        Ok(
            NativeCommand::new(command_path(self, commands, "composer")?)
                .args([
                    "--no-plugins",
                    "--no-scripts",
                    "--no-interaction",
                    "global",
                    action,
                ])
                .env("COMPOSER", "composer.json"),
        )
    }

    fn plan(
        &self,
        commands: &CommandMap,
        operation: OperationKind,
        name: Option<&str>,
    ) -> AllpResult<ExecutionPlan> {
        let (verb, action) = match operation {
            OperationKind::Install => ("require", "Install global PHP package"),
            OperationKind::Remove => ("remove", "Remove global PHP package"),
            OperationKind::Upgrade => ("update", "Upgrade global Composer packages"),
            _ => return Err(self.unsupported(operation.as_str())),
        };
        let mut command = self.command(commands, verb)?;
        if let Some(id) = name {
            validate(id)?;
            command = command.args(["--", id]);
        }
        Ok(ExecutionPlan {
            backend_id: self.id().into(),
            backend_name: self.display_name().into(),
            operation,
            action: action.into(),
            package_id: name.map(str::to_owned),
            source: Some(SOURCE.into()),
            scope: Some(SCOPE.into()),
            details: vec![("Composer".into(), "Plugins and scripts disabled".into())],
            command,
            privilege: USER,
            requires_root: false,
            interactive: true,
        })
    }
}

impl Backend for PhpBackend {
    fn id(&self) -> &'static str {
        "php"
    }
    fn display_name(&self) -> &'static str {
        "PHP / Composer"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["composer", "packagist"]
    }
    fn category(&self) -> BackendCategory {
        BackendCategory::Development
    }
    fn package_domains(&self) -> &'static [PackageDomain] {
        &[PackageDomain::Php]
    }
    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::Search,
            Capability::Install,
            Capability::List,
            Capability::Info,
            Capability::Remove,
            Capability::Upgrade,
        ]
    }
    fn command_requirements(&self) -> &'static [CommandRequirement] {
        &[CommandRequirement {
            key: "composer",
            alternatives: &["composer"],
        }]
    }
    fn search(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        query: &str,
    ) -> AllpResult<BackendSearchReport> {
        let output = capture_checked_with_privilege(
            self,
            runner,
            self.command(commands, "search")?
                .args(["--format=json", "--", query]),
            USER,
        )?;
        let mut candidates = Vec::new();
        for p in parse::<Vec<Package>>(&output)? {
            validate(&p.name)?;
            let kind = match_kind(&p.name, query);
            candidates.push(PackageCandidate {
                backend_id: self.id().into(),
                backend_name: self.display_name().into(),
                category: self.category(),
                domain: PackageDomain::Php,
                package_id: p.name.clone(),
                display_name: p.name,
                version: p.version,
                description: p.description,
                source: Some(SOURCE.into()),
                installers: vec!["composer".into()],
                artifact_kind: KIND.into(),
                scope: Some(SCOPE.into()),
                match_kind: kind,
                identity: PackageCandidate::infer_identity(kind, PackageDomain::Php, KIND),
                metadata: Default::default(),
            });
        }
        Ok(BackendSearchReport::complete(candidates))
    }
    fn list_installed(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
    ) -> AllpResult<Vec<InstalledPackage>> {
        let output = match capture_checked_with_privilege(
            self,
            runner,
            self.command(commands, "show")?
                .args(["--format=json", "--direct"]),
            USER,
        ) {
            Ok(output) => output,
            Err(AllpError::CommandFailed { stderr, .. })
                if stderr.contains("Composer could not find a composer.json file in") =>
            {
                return Ok(vec![])
            }
            Err(error) => return Err(error),
        };
        let Inventory::Direct { installed } = parse(&output)? else {
            return Ok(vec![]);
        };
        installed
            .into_iter()
            .map(|p| {
                validate(&p.name)?;
                Ok(InstalledPackage {
                    installer: Some("composer".into()),
                    backend_id: self.id().into(),
                    backend_name: self.display_name().into(),
                    category: self.category(),
                    domain: PackageDomain::Php,
                    package_id: p.name.clone(),
                    display_name: p.name,
                    version: p.version,
                    description: p.description,
                    source: Some(SOURCE.into()),
                    scope: Some(SCOPE.into()),
                })
            })
            .collect()
    }
    fn raw_info(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        id: &str,
    ) -> AllpResult<String> {
        validate(id)?;
        capture_checked_with_privilege(
            self,
            runner,
            self.command(commands, "show")?
                .args(["--format=json", "--all", "--", id]),
            USER,
        )
    }
    fn info(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        id: &str,
    ) -> AllpResult<PackageInfo> {
        let p: Package = parse(&self.raw_info(commands, runner, id)?)?;
        if p.name != id {
            return Err(AllpError::Parse {
                backend: self.id().into(),
                message: "unexpected Composer package identity".into(),
            });
        }
        Ok(PackageInfo {
            backend_id: self.id().into(),
            backend_name: self.display_name().into(),
            category: self.category(),
            domain: PackageDomain::Php,
            package_id: p.name.clone(),
            display_name: p.name,
            version: p.version,
            description: p.description,
            source: Some(SOURCE.into()),
            scope: Some(SCOPE.into()),
            artifact_kind: Some(KIND.into()),
            installed: None,
            extra: vec![("versions".into(), p.versions.join(", "))],
        })
    }
    fn plan_install(
        &self,
        commands: &CommandMap,
        candidate: &PackageCandidate,
    ) -> AllpResult<ExecutionPlan> {
        self.plan(
            commands,
            OperationKind::Install,
            Some(&candidate.package_id),
        )
    }
    fn plan_remove(
        &self,
        commands: &CommandMap,
        package: &InstalledPackage,
    ) -> AllpResult<ExecutionPlan> {
        self.plan(commands, OperationKind::Remove, Some(&package.package_id))
    }
    fn plan_upgrade(
        &self,
        commands: &CommandMap,
        runner: &dyn ProcessRunner,
        selector: Option<&str>,
        target: Option<DeveloperTarget>,
    ) -> AllpResult<MaintenancePlan> {
        let skip = |message: &str| MaintenancePlan {
            plans: vec![],
            records: vec![MaintenancePlan::record(
                self.id(),
                self.display_name(),
                OperationStatus::NotApplicable,
                message,
            )],
        };
        if (selector.is_none() && target.is_none())
            || target.is_some_and(|t| !t.includes(DeveloperTarget::Global))
        {
            return Ok(skip(
                "Use --from composer or --target global to upgrade global Composer packages",
            ));
        }
        if self.list_installed(commands, runner)?.is_empty() {
            return Ok(skip("No direct global Composer packages installed"));
        }
        Ok(MaintenancePlan::from_plans(vec![self.plan(
            commands,
            OperationKind::Upgrade,
            None,
        )?]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composer_accepts_only_package_names_and_known_inventory_formats() {
        for id in [
            "--help",
            "foo",
            "vendor/-bad",
            "vendor/pkg:dev-main",
            "vendor/*",
            "a/b/c",
        ] {
            assert!(validate(id).is_err());
        }
        assert!(validate("friendsofphp/php-cs-fixer").is_ok());
        assert!(parse::<Inventory>("[]").is_ok());
        assert!(parse::<Inventory>(r#"{"installed":[]}"#).is_ok());
        assert!(parse::<Inventory>(r#"{"unexpected":[]}"#).is_err());
    }
}
