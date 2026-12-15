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
pub struct DriverIssue {
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DriverReport {
    pub tool: String,
    pub complete: bool,
    pub devices: Vec<DriverDevice>,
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
            renderer.driver_report("drivers devices", &report);
        }
        DriverCommands::List(_) => {
            let report = inspect(&tool, runner)?;
            renderer.driver_report("drivers list", &report);
        }
        DriverCommands::Install(args) => {
            install(
                &tool,
                &args.drivers,
                runner,
                renderer,
                privilege_context,
                DriverInstallOptions {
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

    Ok(DriverReport {
        tool: tool.display().to_string(),
        complete,
        devices,
        available,
        recommended,
        issues,
    })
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
    let drivers = if requested.is_empty() {
        report.recommended.clone()
    } else {
        requested.to_vec()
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
    for driver in &drivers {
        validate_driver_name(driver)?;
    }
    if drivers.is_empty() {
        return Err(AllpError::InvalidInput(
            "ubuntu-drivers found no applicable driver to install".to_owned(),
        ));
    }

    if !renderer.json() {
        renderer.driver_report("drivers devices", &report);
    }
    let plan_drivers = if requested.is_empty() {
        &[] as &[String]
    } else {
        drivers.as_slice()
    };
    let plan = install_plan(tool, plan_drivers, requested.is_empty());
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

    renderer.execution_started(1, 1, &plan, privilege_context);
    let started = Instant::now();
    let status = runner.execute(&plan)?;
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
    use super::{inspect, install_plan, parse_devices, parse_list, recommended_packages};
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

    struct FixtureRunner;

    impl ProcessRunner for FixtureRunner {
        fn capture(&self, command: &NativeCommand) -> crate::domain::AllpResult<CommandOutput> {
            let subcommand = command.args.first().expect("subcommand").to_string_lossy();
            let stdout = match subcommand.as_ref() {
                "devices" => DEVICES,
                "list" => "libfprint-2-tod1-broadcom\n",
                _ => panic!("unexpected subcommand: {subcommand}"),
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
