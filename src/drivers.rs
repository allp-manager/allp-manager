mod selection;

use crate::{
    cli::{confirm_execution, ConfirmationRequest, DriverCommands, Renderer},
    discovery::path::find_executable,
    domain::{
        AllpError, AllpResult, ExecutionPlan, NativeCommand, OperationKind, OperationStatus,
        PrivilegeRequirement, RuntimePrivilegeContext,
    },
    execution::{render_native_command, ProcessRunner},
};
use serde::Serialize;
use std::{collections::BTreeSet, path::Path, time::Instant};

const DRIVER_TOOL: &str = "ubuntu-drivers";
const DRIVER_BACKEND_ID: &str = "ubuntu-drivers";
const DRIVER_BACKEND_NAME: &str = "Ubuntu Drivers";

struct DriverInstallOptions {
    no_tui: bool,
    dry_run: bool,
    no_interactive: bool,
    yes: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DriverRecommendation {
    pub package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub recommended: bool,
    pub third_party: bool,
    pub free: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DriverDevice {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modalias: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub recommendations: Vec<DriverRecommendation>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HardwareDevice {
    pub source: String,
    pub path: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    pub class: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    pub modules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HardwareFinding {
    pub kind: String,
    pub source: String,
    pub path: String,
    pub message: String,
    pub suggested_packages: Vec<String>,
    pub automatic_install: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DriverIssue {
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DriverReport {
    pub tool: String,
    pub complete: bool,
    pub devices: Vec<DriverDevice>,
    pub hardware: Vec<HardwareDevice>,
    pub findings: Vec<HardwareFinding>,
    pub available: Vec<String>,
    pub recommended: Vec<String>,
    #[serde(skip)]
    pub issues: Vec<DriverIssue>,
}

pub fn run(
    command: &DriverCommands,
    runner: &dyn ProcessRunner,
    renderer: &Renderer,
    privilege_context: &RuntimePrivilegeContext,
    dry_run: bool,
    no_interactive: bool,
    yes: bool,
) -> AllpResult<u8> {
    let tool = find_executable(DRIVER_TOOL)
        .ok_or_else(|| AllpError::BackendNotDetected(DRIVER_TOOL.to_owned()))?;

    match command {
        DriverCommands::Devices(_) => {
            let report = inspect(&tool, runner)?;
            selection::devices(renderer, &report)?;
        }
        DriverCommands::List(_) => {
            let report = inspect(&tool, runner)?;
            selection::drivers(renderer, &report)?;
        }
        DriverCommands::Install(args) => {
            install(
                &tool,
                &args.drivers,
                runner,
                renderer,
                privilege_context,
                DriverInstallOptions {
                    no_tui: args.common.no_tui,
                    dry_run,
                    no_interactive,
                    yes,
                },
            )?;
        }
    }

    Ok(0)
}

pub fn inspect(tool: &Path, runner: &dyn ProcessRunner) -> AllpResult<DriverReport> {
    let devices_command = NativeCommand::new(tool).arg("devices");
    let devices_output = runner.capture(&devices_command)?;
    if !devices_output.success {
        return Err(command_failed(&devices_command, &devices_output));
    }

    let list_command = NativeCommand::new(tool).arg("list");
    let list_output = runner.capture(&list_command)?;
    let mut issues = Vec::new();
    if !devices_output.stderr.trim().is_empty() {
        issues.push(DriverIssue {
            stage: "devices".to_owned(),
            message: devices_output.stderr.trim().to_owned(),
        });
    }
    if !list_output.stderr.trim().is_empty() {
        issues.push(DriverIssue {
            stage: "list".to_owned(),
            message: list_output.stderr.trim().to_owned(),
        });
    }

    let devices = parse_devices(&devices_output.stdout);
    let available = parse_list(&list_output.stdout);
    let recommended = recommended_packages(&devices, &available);
    let complete = list_output.success;
    if !complete {
        issues.push(DriverIssue {
            stage: "list".to_owned(),
            message: command_failure_message(&list_command, &list_output),
        });
    }

    let (hardware, findings, audit_issues) = audit_hardware(runner);
    let mut findings = findings;
    attach_native_recommendations(&mut findings, &hardware, &devices);
    issues.extend(audit_issues);

    Ok(DriverReport {
        tool: tool.display().to_string(),
        complete,
        devices,
        hardware,
        findings,
        available,
        recommended,
        issues,
    })
}

fn audit_hardware(
    runner: &dyn ProcessRunner,
) -> (Vec<HardwareDevice>, Vec<HardwareFinding>, Vec<DriverIssue>) {
    let mut hardware = Vec::new();
    let mut findings = Vec::new();
    let mut issues = Vec::new();

    if let Some(tool) = find_executable("lspci") {
        let command = NativeCommand::new(tool).arg("-nnk");
        match runner.capture(&command) {
            Ok(output) if output.success => {
                hardware.extend(parse_lspci(&output.stdout));
                if !output.stderr.trim().is_empty() {
                    issues.push(DriverIssue {
                        stage: "lspci".to_owned(),
                        message: output.stderr.trim().to_owned(),
                    });
                }
            }
            Ok(output) => issues.push(DriverIssue {
                stage: "lspci".to_owned(),
                message: command_failure_message(&command, &output),
            }),
            Err(error) => issues.push(DriverIssue {
                stage: "lspci".to_owned(),
                message: error.to_string(),
            }),
        }
    } else {
        issues.push(DriverIssue {
            stage: "lspci".to_owned(),
            message: "lspci is unavailable; PCI hardware audit was skipped".to_owned(),
        });
    }

    if let Some(tool) = find_executable("lsusb") {
        let command = NativeCommand::new(tool).arg("-t");
        match runner.capture(&command) {
            Ok(output) if output.success => {
                hardware.extend(parse_lsusb_tree(&output.stdout));
                if !output.stderr.trim().is_empty() {
                    issues.push(DriverIssue {
                        stage: "lsusb".to_owned(),
                        message: output.stderr.trim().to_owned(),
                    });
                }
            }
            Ok(output) => issues.push(DriverIssue {
                stage: "lsusb".to_owned(),
                message: command_failure_message(&command, &output),
            }),
            Err(error) => issues.push(DriverIssue {
                stage: "lsusb".to_owned(),
                message: error.to_string(),
            }),
        }
    } else {
        issues.push(DriverIssue {
            stage: "lsusb".to_owned(),
            message: "lsusb is unavailable; USB hardware audit was skipped".to_owned(),
        });
    }

    for device in &hardware {
        match device.status.as_str() {
            "driver_missing" => findings.push(HardwareFinding {
                kind: "driver".to_owned(),
                source: device.source.clone(),
                path: device.path.clone(),
                message: format!(
                    "{} has no kernel driver bound; no safe package mapping was reported by ubuntu-drivers",
                    device.name
                ),
                suggested_packages: Vec::new(),
                automatic_install: false,
            }),
            "module_available_not_loaded" => findings.push(HardwareFinding {
                kind: "driver_binding".to_owned(),
                source: device.source.clone(),
                path: device.path.clone(),
                message: format!(
                    "{} exposes kernel module(s) {} but no module is currently bound",
                    device.name,
                    device.modules.join(", ")
                ),
                suggested_packages: Vec::new(),
                automatic_install: false,
            }),
            _ => {}
        }
    }

    if let Some(tool) = find_executable("journalctl") {
        let command =
            NativeCommand::new(tool).args(["-k", "-b", "--no-pager", "-p", "warning..err"]);
        match runner.capture(&command) {
            Ok(output) if output.success => {
                for message in parse_firmware_failures(&output.stdout) {
                    findings.push(HardwareFinding {
                        kind: "firmware".to_owned(),
                        source: "kernel".to_owned(),
                        path: "kernel-log".to_owned(),
                        message,
                        suggested_packages: vec!["linux-firmware".to_owned()],
                        automatic_install: false,
                    });
                }
            }
            Ok(output) if !output.stderr.trim().is_empty() => issues.push(DriverIssue {
                stage: "journalctl".to_owned(),
                message: output.stderr.trim().to_owned(),
            }),
            Ok(_) => {}
            Err(error) => issues.push(DriverIssue {
                stage: "journalctl".to_owned(),
                message: error.to_string(),
            }),
        }
    }

    (hardware, findings, issues)
}

fn attach_native_recommendations(
    findings: &mut [HardwareFinding],
    hardware: &[HardwareDevice],
    native_devices: &[DriverDevice],
) {
    for finding in findings {
        if finding.source != "pci" || finding.automatic_install {
            continue;
        }
        let Some(device) = hardware
            .iter()
            .find(|device| device.source == finding.source && device.path == finding.path)
        else {
            continue;
        };
        let Some(identifier) = device.identifier.as_deref() else {
            continue;
        };
        let Some((vendor, product)) = identifier.split_once(':') else {
            continue;
        };
        let modalias = format!(
            "v0000{}d0000{}",
            vendor.to_ascii_lowercase(),
            product.to_ascii_lowercase()
        );
        let packages = unique_packages(
            native_devices
                .iter()
                .filter(|native| {
                    native
                        .modalias
                        .as_deref()
                        .is_some_and(|value| value.to_ascii_lowercase().contains(&modalias))
                })
                .flat_map(|native| native.recommendations.iter())
                .map(|recommendation| recommendation.package.clone()),
        );
        if !packages.is_empty() {
            finding.suggested_packages = packages;
            finding.automatic_install = true;
        }
    }
}

fn install(
    tool: &Path,
    requested: &[String],
    runner: &dyn ProcessRunner,
    renderer: &Renderer,
    privilege_context: &RuntimePrivilegeContext,
    options: DriverInstallOptions,
) -> AllpResult<()> {
    let report = inspect(tool, runner)?;
    if requested.is_empty() {
        let unresolved = report
            .findings
            .iter()
            .filter(|finding| !finding.automatic_install)
            .collect::<Vec<_>>();
        if !unresolved.is_empty() {
            return Err(AllpError::PartialFailure(format!(
                "{} found hardware that cannot be safely auto-installed by ubuntu-drivers:\n{}",
                DRIVER_BACKEND_NAME,
                unresolved
                    .into_iter()
                    .map(|finding| {
                        let finding_text = format!("{}: {}", finding.path, finding.message);
                        if finding.suggested_packages.is_empty() {
                            finding_text
                        } else {
                            format!(
                                "{} (suggested only: {})",
                                finding_text,
                                finding.suggested_packages.join(", ")
                            )
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            )));
        }
    }
    // Explicit CLI arguments and unattended runs keep the native install policy.
    // A reviewed checklist is always an explicit set, even if all boxes stay ticked.
    let selected = if requested.is_empty()
        && !options.yes
        && !options.no_interactive
        && !options.no_tui
        && report.complete
    {
        selection::install(renderer, &report)?
    } else {
        None
    };
    let requested = selected.as_deref().unwrap_or(requested);
    let drivers = if requested.is_empty() {
        &report.recommended[..]
    } else {
        requested
    };
    if !report.complete && requested.is_empty() && drivers.is_empty() {
        return Err(AllpError::PartialFailure(format!(
            "{} could not verify or identify an applicable driver.\n{}",
            DRIVER_BACKEND_NAME,
            report
                .issues
                .iter()
                .map(|issue| format!("{}: {}", issue.stage, issue.message))
                .collect::<Vec<_>>()
                .join("\n")
        )));
    }
    for driver in drivers {
        validate_driver_name(driver)?;
    }
    if drivers.is_empty() {
        return Err(AllpError::InvalidInput(
            "ubuntu-drivers found no applicable driver to install".to_owned(),
        ));
    }

    if selected.is_some() {
        renderer.driver_summary(&report);
    } else if !renderer.json() {
        renderer.driver_report("drivers devices", &report);
    }
    let plan = install_plan(tool, requested, requested.is_empty());
    renderer.plan(&plan, privilege_context);
    if options.dry_run {
        renderer.success_message("Driver dry run complete; no command was executed.");
        return Ok(());
    }

    let driver_summary = if requested.is_empty() {
        "the recommended hardware drivers".to_owned()
    } else {
        drivers.join(", ")
    };
    let confirmed = confirm_execution(
        options.no_interactive,
        options.yes,
        ConfirmationRequest {
            prompt: format!("Install driver(s) {driver_summary}?"),
            default_yes: false,
            non_interactive_hint:
                "Review with: allp drivers install --dry-run\nExecute with: allp drivers install --yes"
                    .to_owned(),
        },
    )?;
    if !confirmed {
        renderer.info_message("Driver installation cancelled");
        renderer.plain_message("0 commands executed");
        return Ok(());
    }

    let started = Instant::now();
    let status = crate::operations::execute_package(
        renderer,
        runner,
        &plan,
        privilege_context,
        options.no_interactive,
        options.no_tui,
    )?;
    if status.success {
        renderer.execution_finished(
            1,
            1,
            DRIVER_BACKEND_NAME,
            &OperationStatus::Completed,
            None,
            started.elapsed(),
        );
        renderer.success_message("Driver installation command completed successfully.");
        Ok(())
    } else {
        renderer.execution_finished(
            1,
            1,
            DRIVER_BACKEND_NAME,
            &OperationStatus::Failed,
            Some(status.stderr.trim()),
            started.elapsed(),
        );
        Err(command_failed(&plan.command, &status))
    }
}

pub fn install_plan(tool: &Path, drivers: &[String], recommended: bool) -> ExecutionPlan {
    let mut command = NativeCommand::new(tool).arg("install");
    for driver in drivers {
        command = command.arg(driver);
    }
    ExecutionPlan {
        backend_id: DRIVER_BACKEND_ID.to_owned(),
        backend_name: DRIVER_BACKEND_NAME.to_owned(),
        operation: OperationKind::Install,
        action: if recommended {
            "Install recommended hardware drivers".to_owned()
        } else {
            "Install selected hardware drivers".to_owned()
        },
        package_id: None,
        source: Some(DRIVER_TOOL.to_owned()),
        scope: Some("system".to_owned()),
        details: vec![
            ("Detection".to_owned(), format!("{DRIVER_TOOL} devices")),
            (
                "Selection".to_owned(),
                if recommended {
                    "native recommended drivers".to_owned()
                } else {
                    "explicit driver arguments".to_owned()
                },
            ),
        ],
        command,
        privilege: PrivilegeRequirement::RootRequired,
        requires_root: true,
        interactive: true,
    }
}

pub fn parse_lspci(output: &str) -> Vec<HardwareDevice> {
    let mut devices = Vec::new();
    let mut current: Option<RawPciDevice> = None;
    for line in output.lines() {
        if is_lspci_header(line) {
            if let Some(raw) = current.take() {
                devices.push(raw.into_hardware_device());
            }
            current = parse_lspci_header(line);
            continue;
        }
        let Some(raw) = current.as_mut() else {
            continue;
        };
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix("Kernel driver in use:") {
            raw.driver = Some(value.trim().to_owned());
        } else if let Some(value) = trimmed.strip_prefix("Kernel modules:") {
            raw.modules = value
                .split(',')
                .map(str::trim)
                .filter(|module| !module.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
    if let Some(raw) = current {
        devices.push(raw.into_hardware_device());
    }
    devices
}

pub fn parse_lsusb_tree(output: &str) -> Vec<HardwareDevice> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if !trimmed.contains("Class=") || !trimmed.contains("Driver=") {
                return None;
            }
            let path = trimmed
                .split_once(", Class=")
                .map_or(trimmed, |(path, _)| path)
                .trim()
                .to_owned();
            let class = field_from_lsusb_tree(trimmed, "Class=")?;
            let raw_driver = field_from_lsusb_tree(trimmed, "Driver=")?;
            let driver = (!raw_driver.eq_ignore_ascii_case("[none]")).then_some(raw_driver);
            let status = if driver.is_some() {
                "driver_loaded"
            } else if is_actionable_usb_class(&class) {
                "driver_missing"
            } else {
                "unbound"
            };
            Some(HardwareDevice {
                source: "usb".to_owned(),
                path,
                name: class.clone(),
                identifier: None,
                class,
                status: status.to_owned(),
                driver,
                modules: Vec::new(),
            })
        })
        .collect()
}

#[derive(Debug, Default)]
struct RawPciDevice {
    path: String,
    name: String,
    identifier: Option<String>,
    class: String,
    driver: Option<String>,
    modules: Vec<String>,
}

impl RawPciDevice {
    fn into_hardware_device(self) -> HardwareDevice {
        let status = if self.driver.is_some() {
            "driver_loaded"
        } else if !self.modules.is_empty() {
            "module_available_not_loaded"
        } else if is_actionable_pci_class(&self.class) {
            "driver_missing"
        } else {
            "unbound"
        };
        HardwareDevice {
            source: "pci".to_owned(),
            path: self.path,
            name: self.name,
            identifier: self.identifier,
            class: self.class,
            status: status.to_owned(),
            driver: self.driver,
            modules: self.modules,
        }
    }
}

fn is_lspci_header(line: &str) -> bool {
    !line.starts_with(char::is_whitespace)
        && line.split_whitespace().next().is_some_and(|path| {
            path.contains('.') && path.chars().filter(|character| *character == ':').count() == 1
        })
}

fn parse_lspci_header(line: &str) -> Option<RawPciDevice> {
    let path = line.split_whitespace().next()?.to_owned();
    let (before_id, identifier) = split_pci_identifier(line);
    let class_end = before_id.find("]: ")?;
    let class = before_id[..class_end]
        .rsplit_once('[')
        .map(|(_, class)| class.trim_end_matches(']').to_owned())?;
    let name = before_id[class_end + 3..].trim().to_owned();
    Some(RawPciDevice {
        path,
        name,
        identifier,
        class,
        ..RawPciDevice::default()
    })
}

fn split_pci_identifier(line: &str) -> (&str, Option<String>) {
    let Some(start) = line.rfind('[') else {
        return (line, None);
    };
    let Some(end) = line[start..].find(']') else {
        return (line, None);
    };
    let end = start + end;
    let identifier = &line[start + 1..end];
    let valid = identifier.len() == 9
        && identifier.as_bytes().get(4) == Some(&b':')
        && identifier[..4]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
        && identifier[5..]
            .chars()
            .all(|character| character.is_ascii_hexdigit());
    if valid {
        (&line[..start], Some(identifier.to_owned()))
    } else {
        (line, None)
    }
}

fn field_from_lsusb_tree(line: &str, field: &str) -> Option<String> {
    let value = line.split_once(field)?.1;
    Some(
        value
            .split_once(',')
            .map_or(value, |(value, _)| value)
            .trim()
            .to_owned(),
    )
}

fn is_actionable_pci_class(class: &str) -> bool {
    class.starts_with("02")
        || class.starts_with("03")
        || class.starts_with("04")
        || class.starts_with("0c03")
}

fn is_actionable_usb_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    class.contains("wireless")
        || class.contains("network")
        || class.contains("video")
        || class.contains("audio")
}

pub fn parse_firmware_failures(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("firmware")
                && ((lower.contains("direct firmware load") && lower.contains("failed"))
                    || lower.contains("failed to load firmware")
                    || lower.contains("no firmware")
                    || lower.contains("firmware file") && lower.contains("not found"))
        })
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn parse_devices(output: &str) -> Vec<DriverDevice> {
    let mut devices = Vec::new();
    let mut current: Option<DriverDevice> = None;
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.starts_with("==") && line.ends_with("==") {
            if let Some(device) = current.take() {
                devices.push(device);
            }
            current = Some(DriverDevice {
                path: line.trim_matches('=').trim().to_owned(),
                modalias: None,
                vendor: None,
                model: None,
                recommendations: Vec::new(),
            });
            continue;
        }
        let Some(device) = current.as_mut() else {
            continue;
        };
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "modalias" => device.modalias = Some(value.to_owned()),
            "vendor" => device.vendor = Some(value.to_owned()),
            "model" => device.model = Some(value.to_owned()),
            "driver" => {
                if let Some(recommendation) = parse_recommendation(value) {
                    device.recommendations.push(recommendation);
                }
            }
            _ => {}
        }
    }
    if let Some(device) = current {
        devices.push(device);
    }
    devices
}

pub fn parse_list(output: &str) -> Vec<String> {
    unique_packages(output.lines().filter_map(|line| {
        let package = line.trim();
        (!package.is_empty() && !package.starts_with('#')).then_some(package.to_owned())
    }))
}

fn parse_recommendation(value: &str) -> Option<DriverRecommendation> {
    let (package, description) = value
        .split_once(" - ")
        .map_or((value.trim(), None), |(package, description)| {
            (package.trim(), Some(description.trim().to_owned()))
        });
    if package.is_empty() {
        return None;
    }
    let lower = description
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let free = lower.split_whitespace().any(|token| token == "free");
    Some(DriverRecommendation {
        package: package.to_owned(),
        description,
        recommended: lower.contains("recommended"),
        third_party: lower.contains("third-party"),
        free,
    })
}

fn recommended_packages(devices: &[DriverDevice], available: &[String]) -> Vec<String> {
    let marked = unique_packages(
        devices
            .iter()
            .flat_map(|device| device.recommendations.iter())
            .filter(|recommendation| recommendation.recommended)
            .map(|recommendation| recommendation.package.clone()),
    );
    if !marked.is_empty() {
        return marked;
    }
    let applicable = unique_packages(
        devices
            .iter()
            .flat_map(|device| device.recommendations.iter())
            .map(|recommendation| recommendation.package.clone()),
    );
    if !applicable.is_empty() {
        return applicable;
    }
    available.to_vec()
}

fn unique_packages<I>(packages: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut seen = BTreeSet::new();
    packages
        .into_iter()
        .filter(|package| seen.insert(package.clone()))
        .collect()
}

fn validate_driver_name(driver: &str) -> AllpResult<()> {
    if driver.is_empty()
        || driver.starts_with('-')
        || driver.contains('\0')
        || driver.chars().any(char::is_whitespace)
        || driver.contains('/')
        || driver.contains('\\')
    {
        return Err(AllpError::InvalidInput(format!(
            "driver identifier '{driver}' is not a safe ubuntu-drivers argument"
        )));
    }
    Ok(())
}

fn command_failed<C>(command: &NativeCommand, output: &C) -> AllpError
where
    C: CommandFailureOutput,
{
    AllpError::CommandFailed {
        backend: DRIVER_BACKEND_NAME.to_owned(),
        command: render_native_command(command),
        code: output.code(),
        stderr: command_failure_message(command, output),
    }
}

fn command_failure_message<C>(command: &NativeCommand, output: &C) -> String
where
    C: CommandFailureOutput,
{
    let stderr = output.stderr().trim();
    if stderr.is_empty() {
        let stdout = output.stdout().trim();
        if stdout.is_empty() {
            format!("{} exited unsuccessfully", render_native_command(command))
        } else {
            stdout.to_owned()
        }
    } else {
        stderr.to_owned()
    }
}

trait CommandFailureOutput {
    fn code(&self) -> Option<i32>;
    fn stdout(&self) -> &str;
    fn stderr(&self) -> &str;
}

impl CommandFailureOutput for crate::execution::CommandOutput {
    fn code(&self) -> Option<i32> {
        self.code
    }

    fn stdout(&self) -> &str {
        &self.stdout
    }

    fn stderr(&self) -> &str {
        &self.stderr
    }
}

impl CommandFailureOutput for crate::execution::ProcessStatus {
    fn code(&self) -> Option<i32> {
        self.code
    }

    fn stdout(&self) -> &str {
        &self.stdout
    }

    fn stderr(&self) -> &str {
        &self.stderr
    }
}

#[cfg(test)]
mod tests {
    use super::{
        attach_native_recommendations, inspect, install_plan, parse_devices,
        parse_firmware_failures, parse_list, parse_lspci, parse_lsusb_tree, recommended_packages,
        HardwareFinding,
    };
    use crate::{
        domain::{ExecutionPlan, NativeCommand, PrivilegeRequirement},
        execution::{CommandOutput, ProcessRunner, ProcessStatus},
    };
    use std::{path::Path, time::Duration};

    const DEVICES: &str = r#"== /sys/devices/pci0000:00/0000:00:02.0 ==
modalias : pci:v00008086d00003EA0sv00001028sd000008E1bc03sc00i00
vendor   : Intel Corporation
model    : UHD Graphics 620
driver   : xserver-xorg-video-intel - distro free builtin

== /sys/devices/pci0000:00/0000:00:14.0 ==
modalias : usb:v0A5Cp5843d0101dc00dsc00dp00icFEisc00ip00in00
vendor   : Broadcom Corp.
model    : BCM58200 ControlVault 3
driver   : libfprint-2-tod1-broadcom - third-party free
driver   : libfprint-2-tod1-broadcom - third-party free recommended
"#;

    const LSPCI: &str = r#"00:02.0 VGA compatible controller [0300]: Intel Corporation UHD Graphics 620 [8086:3ea0] (rev 02)
	Kernel driver in use: i915
	Kernel modules: i915
3a:00.0 Network controller [0280]: Qualcomm Atheros QCA6174 [168c:003e] (rev 32)
	Kernel driver in use: ath10k_pci
	Kernel modules: ath10k_pci
01:00.0 3D controller [0302]: NVIDIA Corporation Device [10de:1f95] (rev a1)
	Kernel modules: nouveau
"#;

    const LSUSB_TREE: &str = r#"/:  Bus 001.Port 001: Dev 001, Class=root_hub, Driver=xhci_hcd/12p, 480M
    |__ Port 010: Dev 004, If 0, Class=Wireless, Driver=btusb, 12M
    |__ Port 011: Dev 005, If 0, Class=Wireless, Driver=[none], 12M
"#;

    struct FixtureRunner;

    impl ProcessRunner for FixtureRunner {
        fn capture(&self, command: &NativeCommand) -> crate::domain::AllpResult<CommandOutput> {
            let program = command
                .program
                .file_name()
                .expect("program")
                .to_string_lossy();
            let stdout = match program.as_ref() {
                "ubuntu-drivers" => match command
                    .args
                    .first()
                    .expect("subcommand")
                    .to_string_lossy()
                    .as_ref()
                {
                    "devices" => DEVICES,
                    "list" => "libfprint-2-tod1-broadcom\n",
                    other => panic!("unexpected ubuntu-drivers subcommand: {other}"),
                },
                "lspci" => LSPCI,
                "lsusb" => LSUSB_TREE,
                "journalctl" => "",
                other => panic!("unexpected program: {other}"),
            };
            Ok(CommandOutput {
                success: true,
                code: Some(0),
                signal: None,
                duration: Duration::ZERO,
                stdout: stdout.to_owned(),
                stderr: String::new(),
            })
        }

        fn execute(&self, _plan: &ExecutionPlan) -> crate::domain::AllpResult<ProcessStatus> {
            Ok(ProcessStatus {
                success: true,
                code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn parses_devices_and_recommendation_metadata() {
        let devices = parse_devices(DEVICES);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].vendor.as_deref(), Some("Broadcom Corp."));
        assert_eq!(devices[1].recommendations.len(), 2);
        assert!(devices[1].recommendations[1].recommended);
        assert!(devices[1].recommendations[1].third_party);
        assert!(devices[1].recommendations[1].free);
    }

    #[test]
    fn parses_and_deduplicates_driver_list() {
        assert_eq!(
            parse_list("nvidia-driver-550\n\nnvidia-driver-550\n# note\n"),
            vec!["nvidia-driver-550"]
        );
    }

    #[test]
    fn marked_recommendations_win_over_other_applicable_drivers() {
        let devices = parse_devices(DEVICES);
        assert_eq!(
            recommended_packages(&devices, &["fallback".to_owned()]),
            vec!["libfprint-2-tod1-broadcom"]
        );
    }

    #[test]
    fn audits_pci_and_usb_driver_binding_without_calling_a_shell() {
        let pci = parse_lspci(LSPCI);
        assert_eq!(pci.len(), 3);
        assert_eq!(pci[1].driver.as_deref(), Some("ath10k_pci"));
        assert_eq!(pci[1].status, "driver_loaded");
        assert_eq!(pci[2].status, "module_available_not_loaded");

        let usb = parse_lsusb_tree(LSUSB_TREE);
        assert_eq!(usb.len(), 3);
        assert_eq!(usb[1].driver.as_deref(), Some("btusb"));
        assert_eq!(usb[2].status, "driver_missing");
    }

    #[test]
    fn recognizes_only_actionable_firmware_load_failures() {
        let failures = parse_firmware_failures(
            "Bluetooth: hci0: Direct firmware load for brcm/foo.hcd failed with error -2\n\
             wmi_bus: [Firmware Bug] control method not found\n",
        );
        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("Direct firmware load"));
    }

    #[test]
    fn matches_native_nvidia_recommendations_to_the_missing_pci_device() {
        let hardware = parse_lspci(
            "01:00.0 3D controller [0302]: NVIDIA Corporation Device [10de:1f95]\n\
             \tKernel modules: nouveau\n",
        );
        let native = parse_devices(
            "== /sys/devices/pci0000:00/0000:01:00.0 ==\n\
             modalias : pci:v000010DEd00001F95sv00001028sd000008E1bc03sc02i00\n\
             driver   : nvidia-driver-550 - distro non-free recommended\n",
        );
        let mut findings = vec![HardwareFinding {
            kind: "driver".to_owned(),
            source: "pci".to_owned(),
            path: "01:00.0".to_owned(),
            message: "NVIDIA has no kernel driver bound".to_owned(),
            suggested_packages: Vec::new(),
            automatic_install: false,
        }];
        attach_native_recommendations(&mut findings, &hardware, &native);
        assert_eq!(findings[0].suggested_packages, vec!["nvidia-driver-550"]);
        assert!(findings[0].automatic_install);
    }

    #[test]
    fn inspection_uses_devices_and_list_and_returns_recommendations() {
        let report = inspect(Path::new("/usr/bin/ubuntu-drivers"), &FixtureRunner)
            .expect("fixture inspection should succeed");
        assert!(report.complete);
        assert_eq!(report.available, vec!["libfprint-2-tod1-broadcom"]);
        assert_eq!(report.recommended, vec!["libfprint-2-tod1-broadcom"]);
    }

    #[test]
    fn install_plan_delegates_to_ubuntu_drivers_and_requires_root() {
        let plan = install_plan(
            Path::new("/usr/bin/ubuntu-drivers"),
            &["nvidia-driver-550".to_owned()],
            false,
        );
        assert_eq!(plan.command.program, Path::new("/usr/bin/ubuntu-drivers"));
        assert_eq!(
            plan.command
                .args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["install", "nvidia-driver-550"]
        );
        assert_eq!(plan.privilege, PrivilegeRequirement::RootRequired);
        assert!(plan.requires_root);
    }

    #[test]
    fn recommended_install_lets_ubuntu_drivers_choose_at_execution_time() {
        let plan = install_plan(Path::new("/usr/bin/ubuntu-drivers"), &[], true);
        assert_eq!(plan.command.program, Path::new("/usr/bin/ubuntu-drivers"));
        assert_eq!(plan.command.args, vec!["install"]);
        assert_eq!(plan.action, "Install recommended hardware drivers");
    }
}
