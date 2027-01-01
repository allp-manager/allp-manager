mod compact;

use crate::{
    cli::MaintenanceTui,
    diagnostics::DoctorReport,
    discovery::{DetectionState, DiscoveryReport},
    domain::{
        BackendCategory, BackendIssue, ExecutionPlan, InstalledPackage, MatchKind,
        MultiOperationReport, NativeCommand, PackageCandidate, PackageInfo, ResultSection,
        RuntimePrivilegeContext, SearchReport, SearchScope,
    },
    execution::{
        render_execution_plan_with_context, render_execution_plan_with_privilege_session,
        render_native_argv, render_native_command,
    },
    self_update::{SelfUpdateCheck, UpdateAuthority, UpdateAvailability},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    path::Path,
};

#[derive(Debug, Clone)]
pub struct Renderer {
    color: bool,
    json: bool,
    verbose: u8,
    inline: bool,
    interactive: bool,
}

impl Renderer {
    pub fn new(no_color: bool, json: bool) -> Self {
        Self {
            color: !no_color
                && !json
                && io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var("TERM")
                    .map(|term| term != "dumb")
                    .unwrap_or(true),
            json,
            verbose: 0,
            inline: false,
            interactive: false,
        }
    }

    pub fn with_verbose(mut self, verbose: u8) -> Self {
        self.verbose = verbose;
        self
    }

    pub(crate) fn with_inline_style(mut self, enabled: bool) -> Self {
        self.interactive = enabled && !self.json;
        self.inline =
            enabled && self.color && io::stdin().is_terminal() && io::stderr().is_terminal();
        self
    }

    pub(crate) fn menu_color(&self) -> Option<bool> {
        (self.interactive && super::picker::available()).then_some(self.color)
    }

    pub(crate) fn browse(
        &self,
        title: &str,
        items: impl FnOnce() -> Vec<serde_json::Value>,
    ) -> crate::domain::AllpResult<super::picker::Browse> {
        if let Some(color) = self.menu_color().filter(|_| self.verbose == 0) {
            return super::picker::browse(title, items(), color);
        }
        Ok(super::picker::Browse::Classic)
    }

    pub(crate) fn color(&self) -> bool {
        self.color
    }

    pub fn json(&self) -> bool {
        self.json
    }
    pub fn spinner_enabled(&self) -> bool {
        self.color && !self.json
    }

    /// Starts the single-line maintenance progress display only when it can
    /// safely remain a human-facing presentation layer. JSON, redirected
    /// streams, noninteractive execution, and `TERM=dumb` retain the established
    /// plain output contract.
    pub fn maintenance_tui(
        &self,
        operation: &str,
        total: usize,
        no_interactive: bool,
        no_tui: bool,
    ) -> Option<MaintenanceTui> {
        let terminal_supported = io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && io::stderr().is_terminal()
            && std::env::var("TERM")
                .map(|term| term != "dumb")
                .unwrap_or(true);
        (!self.json && !no_interactive && !no_tui && terminal_supported)
            .then(|| MaintenanceTui::new(operation, total, self.color))
    }

    pub fn phase(&self, label: &str) {
        if !self.json && !self.compact() {
            println!("\n{}", self.heading(label));
        }
    }

    pub fn doctor(&self, report: &DoctorReport) {
        if self.json {
            self.render_json(report);
            return;
        }
        self.report_title("Allp Doctor", &report.allp_version);
        self.report_section("Platform");
        println!("  OS: {}", report.platform.os.label());
        if let Some(distribution) = &report.platform.distribution {
            println!(
                "  Distribution: {} ({})",
                distribution.name, distribution.id
            );
        }
        println!("  Architecture: {}", report.platform.architecture.as_str());
        println!(
            "  libc: {}",
            report
                .platform
                .libc
                .map(|libc| libc.as_str())
                .unwrap_or("not applicable")
        );
        println!("  WSL: {}", yes_no(report.platform.is_wsl));
        println!("  Container: {}", yes_no(report.platform.is_container));
        println!("  Current user: {}", report.platform.current_user.name);
        println!("  Root: {}", yes_no(report.platform.is_root));
        if let Some(user) = &report.platform.original_user {
            println!("  Original user: {}", user.name);
        }
        self.report_section("Allp");
        println!("  Version: {}", report.allp_version);
        println!("  Path: {}", report.platform.current_executable.display());
        println!(
            "  Path writable: {}",
            yes_no(report.platform.executable_writable)
        );
        if let Some(owner) = &report.platform.executable_owner {
            println!("  Path owner: {}", owner.name);
        }
        println!(
            "  Release target: {}",
            report
                .compatible_release_target
                .as_deref()
                .unwrap_or("unsupported")
        );
        println!("  Update source: {}", report.github_repository);
        println!(
            "  Update source status: {}",
            report.github_update_source_status
        );
        match &report.update_authority {
            UpdateAuthority::AllpSelfUpdate => {
                println!("  Update authority: Allp self-update");
            }
            UpdateAuthority::NativePackageManager {
                manager,
                package_id,
            } => {
                println!("  Update authority: {manager} package `{package_id}`");
            }
        }
        self.report_section("Paths");
        println!("  Cache: {}", report.platform.cache_dir.display());
        println!("  State: {}", report.platform.state_dir.display());
        println!("  Config: {}", report.platform.config_dir.display());
        if let Some(snap_socket) = &report.snap_socket {
            self.report_section("Snap");
            println!("  Socket: {}", snap_socket.path);
            println!("  Exists: {}", yes_no(snap_socket.exists));
            println!(
                "  Reachable: {}",
                snap_socket.reachable.map(yes_no).unwrap_or("not tested")
            );
            if let Some(reason) = &snap_socket.reason {
                println!("  Reason: {reason}");
            }
        }
        if let Some(flatpak) = &report.flatpak {
            self.report_section("Flatpak");
            println!("  Status: {}", flatpak.status);
            println!("  Configured remotes: {}", flatpak.remotes.len());
            for remote in &flatpak.remotes {
                println!(
                    "    {}{}",
                    remote.name,
                    remote
                        .url
                        .as_ref()
                        .map(|url| format!(" · {url}"))
                        .unwrap_or_default()
                );
            }
            if let Some(reason) = &flatpak.reason {
                println!("  Reason: {reason}");
            }
        }
        if let Some(discovery) = &report.homebrew {
            self.report_section("Homebrew");
            println!("  Discovery attempts:");
            for attempt in &discovery.attempts {
                println!("    {}:", attempt.source.label());
                if let Some(executable) = &attempt.executable {
                    println!("      Candidate: {}", executable.display());
                }
                println!("      Status: {}", attempt.status.label());
                if let Some(message) = &attempt.message {
                    println!("      Detail: {message}");
                }
            }
            if let Some(installation) = discovery.state.installation() {
                println!(
                    "  Selected executable: {}",
                    installation.executable.display()
                );
                println!(
                    "  Resolved executable: {}",
                    installation.resolved_executable.display()
                );
                println!("  Version: {}", installation.version);
                println!("  Prefix: {}", installation.prefix.display());
                println!("  Owner: {}", installation.owner.name);
                if let Some(uid) = installation.owner.uid {
                    println!("  Owner uid: {uid}");
                }
                println!("  Backend: Ready");
            } else if let Some(problem) = discovery.state.problem() {
                println!("  Backend: Installed but unavailable");
                println!("  Reason: {}", problem.message);
            } else {
                println!("  Backend: Not installed");
            }
        }
        self.report_section("Executables");
        for executable in &report.executables {
            println!(
                "  {:<10} {:<12} {}",
                executable.name,
                executable.status,
                executable.path.as_deref().unwrap_or("not found")
            );
        }
        self.report_section("Backends");
        for backend in &report.backends {
            println!(
                "  {:<12} {}{}",
                backend.backend_name,
                backend.state.label(),
                backend
                    .message
                    .as_ref()
                    .map(|message| format!(" · {message}"))
                    .unwrap_or_default()
            );
        }
    }

    pub fn self_update_check(&self, check: &SelfUpdateCheck) {
        if self.json {
            #[derive(Serialize)]
            struct JsonCheck<'a> {
                schema_version: u8,
                command: &'static str,
                complete: bool,
                update_authority: UpdateAuthority,
                current_version: String,
                current_base_version: String,
                current_build_revision: u64,
                current_commit: &'a str,
                status: &'a str,
                available_version: Option<String>,
                available_commit: Option<&'a str>,
                target: &'a Option<String>,
                asset: Option<&'a str>,
                install_path: String,
                message: &'a Option<String>,
            }
            self.render_json(&JsonCheck {
                schema_version: 2,
                command: "self-update",
                complete: true,
                update_authority: UpdateAuthority::AllpSelfUpdate,
                current_version: check.current_build.display_version(),
                current_base_version: check.current_version.to_string(),
                current_build_revision: check.current_build.build_revision,
                current_commit: &check.current_build.git_commit,
                status: update_availability_label(check.availability),
                available_version: check.release.as_ref().map(|release| {
                    release
                        .build_identity
                        .as_ref()
                        .map(|identity| identity.display_version())
                        .unwrap_or_else(|| release.version.to_string())
                }),
                available_commit: check
                    .release
                    .as_ref()
                    .and_then(|release| release.build_identity.as_ref())
                    .map(|identity| identity.git_commit.as_str()),
                target: &check.target,
                asset: check.asset.as_ref().map(|asset| asset.archive.as_str()),
                install_path: check.install_path.display().to_string(),
                message: &check.message,
            });
            return;
        }
        match check.availability {
            UpdateAvailability::Available => {
                let release = check.release.as_ref().expect("available release");
                let asset = check.asset.as_ref().expect("available asset");
                if self.compact() {
                    let version = release
                        .build_identity
                        .as_ref()
                        .map(|b| b.display_version())
                        .unwrap_or_else(|| release.version.to_string());
                    println!(
                        "{} Allp {} → {}  {}",
                        self.warning("↗"),
                        check.current_build.display_version(),
                        self.success(&version),
                        self.warning("Update available")
                    );
                    println!(
                        "  {}  {}",
                        self.muted("Binary"),
                        check.install_path.display()
                    );
                    return;
                }
                println!("{}", self.heading("Allp Update Available"));
                println!(
                    "\nCurrent version:\n  {}",
                    check.current_build.display_version()
                );
                println!(
                    "\nAvailable version:\n  {}",
                    release
                        .build_identity
                        .as_ref()
                        .map(|identity| identity.display_version())
                        .unwrap_or_else(|| release.version.to_string())
                );
                if let Some(remote) = &release.build_identity {
                    println!(
                        "\nChanges:\n  {} → {}",
                        check.current_build.git_commit, remote.git_commit
                    );
                }
                println!(
                    "\nTarget:\n  {}",
                    check.target.as_deref().unwrap_or("unsupported")
                );
                println!("\nAsset:\n  {}", asset.archive);
                println!("\nInstall path:\n  {}", check.install_path.display());
            }
            UpdateAvailability::UpToDate => {
                println!(
                    "Allp {} is up to date.",
                    check.current_build.display_version()
                );
                if let Some(message) = &check.message {
                    println!("  {message}");
                }
            }
            UpdateAvailability::LocalAhead => {
                println!(
                    "Allp {} is newer than the latest build in the selected channel.",
                    check.current_build.display_version()
                );
                println!(
                    "{}",
                    check
                        .message
                        .as_deref()
                        .unwrap_or("No downgrade will be performed.")
                );
            }
            UpdateAvailability::Offline => {
                println!("Allp self-update check skipped in offline mode.");
            }
            UpdateAvailability::UnsupportedTarget | UpdateAvailability::UpdaterTooOld => {
                println!(
                    "Allp self-update unavailable: {}",
                    check.message.as_deref().unwrap_or("unsupported release")
                );
            }
        }
    }

    pub fn self_update_managed(&self, authority: &UpdateAuthority, install_path: &Path) {
        let Some((manager, package_id)) = authority.native_manager() else {
            return;
        };
        let message = format!(
            "Allp is owned by {manager} package `{package_id}`. Built-in replacement is disabled; update it through the package source that installed it."
        );
        if self.json {
            #[derive(Serialize)]
            struct ManagedCheck<'a> {
                schema_version: u8,
                command: &'static str,
                complete: bool,
                status: &'static str,
                update_authority: &'a UpdateAuthority,
                install_path: String,
                message: &'a str,
            }
            self.render_json(&ManagedCheck {
                schema_version: 2,
                command: "self-update",
                complete: true,
                status: "managed_externally",
                update_authority: authority,
                install_path: install_path.display().to_string(),
                message: &message,
            });
        } else {
            println!("{message}");
        }
    }

    #[cfg(test)]
    fn with_color_for_test(color: bool, json: bool) -> Self {
        Self {
            color,
            json,
            verbose: 0,
            inline: false,
            interactive: false,
        }
    }

    pub fn render_json<T: Serialize + ?Sized>(&self, value: &T) {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_owned())
        );
    }

    pub fn render_json_envelope<T, I>(&self, command: &str, complete: bool, results: &T, issues: &I)
    where
        T: Serialize + ?Sized,
        I: Serialize + ?Sized,
    {
        #[derive(Serialize)]
        struct Envelope<'a, T: Serialize + ?Sized, I: Serialize + ?Sized> {
            schema_version: u8,
            command: &'a str,
            complete: bool,
            results: &'a T,
            issues: &'a I,
        }

        self.render_json(&Envelope {
            schema_version: 2,
            command,
            complete,
            results,
            issues,
        });
    }

    pub fn detection(&self, report: &DiscoveryReport, verbose: bool) {
        if self.json {
            let issues: &[BackendIssue] = &[];
            self.render_json_envelope("detect", true, &report.entries, &issues);
            return;
        }

        if verbose {
            self.detection_verbose(report);
            return;
        }

        let ready = report
            .entries
            .iter()
            .filter(|e| e.state == DetectionState::Ready)
            .count();
        self.report_title("Package Managers", &format!("{ready} ready"));
        for category in [
            BackendCategory::System,
            BackendCategory::Universal,
            BackendCategory::Development,
        ] {
            let entries: Vec<_> = report
                .entries
                .iter()
                .filter(|entry| entry.category == category)
                .collect();
            if entries.is_empty() {
                continue;
            }
            println!("\n{}", self.subheading(category.manager_label()));
            for entry in entries {
                let (symbol, state) = match entry.state {
                    DetectionState::Ready => (self.success("✔"), entry.state.label()),
                    DetectionState::NotFound => (self.muted("✖"), "Not installed"),
                    DetectionState::FoundButUnavailable
                    | DetectionState::FoundButUnconfigured
                    | DetectionState::UnsupportedVersion
                    | DetectionState::ProbeFailed => (self.warning("⚠"), entry.state.label()),
                };
                println!("{symbol} {:<10} {state}", entry.backend_name);
                if entry.state != DetectionState::NotFound {
                    if let Some(message) = &entry.message {
                        println!("  {message}");
                    }
                }
            }
        }
    }

    pub fn driver_report(&self, command: &str, report: &crate::drivers::DriverReport) {
        if self.json {
            self.render_json_envelope(command, report.complete, report, &report.issues);
            return;
        }

        self.report_title(
            "Hardware Drivers",
            &format!("{} applicable", report.available.len()),
        );
        println!("Tool: {}", report.tool);
        if report.devices.is_empty() {
            println!("\nNo hardware devices requiring an additional driver were reported.");
        } else {
            println!("\nDevices");
            for device in &report.devices {
                let name = device
                    .model
                    .as_deref()
                    .or(device.vendor.as_deref())
                    .unwrap_or("Unknown device");
                println!("  {name}");
                println!("    Path: {}", device.path);
                for recommendation in &device.recommendations {
                    let mut labels = Vec::new();
                    if recommendation.recommended {
                        labels.push("recommended");
                    }
                    if recommendation.third_party {
                        labels.push("third-party");
                    }
                    if recommendation.free {
                        labels.push("free");
                    }
                    let suffix = if labels.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", labels.join(", "))
                    };
                    println!("    Driver: {}{}", recommendation.package, suffix);
                }
            }
        }

        if !report.hardware.is_empty() {
            println!("\nKernel hardware audit");
            for device in &report.hardware {
                let status = match device.status.as_str() {
                    "driver_loaded" => self.success("driver loaded"),
                    "module_available_not_loaded" => self.warning("module not bound"),
                    "driver_missing" => self.warning("driver missing"),
                    _ => self.muted("not applicable"),
                };
                let driver = device
                    .driver
                    .as_deref()
                    .map_or_else(|| "none".to_owned(), str::to_owned);
                println!(
                    "  {:<18} {:<24} {} (driver: {})",
                    device.source, device.path, status, driver
                );
            }
        }
        self.driver_summary(report);
    }

    pub(crate) fn driver_summary(&self, report: &crate::drivers::DriverReport) {
        for finding in &report.findings {
            let packages = if finding.suggested_packages.is_empty() {
                "no proven package mapping".to_owned()
            } else {
                finding.suggested_packages.join(", ")
            };
            let package_mode = if finding.automatic_install {
                "auto-installable"
            } else {
                "suggested only"
            };
            eprintln!(
                "{} {} {}: {} [{}: {}]",
                self.warning("⚠"),
                finding.kind,
                finding.path,
                finding.message,
                package_mode,
                packages
            );
        }

        println!(
            "\nRecommended drivers: {}",
            if report.recommended.is_empty() {
                "none found".to_owned()
            } else {
                report.recommended.join(", ")
            }
        );
        if !report.available.is_empty() {
            println!("Applicable packages: {}", report.available.join(", "));
        }
        for issue in &report.issues {
            eprintln!("{} {}: {}", self.warning("⚠"), issue.stage, issue.message);
        }
    }

    fn detection_verbose(&self, report: &DiscoveryReport) {
        println!("{}", self.heading("Package Managers"));
        for entry in &report.entries {
            println!("\n{}", self.subheading(&entry.backend_name));
            println!("Status: {}", entry.state.label());
            let capabilities = entry
                .capabilities
                .iter()
                .map(|capability| capability.label())
                .collect::<Vec<_>>()
                .join(", ");
            println!("Capabilities: {capabilities}");
            if entry.commands.is_empty() {
                println!("Commands: none resolved");
            } else {
                println!("Commands:");
                for (key, path) in &entry.commands {
                    println!("  {key:<11} {path}");
                }
            }
            if let Some(discovery) = &entry.homebrew {
                println!("Discovery attempts:");
                for attempt in &discovery.attempts {
                    let candidate = attempt
                        .executable
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "none".to_owned());
                    println!(
                        "  {:<32} {:<11} {}",
                        attempt.source.label(),
                        attempt.status.label(),
                        candidate
                    );
                    if let Some(message) = &attempt.message {
                        println!("    {message}");
                    }
                }
                if let Some(installation) = discovery.state.installation() {
                    println!("Selected executable: {}", installation.executable.display());
                    println!(
                        "Resolved executable: {}",
                        installation.resolved_executable.display()
                    );
                    println!("Version: {}", installation.version);
                    println!("Prefix: {}", installation.prefix.display());
                    println!("Owner: {}", installation.owner.name);
                }
            }
            println!(
                "Probe: {}",
                if entry.state == DetectionState::Ready {
                    "Passed"
                } else {
                    "Not ready"
                }
            );
            if let Some(message) = &entry.message {
                println!("Message: {message}");
            }
            if !entry.missing.is_empty() {
                println!("Missing: {}", entry.missing.join(", "));
            }
        }
    }

    pub fn detected_summary(&self, report: &DiscoveryReport) {
        if self.json {
            return;
        }
        let ready: Vec<_> = report
            .entries
            .iter()
            .filter(|entry| entry.state == DetectionState::Ready)
            .map(|entry| entry.backend_name.as_str())
            .collect();
        if ready.is_empty() {
            println!(
                "{} No supported package managers detected.",
                self.warning("⚠")
            );
        } else {
            println!("{} Detected: {}", self.info_style("ℹ"), ready.join(", "));
        }
    }

    pub fn environment_scan(
        &self,
        report: &DiscoveryReport,
        _operation: &str,
        selected: &[String],
    ) {
        if self.json || self.compact() {
            return;
        }
        let ready: Vec<_> = report
            .entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.state,
                    DetectionState::Ready | DetectionState::FoundButUnconfigured
                )
            })
            .map(|entry| entry.backend_name.as_str())
            .collect();
        println!("{}", self.heading("Environment Scan"));
        if ready.is_empty() {
            println!("Detected tools: none");
        } else {
            println!("Detected tools: {}", ready.join(", "));
        }
        println!("Update checks also depend on network access and prerequisites.");
        if selected.is_empty() {
            println!("Selected for execution: none");
        } else {
            println!("Selected for execution: {}", selected.join(", "));
        }
    }

    pub fn maintenance_preflight(&self, records: &[crate::domain::BackendOperationRecord]) {
        if self.json {
            return;
        }
        let failures = records
            .iter()
            .filter(|record| record.status.is_failure() && record.command.is_none())
            .collect::<Vec<_>>();
        if failures.is_empty() {
            return;
        }
        println!("\n{}", self.heading("Checks needing attention"));
        let width = failures
            .iter()
            .map(|record| record.backend_name.len())
            .max()
            .unwrap_or(15)
            .max(15);
        for record in failures {
            self.maintenance_record(record, width, self.verbose > 0);
        }
        println!("These checks did not schedule an upgrade. Other planned targets can continue.");
    }

    fn maintenance_record(
        &self,
        record: &crate::domain::BackendOperationRecord,
        width: usize,
        verbose: bool,
    ) {
        let marker = self.status_marker(&record.status);
        let label = if matches!(record.status, crate::domain::OperationStatus::Failed)
            && record.command.is_none()
        {
            "Check failed"
        } else {
            record.status.label()
        };
        let message = record.message.as_deref().map(strip_status_prefix);
        let mut lines = message.unwrap_or("").lines();
        if let Some(first) = lines.next() {
            println!("{marker} {:<width$} {label} · {first}", record.backend_name);
        } else {
            println!("{marker} {:<width$} {label}", record.backend_name);
        }
        let details = lines.collect::<Vec<_>>();
        let limit = if verbose { details.len() } else { 5 };
        for line in details.iter().take(limit) {
            println!("    {line}");
        }
        if details.len() > limit {
            println!("    More details available with --verbose.");
        }
        if verbose {
            if let Some(action) = &record.action {
                println!("    Action: {action}");
            }
            if let Some(command) = &record.command {
                println!("    Command: {command}");
            }
        }
    }

    pub fn maintenance_title(&self, operation: &str, dry_run: bool) {
        if self.json {
            return;
        }
        let suffix = if dry_run { " · Dry Run" } else { "" };
        println!(
            "{}",
            self.heading(&format!("Allp {}{suffix}", title_case(operation)))
        );
    }

    pub fn planned_operations(&self, plans: &[ExecutionPlan], context: &RuntimePrivilegeContext) {
        if self.json {
            return;
        }
        let heading = if plans.len() == 1 {
            "Planned Operation"
        } else {
            "Planned Operations"
        };
        println!("\n{}", self.heading(heading));
        if plans.is_empty() {
            println!("  No commands scheduled.");
            return;
        }
        for (index, plan) in plans.iter().enumerate() {
            if self.inline {
                println!(
                    "  {} {}  {}",
                    self.success("◆"),
                    self.bold(&plan.backend_name),
                    plan.action
                );
                let field = |key: &str, value: &str| {
                    println!(
                        "  {}  {}  {}",
                        self.muted("│"),
                        self.muted(&format!("{key:<11}")),
                        value
                    )
                };
                if let Some(package) = &plan.package_id {
                    field("Package", package);
                }
                if let Some(source) = &plan.source {
                    field("Source", source);
                }
                if let Some(scope) = &plan.scope {
                    field("Target", scope);
                }
                for (key, value) in &plan.details {
                    field(key, value);
                }
                field("Privilege", plan.privilege.label(context));
                println!(
                    "  {}  {} {}",
                    self.muted("╰"),
                    self.warning("$"),
                    self.info_style(&render_execution_plan_with_context(plan, context))
                );
                continue;
            }
            if plans.len() > 1 {
                println!("\n{}. {}", index + 1, self.bold(&plan.backend_name));
            } else {
                println!("\n{}", self.bold(&plan.backend_name));
            }
            println!("   Action: {}", plan.action);
            if let Some(package_id) = &plan.package_id {
                println!("   Package: {package_id}");
            }
            if let Some(source) = &plan.source {
                println!("   Source: {source}");
            }
            if let Some(scope) = &plan.scope {
                println!("   Target: {scope}");
            }
            for (key, value) in &plan.details {
                println!("   {key}: {value}");
            }
            println!(
                "   Command: {}",
                render_execution_plan_with_context(plan, context)
            );
            println!("   Privilege: {}", plan.privilege.label(context));
        }
    }

    pub fn privilege_notice(
        &self,
        plans: &[ExecutionPlan],
        no_interactive: bool,
        context: &RuntimePrivilegeContext,
        root_context_notice_shown: bool,
    ) {
        if self.json {
            return;
        }
        let root_required = plans
            .iter()
            .any(|plan| plan.privilege.requires_sudo(context));
        let direct_root = plans.iter().any(|plan| {
            plan.privilege == crate::domain::PrivilegeRequirement::RootRequired && context.is_root()
        });
        let original_user = plans
            .iter()
            .any(|plan| plan.privilege.requires_original_user(context));
        if !root_required && !direct_root && !original_user {
            return;
        }
        let _ = io::stdout().flush();
        if root_required && no_interactive {
            eprintln!(
                "{} Allp is running as your normal user. Root-required native child commands would be elevated after confirmation.",
                self.warning("⚠")
            );
        } else if root_required {
            eprintln!(
                "\n{} Administrator access is required for selected operations.\nAllp itself is running as your normal user.\nAllp validates sudo once after confirmation and before live execution begins.\nOnly the native child commands listed above will be elevated.",
                self.warning("⚠")
            );
        } else if direct_root && !root_context_notice_shown {
            eprintln!(
                "{} Allp is running with administrator privileges. Root-required system operations will run directly.",
                self.warning("⚠")
            );
        }
        if original_user {
            eprintln!(
                "{} User-scoped operations will run as the original sudo user.",
                self.info_style("ℹ")
            );
        }
    }

    pub fn runtime_context_notice(&self, context: &RuntimePrivilegeContext) {
        if self.json || !context.is_root() {
            return;
        }
        eprintln!(
            "{} Allp is running with administrator privileges.\n  System operations may run directly as root.\n  User-scoped operations will run as the original user when possible.",
            self.warning("⚠")
        );
    }

    pub fn search(&self, report: &SearchReport) {
        if self.json {
            #[derive(Serialize)]
            struct SearchResults<'a> {
                query: &'a str,
                effective_scope: SearchScope,
                candidates: &'a [PackageCandidate],
                groups: &'a [crate::domain::CandidateGroup],
                backends: &'a [crate::domain::SearchBackendSummary],
            }
            let results = SearchResults {
                query: &report.query,
                effective_scope: report.effective_scope,
                candidates: &report.candidates,
                groups: &report.groups,
                backends: &report.backend_summaries,
            };
            self.render_json_envelope("search", report.complete, &results, &report.issues);
            return;
        }

        if report.candidates.is_empty() {
            println!("No packages found for '{}'.", report.query);
        } else {
            println!("{}", self.heading("Search Results"));
            self.candidates(&report.candidates, &report.groups, report.effective_scope);
        }

        self.search_diagnostics(report);
    }

    pub(crate) fn search_diagnostics(&self, report: &SearchReport) {
        for issue in &report.issues {
            eprintln!(
                "{} {}: {}",
                self.warning("⚠"),
                issue.backend_name,
                issue.message
            );
        }
        self.search_summary(report);
    }

    pub fn candidates(
        &self,
        candidates: &[PackageCandidate],
        groups: &[crate::domain::CandidateGroup],
        scope: SearchScope,
    ) {
        if candidates
            .iter()
            .any(|candidate| matches!(candidate.match_kind, crate::domain::MatchKind::Related))
        {
            println!("Related matches may not represent the same software.");
        }

        self.grouped_candidates(candidates, groups, scope);
    }

    pub fn install_sources(
        &self,
        query: &str,
        scope: SearchScope,
        candidates: &[PackageCandidate],
        groups: &[crate::domain::CandidateGroup],
    ) {
        if self.json {
            return;
        }
        self.install_overview(query, scope, candidates);
        self.grouped_candidates(candidates, groups, scope);
    }

    pub(crate) fn install_overview(
        &self,
        query: &str,
        scope: SearchScope,
        candidates: &[PackageCandidate],
    ) {
        let title = match scope {
            SearchScope::AppsAndTools => "Apps and Tools Results",
            SearchScope::DeveloperEcosystems => "Developer Ecosystem Results",
            SearchScope::AllSources => "Search Results",
        };
        println!("{}", self.heading(&format!("{title} for \"{query}\"")));
        self.result_counts(candidates, scope);
        self.selection_warnings(query, scope, candidates);
    }

    pub fn preflight_stage(
        &self,
        stage: &str,
        command: &NativeCommand,
        display_command: Option<&str>,
        verbose: bool,
    ) {
        if self.json {
            return;
        }
        println!("\n{} {stage}", self.info_style("●"));
        println!(
            "  Command: {}",
            display_command
                .map(str::to_owned)
                .unwrap_or_else(|| render_native_command(command))
        );
        if verbose {
            println!("  Argv: {}", render_native_argv(command));
        }
    }

    pub fn preflight_warning(&self, title: &str, message: &str) {
        if self.json || message.trim().is_empty() {
            return;
        }
        println!("{title}:");
        for line in message.trim().lines() {
            println!("  {line}");
        }
    }

    fn grouped_candidates(
        &self,
        candidates: &[PackageCandidate],
        groups: &[crate::domain::CandidateGroup],
        scope: SearchScope,
    ) {
        use crate::domain::IdentityConfidence;

        self.render_identity_region(
            "Confirmed identities",
            groups.iter().filter(|group| {
                matches!(
                    group.confidence,
                    IdentityConfidence::Official | IdentityConfidence::Verified
                )
            }),
            candidates,
        );
        self.render_identity_region(
            "Possible relationships — verify before choosing",
            groups
                .iter()
                .filter(|group| group.confidence == IdentityConfidence::Probable),
            candidates,
        );

        // Unverified results retain the product-oriented source sections. A
        // confirmed canonical group above may span more than one such source.
        for section in ResultSection::ordered_for_scope(scope) {
            let section_groups = groups
                .iter()
                .filter(|group| group.confidence == IdentityConfidence::Unverified)
                .filter(|group| {
                    group.selection_numbers.iter().any(|number| {
                        candidates
                            .get(number.saturating_sub(1))
                            .is_some_and(|candidate| candidate.result_section() == *section)
                    })
                });
            self.render_identity_region(section.label(), section_groups, candidates);
        }

        self.render_identity_region(
            "Conflicting names — not the same software",
            groups
                .iter()
                .filter(|group| group.confidence == IdentityConfidence::Conflicting),
            candidates,
        );
    }

    fn render_identity_region<'a>(
        &self,
        label: &str,
        groups: impl Iterator<Item = &'a crate::domain::CandidateGroup>,
        candidates: &[PackageCandidate],
    ) {
        let groups = groups.collect::<Vec<_>>();
        if groups.is_empty() {
            return;
        }
        println!("\n{}", self.subheading(label));
        for group in groups {
            if group.selection_numbers.len() > 1 {
                println!(
                    "  {} · {:?} relationship",
                    self.bold(group.canonical_name.as_deref().unwrap_or("Known software")),
                    group.confidence
                );
            }
            for selection_number in &group.selection_numbers {
                let Some(candidate) = candidates.get(selection_number.saturating_sub(1)) else {
                    continue;
                };
                let version = candidate.version.as_deref().unwrap_or("unknown");
                let source = candidate.source.as_deref().unwrap_or("unknown source");
                let package = if candidate.display_name != candidate.package_id {
                    format!("{} ({})", candidate.package_id, candidate.display_name)
                } else {
                    candidate.package_id.clone()
                };
                println!(
                    "[{}] {:<12} {:<32} {} · {} · {} · {}",
                    selection_number,
                    self.bold(&candidate.backend_name),
                    package,
                    version,
                    candidate.scope.as_deref().unwrap_or("unknown scope"),
                    source,
                    candidate_label(candidate)
                );
                if self.verbose > 0 {
                    println!(
                        "    type: {} · identity: {} · confidence: {:?} · relationship: {:?}",
                        candidate.artifact_kind,
                        candidate
                            .identity
                            .canonical_name
                            .as_deref()
                            .unwrap_or("unverified"),
                        candidate.identity.confidence,
                        candidate.identity.distribution,
                    );
                    if let Some(source) = &candidate.identity.confidence_source {
                        println!("    confidence source: {source}");
                    }
                    if !candidate.installers.is_empty() {
                        println!("    installers: {}", candidate.installers.join(", "));
                    }
                    if candidate.backend_id == "snap" {
                        render_snap_candidate_metadata(candidate);
                    }
                    if let Some(remote) = candidate.metadata.get("flatpak.remote") {
                        println!("    remote: {remote}");
                    }
                    if let Some(description) = &candidate.description {
                        println!("    {description}");
                    }
                } else if candidate.backend_id == "snap" {
                    if let Some(availability) = candidate.metadata.get("snap.availability") {
                        if availability == "discovered" {
                            println!("    availability not yet verified");
                        }
                    }
                }
                if let Some(warning) = &candidate.identity.warning {
                    println!("    {} warning: {warning}", self.warning("⚠"));
                }
            }
        }
    }

    fn search_summary(&self, report: &SearchReport) {
        if report.backend_summaries.is_empty() {
            return;
        }

        if self.compact() {
            self.report_title(
                "Search Summary",
                &format!("{} results", report.candidates.len()),
            );
        } else {
            println!("\n{}", self.heading("Search Summary"));
        }
        for summary in &report.backend_summaries {
            match summary.state {
                crate::domain::SearchBackendState::ParsedResults => {
                    println!(
                        "{} {:<8} {} {}",
                        self.success("✔"),
                        summary.backend_name,
                        summary.result_count,
                        plural(summary.result_count, "result", "results")
                    );
                }
                crate::domain::SearchBackendState::NoMatches => {
                    println!("{} {} · no matches", self.muted("○"), summary.backend_name);
                }
                crate::domain::SearchBackendState::NoConfiguredRemotes => {
                    println!(
                        "{} {} skipped · no configured remotes",
                        self.muted("○"),
                        summary.backend_name
                    );
                }
                crate::domain::SearchBackendState::SearchFailed => {
                    println!(
                        "{} {} search failed · {}",
                        self.error("✖"),
                        summary.backend_name,
                        summary.message.as_deref().unwrap_or("search failed")
                    );
                }
                crate::domain::SearchBackendState::UnrecognizedOutput => {
                    println!(
                        "{} {} output was not recognized · {}",
                        self.error("✖"),
                        summary.backend_name,
                        summary
                            .message
                            .as_deref()
                            .unwrap_or("parser rejected the output")
                    );
                }
                crate::domain::SearchBackendState::PartialResults => {
                    println!(
                        "{} {:<8} {} {} · incomplete: {}",
                        self.warning("⚠"),
                        summary.backend_name,
                        summary.result_count,
                        plural(summary.result_count, "result", "results"),
                        summary
                            .message
                            .as_deref()
                            .unwrap_or("part of the output was not usable")
                    );
                }
                crate::domain::SearchBackendState::Unavailable => {
                    if let Some(message) = &summary.message {
                        println!(
                            "{} {} unavailable · {message}",
                            self.muted("○"),
                            summary.backend_name
                        );
                    } else {
                        println!("{} {} unavailable", self.muted("○"), summary.backend_name);
                    }
                }
                crate::domain::SearchBackendState::Skipped => {
                    println!(
                        "{} {} skipped · {}",
                        self.muted("○"),
                        summary.backend_name,
                        summary.message.as_deref().unwrap_or("excluded")
                    );
                }
                crate::domain::SearchBackendState::Available => {
                    println!("{} {} available", self.muted("○"), summary.backend_name);
                }
            }
        }
    }

    fn result_counts(&self, candidates: &[PackageCandidate], scope: SearchScope) {
        println!(
            "\n{} {} relevant result(s) found",
            self.success("✔"),
            candidates.len()
        );
        for section in ResultSection::ordered_for_scope(scope) {
            let count = candidates
                .iter()
                .filter(|candidate| candidate.result_section() == *section)
                .count();
            if count > 0 {
                println!("{:<24} {count}", format!("{}:", section.label()));
            }
        }
        println!("{:<24} {}", "Total:", candidates.len());
    }

    fn selection_warnings(&self, query: &str, scope: SearchScope, candidates: &[PackageCandidate]) {
        if !candidates
            .iter()
            .any(|candidate| candidate.match_kind == MatchKind::Exact)
        {
            println!(
                "\n{} No exact match found for \"{query}\".",
                self.warning("⚠")
            );
        }
        if candidates
            .iter()
            .any(|candidate| matches!(candidate.match_kind, MatchKind::Related | MatchKind::Fuzzy))
        {
            println!(
                "{} Related or fuzzy matches may not represent the same software.",
                self.warning("⚠")
            );
        }
        if candidates
            .iter()
            .any(|candidate| candidate.identity.is_conflicting())
        {
            println!(
                "{} Some exact package names conflict with the requested software identity.",
                self.warning("⚠")
            );
        }
        let has_registry_candidates = candidates
            .iter()
            .any(|candidate| candidate.result_section() == ResultSection::DeveloperEcosystems);
        if has_registry_candidates
            && !candidates
                .iter()
                .any(|candidate| candidate.match_kind == MatchKind::Exact)
        {
            println!(
                "{} Related or fuzzy registry packages may be unofficial, unrelated, abandoned, typosquatted, or malicious.",
                self.warning("⚠")
            );
        }
        if scope == SearchScope::AllSources {
            let sections = candidates
                .iter()
                .map(PackageCandidate::result_section)
                .collect::<std::collections::BTreeSet<_>>();
            if sections.len() > 1 {
                println!(
                    "{} Similar names across package sources and programming ecosystems do not imply the same software.",
                    self.warning("⚠")
                );
            }
        }
    }

    pub fn installed(&self, packages: &[InstalledPackage]) {
        if self.json {
            let issues: &[BackendIssue] = &[];
            self.render_json_envelope("list", true, packages, &issues);
            return;
        }

        let mut by_backend: BTreeMap<&str, Vec<&InstalledPackage>> = BTreeMap::new();
        for package in packages {
            by_backend
                .entry(&package.backend_name)
                .or_default()
                .push(package);
        }

        for (backend, packages) in by_backend {
            println!("\n{}", self.subheading(backend));
            for (index, package) in packages.iter().enumerate() {
                println!(
                    "[{}] {:<36} {}",
                    index + 1,
                    package.package_id,
                    package.version.as_deref().unwrap_or("unknown")
                );
            }
        }
    }

    pub fn installed_choices(&self, packages: &[InstalledPackage]) {
        if self.json {
            let issues: &[BackendIssue] = &[];
            self.render_json_envelope("installed_choices", true, packages, &issues);
            return;
        }
        println!("{}", self.heading("Installed copies found"));
        for (index, package) in packages.iter().enumerate() {
            println!(
                "[{}] {} · {} · {} · {}",
                index + 1,
                package.backend_name,
                package.package_id,
                package.version.as_deref().unwrap_or("unknown"),
                package.scope.as_deref().unwrap_or("unknown scope")
            );
        }
    }

    pub fn info(&self, info: &PackageInfo, full: bool) {
        if self.json {
            let issues: &[BackendIssue] = &[];
            self.render_json_envelope("info", true, info, &issues);
            return;
        }

        println!("{}", self.heading("Package Information"));
        println!("\n{}", self.subheading(&info.display_name));
        println!("Backend:       {}", info.backend_name);
        println!("Package ID:    {}", info.package_id);
        println!(
            "Version:       {}",
            info.version.as_deref().unwrap_or("unknown")
        );
        println!(
            "Installed:     {}",
            match info.installed {
                Some(true) => "Yes",
                Some(false) => "No",
                None => "Unknown",
            }
        );
        if let Some(architecture) = extra_value(info, "Architecture") {
            println!("Architecture:  {architecture}");
        }
        println!(
            "Source:        {}",
            info.source.as_deref().unwrap_or("unknown")
        );
        if let Some(homepage) = extra_value(info, "Homepage") {
            println!("Homepage:      {homepage}");
        }
        println!(
            "Type:          {}",
            info.artifact_kind.as_deref().unwrap_or("unknown")
        );
        println!(
            "Scope:         {}",
            info.scope.as_deref().unwrap_or("unknown")
        );
        if let Some(description) = &info.description {
            println!("\n{}", self.subheading("Description"));
            println!("{}", wrap_text(description, 88));
        }

        if full && !info.extra.is_empty() {
            println!("\n{}", self.subheading("Extended Metadata"));
            for (key, value) in &info.extra {
                println!("{key}: {value}");
            }
        }
    }

    pub fn raw_info(&self, raw: &str) {
        if !self.json {
            print!("{raw}");
            if !raw.ends_with('\n') {
                println!();
            }
        }
    }

    pub fn plan(&self, plan: &ExecutionPlan, context: &RuntimePrivilegeContext) {
        let command = render_execution_plan_with_context(plan, context);
        if self.json {
            #[derive(Serialize)]
            struct PlanView<'a> {
                backend_id: &'a str,
                backend_name: &'a str,
                operation: &'a str,
                action: &'a str,
                package_id: &'a Option<String>,
                source: &'a Option<String>,
                scope: &'a Option<String>,
                details: &'a [(String, String)],
                native_command: String,
                privilege: &'a str,
                interactive: bool,
            }
            self.render_json(&PlanView {
                backend_id: &plan.backend_id,
                backend_name: &plan.backend_name,
                operation: plan.operation.as_str(),
                action: &plan.action,
                package_id: &plan.package_id,
                source: &plan.source,
                scope: &plan.scope,
                details: &plan.details,
                native_command: command,
                privilege: plan.privilege.label(context),
                interactive: plan.interactive,
            });
            return;
        }

        println!(
            "\n{} {}",
            self.info_style("ℹ"),
            self.bold(&plan.backend_name)
        );
        println!("Action: {}", plan.action);
        if let Some(package_id) = &plan.package_id {
            println!("Package: {package_id}");
        }
        println!("Native command:\n  {command}");
    }

    pub fn already_installed(
        &self,
        backend: &str,
        package_id: &str,
        installed_version: Option<&str>,
        candidate_version: Option<&str>,
    ) {
        if self.json {
            #[derive(Serialize)]
            struct AlreadyInstalledView<'a> {
                status: &'a str,
                backend: &'a str,
                package_id: &'a str,
                installed_version: Option<&'a str>,
                candidate_version: Option<&'a str>,
            }
            self.render_json(&AlreadyInstalledView {
                status: "already_installed",
                backend,
                package_id,
                installed_version,
                candidate_version,
            });
            return;
        }
        if candidate_version.is_some()
            && installed_version.is_some()
            && candidate_version != installed_version
        {
            println!(
                "{} {package_id} is already installed, but a different candidate version is available.",
                self.warning("⚠")
            );
        } else {
            println!("{} {package_id} is already installed", self.success("✔"));
        }
        println!("\nBackend: {backend}");
        if let Some(version) = installed_version {
            println!("Installed version: {version}");
        }
        if let Some(version) = candidate_version {
            println!("Candidate version: {version}");
        }
        println!("\nNothing to install.");
    }

    pub fn multi_operation(&self, report: &MultiOperationReport) {
        if self.json {
            self.render_json_envelope(
                &report.operation,
                !report.has_failures(),
                &report.records,
                &[] as &[BackendIssue],
            );
            return;
        }

        println!(
            "\n{}",
            self.heading(&format!("{} summary", report.operation))
        );
        for record in &report.records {
            let marker = self.status_marker(&record.status);
            println!(
                "{marker} {:<10} {}",
                record.backend_name,
                record.status.label()
            );
            if let Some(action) = &record.action {
                println!("  Action: {action}");
            }
            if let Some(command) = &record.command {
                println!("  Command: {command}");
            }
            if let Some(message) = &record.message {
                println!("  {message}");
            }
        }

        let planned = report
            .records
            .iter()
            .filter(|record| record.command.is_some())
            .count();
        let executed = report
            .records
            .iter()
            .filter(|record| record.status.counts_as_executed() && record.command.is_some())
            .count();
        let failed = report
            .records
            .iter()
            .filter(|record| matches!(record.status, crate::domain::OperationStatus::Failed))
            .count();
        let blocked = report
            .records
            .iter()
            .filter(|record| matches!(record.status, crate::domain::OperationStatus::Blocked))
            .count();
        if report
            .records
            .iter()
            .any(|record| matches!(record.status, crate::domain::OperationStatus::DryRun))
        {
            println!("\nDry run completed");
        }
        println!("{planned} operation(s) planned");
        println!("{executed} command(s) executed");
        if failed > 0 {
            println!("{failed} backend operation(s) failed");
        }
        if blocked > 0 {
            println!("{blocked} backend operation(s) blocked by administrator access");
        }
    }

    pub fn maintenance_summary(
        &self,
        report: &MultiOperationReport,
        verbose: bool,
        explicitly_selected: bool,
        dry_run: bool,
    ) {
        if self.json {
            #[derive(Serialize)]
            struct MaintenanceEnvelope<'a> {
                schema_version: u8,
                command: &'a str,
                complete: bool,
                requires_confirmation: bool,
                confirmation_bypassed: bool,
                targets: Vec<&'a str>,
                plans: Vec<&'a crate::domain::BackendOperationRecord>,
                results: &'a [crate::domain::BackendOperationRecord],
                skips: Vec<&'a crate::domain::BackendOperationRecord>,
                issues: &'a [BackendIssue],
            }
            let targets = report
                .records
                .iter()
                .map(|record| record.backend_name.as_str())
                .collect::<Vec<_>>();
            let plans = report
                .records
                .iter()
                .filter(|record| record.command.is_some())
                .collect::<Vec<_>>();
            let skips = report
                .records
                .iter()
                .filter(|record| {
                    matches!(
                        record.status,
                        crate::domain::OperationStatus::Skipped
                            | crate::domain::OperationStatus::NotApplicable
                            | crate::domain::OperationStatus::Unavailable
                            | crate::domain::OperationStatus::Protected
                    )
                })
                .collect::<Vec<_>>();
            self.render_json(&MaintenanceEnvelope {
                schema_version: 2,
                command: &report.operation,
                complete: !report.has_failures(),
                requires_confirmation: !dry_run,
                confirmation_bypassed: false,
                targets,
                plans,
                results: &report.records,
                skips,
                issues: &[],
            });
            return;
        }

        let hide_optional = !verbose && !explicitly_selected;
        let visible = report
            .records
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                let redundant_optional = record.status.is_optional_unavailable()
                    && (report.records.iter().any(|other| {
                        other.backend_id == record.backend_id
                            && !other.status.is_optional_unavailable()
                    }) || report.records[..index]
                        .iter()
                        .any(|other| other.backend_id == record.backend_id));
                (!hide_optional || !redundant_optional).then_some(record)
            })
            .collect::<Vec<_>>();
        if self.compact() {
            return self.compact_summary(report, &visible, dry_run, explicitly_selected);
        }
        println!(
            "\n{}",
            self.heading(&format!("{} Summary", title_case(&report.operation)))
        );
        let hidden_unavailable = report.records.len() - visible.len();
        let visible_unavailable = visible
            .iter()
            .filter(|record| record.status.is_optional_unavailable())
            .count();
        let width = visible
            .iter()
            .map(|record| record.backend_name.len())
            .max()
            .unwrap_or(15)
            .max(15);
        for record in visible {
            self.maintenance_record(record, width, verbose);
        }
        if hidden_unavailable > 0 && hide_optional {
            println!("\n{hidden_unavailable} optional unavailable targets hidden; use --verbose to show details.");
        }

        let completed = count_status(report, |status| {
            matches!(
                status,
                crate::domain::OperationStatus::Completed | crate::domain::OperationStatus::Success
            )
        });
        let updated = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Updated)
        });
        let up_to_date = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::UpToDate)
        });
        let deferred = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Deferred)
        });
        let not_applicable = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::NotApplicable)
        });
        let unavailable = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Unavailable)
        });
        let protected = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Protected)
        });
        let busy = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Busy)
        });
        let blocked = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Blocked)
        });
        let cancelled = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Cancelled)
        });
        let failed = count_status(report, |status| {
            matches!(status, crate::domain::OperationStatus::Failed)
        });
        let planned = report
            .records
            .iter()
            .filter(|record| record.command.is_some())
            .count();
        if dry_run {
            if report.has_failures() {
                println!("\nDry run completed with failed checks; preview is incomplete.");
            } else {
                println!("\nDry run completed");
            }
            println!("{planned} operation(s) planned");
            println!("0 commands executed");
        } else {
            let outcome = if report.has_failures() {
                "needs attention"
            } else if cancelled > 0 {
                "cancelled"
            } else if deferred > 0 {
                "finished with deferred targets"
            } else if planned == 0 {
                "nothing scheduled"
            } else {
                "finished"
            };
            println!("\nOutcome: {outcome}");
        }
        let totals = [
            (completed, "completed"),
            (updated, "updated"),
            (up_to_date, "up to date"),
            (deferred, "deferred"),
            (not_applicable, "not applicable"),
            (protected, "protected"),
            (busy, "busy"),
            (blocked, "blocked"),
            (cancelled, "cancelled"),
            (failed, "failed"),
            (
                if hide_optional {
                    visible_unavailable
                } else {
                    unavailable
                },
                "unavailable",
            ),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, label)| format!("{count} {label}"))
        .collect::<Vec<_>>();
        if !totals.is_empty() {
            println!("Results: {}", totals.join(" · "));
        }
    }

    pub fn warn(&self, message: &str) {
        if !self.json {
            eprintln!("{} {message}", self.warning("⚠"));
        }
    }

    pub fn success_message(&self, message: &str) {
        if !self.json {
            println!("{} {message}", self.success("✔"));
        }
    }

    pub fn info_message(&self, message: &str) {
        if !self.json {
            println!("{} {message}", self.info_style("ℹ"));
        }
    }

    pub fn plain_message(&self, message: &str) {
        if !self.json {
            println!("{message}");
        }
    }

    pub fn execution_started(
        &self,
        index: usize,
        total: usize,
        plan: &ExecutionPlan,
        context: &RuntimePrivilegeContext,
    ) {
        if self.json {
            return;
        }
        eprintln!(
            "{} [{index}/{total}] {} {} started",
            self.info_style("●"),
            plan.backend_name,
            plan.operation.as_str()
        );
        eprintln!("  Action: {}", plan.action);
        eprintln!(
            "  Command: {}",
            render_execution_plan_with_context(plan, context)
        );
    }

    /// Announces an operation that is running through an authenticated
    /// maintenance privilege session. The ordinary execution announcement is
    /// deliberately kept for install/remove flows that still use their normal
    /// confirmed wrapper.
    pub fn execution_started_with_privilege_session(
        &self,
        index: usize,
        total: usize,
        plan: &ExecutionPlan,
        context: &RuntimePrivilegeContext,
    ) {
        if self.json {
            return;
        }
        eprintln!(
            "{} [{index}/{total}] {} {} started",
            self.info_style("●"),
            plan.backend_name,
            plan.operation.as_str()
        );
        eprintln!("  Action: {}", plan.action);
        eprintln!(
            "  Command: {}",
            render_execution_plan_with_privilege_session(plan, context)
        );
    }

    pub fn execution_finished(
        &self,
        index: usize,
        total: usize,
        backend_name: &str,
        status: &crate::domain::OperationStatus,
        message: Option<&str>,
        elapsed: std::time::Duration,
    ) {
        if self.json
            || (self.compact()
                && *status == crate::domain::OperationStatus::Completed
                && message.is_none()
                && total == 1)
        {
            return;
        }
        let marker = self.status_marker(status);
        eprintln!(
            "{marker} [{index}/{total}] {backend_name} finished in {}",
            format_duration(elapsed)
        );
        eprintln!(
            "  Result: {}{}",
            status.label(),
            message
                .map(strip_status_prefix)
                .and_then(|value| value.lines().next())
                .map(|value| format!(" · {value}"))
                .unwrap_or_default()
        );
    }

    fn heading(&self, value: &str) -> String {
        if self.inline {
            format!(
                "{} {}",
                self.style("▎", "1;38;5;215"),
                self.style(value, "1;38;5;117")
            )
        } else {
            self.style(value, "1;36")
        }
    }
    fn subheading(&self, value: &str) -> String {
        self.style(value, if self.inline { "1;38;5;215" } else { "1;34" })
    }
    fn bold(&self, value: &str) -> String {
        self.style(value, "1")
    }
    fn success(&self, value: &str) -> String {
        self.style(value, if self.inline { "38;5;79" } else { "32" })
    }
    fn warning(&self, value: &str) -> String {
        self.style(value, if self.inline { "38;5;215" } else { "33" })
    }
    fn error(&self, value: &str) -> String {
        self.style(value, if self.inline { "38;5;203" } else { "31" })
    }
    fn info_style(&self, value: &str) -> String {
        self.style(value, if self.inline { "38;5;117" } else { "36" })
    }
    fn muted(&self, value: &str) -> String {
        self.style(value, "2")
    }

    fn status_marker(&self, status: &crate::domain::OperationStatus) -> String {
        match status {
            crate::domain::OperationStatus::Updated
            | crate::domain::OperationStatus::UpToDate
            | crate::domain::OperationStatus::Completed
            | crate::domain::OperationStatus::AlreadyInstalled
            | crate::domain::OperationStatus::Success => self.success("✔"),
            crate::domain::OperationStatus::Failed => self.error("✖"),
            crate::domain::OperationStatus::Protected
            | crate::domain::OperationStatus::Busy
            | crate::domain::OperationStatus::Blocked
            | crate::domain::OperationStatus::Deferred => self.warning("⚠"),
            crate::domain::OperationStatus::DryRun
            | crate::domain::OperationStatus::Available
            | crate::domain::OperationStatus::Selected => self.info_style("ℹ"),
            crate::domain::OperationStatus::NotApplicable
            | crate::domain::OperationStatus::NotSelected
            | crate::domain::OperationStatus::Unavailable
            | crate::domain::OperationStatus::Cancelled
            | crate::domain::OperationStatus::Skipped => self.muted("○"),
        }
    }

    fn style(&self, value: &str, code: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{value}\x1b[0m")
        } else {
            value.to_owned()
        }
    }
}

fn strip_status_prefix(message: &str) -> &str {
    message.strip_prefix("Skipped: ").unwrap_or(message)
}

fn count_status(
    report: &MultiOperationReport,
    predicate: impl Fn(&crate::domain::OperationStatus) -> bool,
) -> usize {
    report
        .records
        .iter()
        .filter(|record| predicate(&record.status))
        .count()
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn update_availability_label(availability: UpdateAvailability) -> &'static str {
    match availability {
        UpdateAvailability::Offline => "offline",
        UpdateAvailability::UpToDate => "up_to_date",
        UpdateAvailability::LocalAhead => "local_ahead",
        UpdateAvailability::Available => "available",
        UpdateAvailability::UnsupportedTarget => "unsupported_target",
        UpdateAvailability::UpdaterTooOld => "updater_too_old",
    }
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

fn candidate_label(candidate: &PackageCandidate) -> &str {
    if candidate.backend_id == "snap"
        && candidate
            .metadata
            .get("snap.availability")
            .is_some_and(|value| value == "discovered")
    {
        if candidate.match_kind == MatchKind::Exact {
            "Exact search match"
        } else {
            "Search match"
        }
    } else {
        candidate.identity.label()
    }
}

fn render_snap_candidate_metadata(candidate: &PackageCandidate) {
    let Some(availability) = candidate.metadata.get("snap.availability") else {
        return;
    };
    match availability.as_str() {
        "discovered" => {
            if candidate.match_kind == MatchKind::Exact {
                println!("    Exact search-name match · availability not yet verified");
            } else {
                println!("    Search match · availability not yet verified");
            }
            if let Some(version) = candidate.metadata.get("snap.discovery.version") {
                println!("    discovery version: {version}");
            }
            if let Some(publisher) = candidate.metadata.get("snap.discovery.publisher") {
                let verification = candidate
                    .metadata
                    .get("snap.discovery.publisher_verification")
                    .map(|value| match value.as_str() {
                        "verified" => " ✓",
                        "unverified" => "",
                        _ => " ?",
                    })
                    .unwrap_or("");
                println!("    publisher: {publisher}{verification}");
            }
            if let Some(notes) = candidate.metadata.get("snap.discovery.notes") {
                println!("    notes: {notes}");
            }
            println!("    availability: not yet verified");
        }
        "available" => {
            println!("    Available");
            if let Some(channel) = candidate.metadata.get("snap.channel") {
                println!("    channel: {channel}");
            }
            if let Some(confinement) = candidate.metadata.get("snap.confinement") {
                println!("    confinement: {confinement}");
            }
            if let Some(architectures) = candidate.metadata.get("snap.architectures") {
                println!("    architecture: {architectures}");
            }
        }
        "unavailable" | "stale" => {
            println!("    Unavailable on this system");
            println!("    search match exists, but installable metadata could not be resolved");
        }
        "backend_error" => {
            println!("    Snap backend error");
            println!("    exact installable metadata could not be resolved");
        }
        _ => {}
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    let seconds = duration.as_secs();
    if seconds < 60 {
        return format!("{seconds}s");
    }
    format!("{}m {}s", seconds / 60, seconds % 60)
}

fn extra_value<'a>(info: &'a PackageInfo, key: &str) -> Option<&'a str> {
    info.extra
        .iter()
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.as_str())
}

fn wrap_text(value: &str, width: usize) -> String {
    let mut output = String::new();
    let mut line_len = 0usize;
    for word in value.split_whitespace() {
        let word_len = word.len();
        if line_len > 0 && line_len + 1 + word_len > width {
            output.push('\n');
            output.push_str(word);
            line_len = word_len;
        } else {
            if line_len > 0 {
                output.push(' ');
                line_len += 1;
            }
            output.push_str(word);
            line_len += word_len;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{update_availability_label, Renderer};
    use crate::self_update::UpdateAvailability;

    #[test]
    fn status_styles_use_expected_colors_when_enabled() {
        let renderer = Renderer::with_color_for_test(true, false);

        assert_eq!(renderer.success("✔"), "\x1b[32m✔\x1b[0m");
        assert_eq!(renderer.error("✖"), "\x1b[31m✖\x1b[0m");
        assert_eq!(renderer.warning("⚠"), "\x1b[33m⚠\x1b[0m");
        assert_eq!(renderer.info_style("ℹ"), "\x1b[36mℹ\x1b[0m");
    }

    #[test]
    fn color_can_be_disabled_without_losing_icons() {
        let renderer = Renderer::with_color_for_test(false, false);

        assert_eq!(renderer.success("✔"), "✔");
        assert_eq!(renderer.error("✖"), "✖");
        assert_eq!(renderer.warning("⚠"), "⚠");
        assert_eq!(renderer.info_style("ℹ"), "ℹ");
    }

    #[test]
    fn json_renderer_test_fixture_does_not_color() {
        let renderer = Renderer::with_color_for_test(false, true);

        assert_eq!(renderer.success("✔"), "✔");
        assert!(renderer.json());
    }

    #[test]
    fn local_ahead_has_a_distinct_json_status() {
        assert_eq!(
            update_availability_label(UpdateAvailability::LocalAhead),
            "local_ahead"
        );
    }
}
