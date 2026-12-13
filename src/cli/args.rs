use clap::{ArgAction, Args, Parser, Subcommand};
use std::{ffi::OsString, path::PathBuf};

use crate::{
    domain::{DeveloperTarget, SearchScope},
    self_update::UpdateChannel,
};

#[derive(Debug, Parser)]
#[command(
    name = "allp",
    version = crate::build_identity::DISPLAY_VERSION,
    about = "A transparent package-manager orchestrator for Linux",
    long_about = "Allp detects package managers already installed on the system, delegates work to their native commands, and keeps the user in control."
)]
pub struct Cli {
    /// Increase diagnostic output. Repeat for more detail.
    #[arg(short = 'v', long, action = ArgAction::Count, global = true)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Clone, Args, Default)]
pub struct CommonOptions {
    /// Emit machine-readable JSON.
    #[arg(long)]
    pub json: bool,

    /// Disable ANSI colors and spinner animation.
    #[arg(long)]
    pub no_color: bool,

    /// Use classic streaming output without the live maintenance progress line.
    #[arg(long)]
    pub no_tui: bool,
}

#[derive(Debug, Clone, Args, Default)]
pub struct BackendOptions {
    /// Restrict the operation to one backend, for example: --from apt.
    #[arg(long = "from")]
    pub backend: Option<String>,
}

#[derive(Debug, Clone, Args, Default)]
pub struct ScopeOptions {
    /// Broad search scope: apps, dev, or all.
    #[arg(long, value_parser = parse_search_scope)]
    pub scope: Option<SearchScope>,
}

#[derive(Debug, Clone, Args, Default)]
pub struct MutationOptions {
    /// Print native commands without executing mutating operations.
    #[arg(long)]
    pub dry_run: bool,

    /// Never show an interactive selection prompt.
    #[arg(long)]
    pub no_interactive: bool,

    /// Bypass only Allp's final confirmation prompt.
    #[arg(short = 'y', long)]
    pub yes: bool,

    /// Permit an explicitly planned prerequisite bootstrap with --yes.
    #[arg(long)]
    pub allow_bootstrap: bool,
}

#[derive(Debug, Clone, Args, Default)]
pub struct TargetOptions {
    /// Development update target: project, workspace, global, environment, tools, or all.
    #[arg(long, value_parser = parse_developer_target)]
    pub target: Option<DeveloperTarget>,
}

#[derive(Debug, Clone, Args)]
pub struct DetectArgs {
    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct SearchArgs {
    /// Package or application name.
    pub query: String,

    /// Only show exact package or display-name matches.
    #[arg(long)]
    pub exact: bool,

    /// Maximum visible non-exact results. Exact matches are always shown.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,

    /// Include weak fuzzy matches in the visible result set.
    #[arg(long = "all")]
    pub all: bool,

    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub scope: ScopeOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct PackageMutationArgs {
    /// Package or application name.
    pub package: String,

    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub scope: ScopeOptions,

    #[command(flatten)]
    pub mutation: MutationOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct MaintenanceArgs {
    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub scope: ScopeOptions,

    #[command(flatten)]
    pub target: TargetOptions,

    #[command(flatten)]
    pub mutation: MutationOptions,

    /// Permit an upgrade to use existing package metadata when a required refresh fails.
    #[arg(long)]
    pub allow_stale_metadata: bool,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct UpdateArgs {
    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub scope: ScopeOptions,

    #[command(flatten)]
    pub target: TargetOptions,

    #[command(flatten)]
    pub mutation: MutationOptions,

    /// Skip Allp's GitHub self-update check.
    #[arg(long)]
    pub skip_self_update: bool,

    /// Check or update Allp itself, then stop.
    #[arg(long)]
    pub self_only: bool,

    /// Check for updates without changing Allp or backend state.
    #[arg(long)]
    pub check_only: bool,

    /// Do not contact GitHub or remote package sources.
    #[arg(long)]
    pub offline: bool,

    /// Select continuous, stable, or prerelease Allp updates.
    #[arg(long, value_parser = parse_update_channel)]
    pub update_channel: Option<UpdateChannel>,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct SelfUpdateArgs {
    /// Check for a newer Allp release without changing the installation.
    #[arg(long)]
    pub check_only: bool,

    /// Do not contact GitHub.
    #[arg(long)]
    pub offline: bool,

    /// Select continuous, stable, or prerelease Allp updates.
    #[arg(long, value_parser = parse_update_channel)]
    pub update_channel: Option<UpdateChannel>,

    #[command(flatten)]
    pub mutation: MutationOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct DriversArgs {
    #[command(subcommand)]
    pub command: DriverCommands,
}

#[derive(Debug, Clone, Subcommand)]
pub enum DriverCommands {
    /// Detect PCI and USB hardware and its currently bound kernel driver.
    Detect(DetectArgs),

    /// Install a driver package through the detected native package managers.
    Install(PackageMutationArgs),

    /// Remove an installed driver package through its native package manager.
    Remove(PackageMutationArgs),
}

#[derive(Debug, Clone, Args)]
pub struct DoctorArgs {
    /// Restrict diagnostics to a backend such as apt, snap, flatpak, or homebrew.
    pub backend: Option<String>,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct InternalSnapdInstallArgs {
    #[arg(long)]
    pub socket: PathBuf,
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub channel: String,
    #[arg(long)]
    pub classic: bool,
    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct InternalReplaceArgs {
    #[arg(long)]
    pub staged: PathBuf,
    #[arg(long)]
    pub destination: PathBuf,
    #[arg(long)]
    pub version: String,
    #[arg(long)]
    pub binary_sha256: String,
    #[arg(long)]
    pub binary_size: u64,
    #[arg(long)]
    pub commit: Option<String>,
    #[arg(long)]
    pub build_id: Option<String>,
    #[arg(long)]
    pub target: Option<String>,
    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct InternalDeferredReplaceArgs {
    #[arg(long)]
    pub staged: PathBuf,
    #[arg(long)]
    pub destination: PathBuf,
    #[arg(long)]
    pub version: String,
    #[arg(long)]
    pub binary_sha256: String,
    #[arg(long)]
    pub binary_size: u64,
    #[arg(long)]
    pub commit: Option<String>,
    #[arg(long)]
    pub build_id: Option<String>,
    #[arg(long)]
    pub target: Option<String>,
    #[arg(long)]
    pub cleanup_dir: PathBuf,
    #[arg(last = true, allow_hyphen_values = true)]
    pub continuation: Vec<OsString>,
    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ListArgs {
    /// Show only installed packages whose ID or display name contains this text.
    #[arg(long)]
    pub filter: Option<String>,

    /// Maximum number of installed packages to show after filtering.
    #[arg(long)]
    pub limit: Option<usize>,

    /// Print directly instead of using a pager for long human-readable output.
    #[arg(long)]
    pub no_pager: bool,

    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct InfoArgs {
    /// Package or application name.
    pub package: String,

    /// Show normalized extended metadata.
    #[arg(long)]
    pub full: bool,

    /// Show native backend info output when supported.
    #[arg(long)]
    pub raw: bool,

    #[command(flatten)]
    pub backend: BackendOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileSaveArgs {
    /// Name of the profile to create from the current installed package state.
    pub name: String,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileNameArgs {
    /// Profile name.
    pub name: String,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileInstallArgs {
    /// Profile name.
    pub name: String,

    /// Skip applications from these optional managers (snap,flatpak).
    #[arg(long, value_delimiter = ',', value_parser = ["snap", "flatpak"])]
    pub without: Vec<String>,

    #[command(flatten)]
    pub mutation: MutationOptions,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileExportArgs {
    /// Profile name.
    pub name: String,

    /// Destination TOML file.
    pub path: PathBuf,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileImportArgs {
    /// Source TOML file.
    pub path: PathBuf,

    /// Override the profile name. Otherwise the name declared in the profile is used.
    #[arg(long)]
    pub name: Option<String>,

    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Args)]
pub struct ProfileConvertArgs {
    /// Saved source profile; it is never overwritten.
    pub name: String,
    /// Destination distribution family.
    #[arg(long, value_enum)]
    pub to: crate::profiles::conversion::Target,
    /// Output profile name (defaults to SOURCE-TARGET).
    #[arg(long = "name")]
    pub output_name: Option<String>,
    /// JSON report path (defaults beside the converted profile).
    #[arg(long)]
    pub report: Option<PathBuf>,
    /// Explicit package mappings in TOML.
    #[arg(long)]
    pub map: Option<PathBuf>,
    /// Check exact package availability using managers on this destination host.
    #[arg(long)]
    pub verify: bool,
    #[command(flatten)]
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Subcommand)]
pub enum ProfileCommands {
    /// Save the currently installed packages as a profile.
    Save(ProfileSaveArgs),
    /// List saved profiles.
    List(DetectArgs),
    /// Show a profile and its package entries.
    Show(ProfileNameArgs),
    /// Install all packages declared by a profile.
    Install(ProfileInstallArgs),
    /// Export a saved profile to a TOML file.
    Export(ProfileExportArgs),
    /// Import a TOML profile into Allp's profile store.
    Import(ProfileImportArgs),
    /// Compare a saved profile against a fresh installed inventory.
    Verify(ProfileNameArgs),
    /// Translate a profile for another Linux distribution, with a JSON report.
    Convert(ProfileConvertArgs),
}

#[derive(Debug, Clone, Args)]
pub struct ProfileArgs {
    #[command(subcommand)]
    pub command: ProfileCommands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Detect supported package managers available in the current environment.
    Detect(DetectArgs),

    /// Search all detected package managers.
    Search(SearchArgs),

    /// Search, select a source when needed, and install through the native manager.
    Install(PackageMutationArgs),

    /// Find installed copies and remove the selected one through its native manager.
    Remove(PackageMutationArgs),

    /// Run each detected backend's native update action.
    Update(UpdateArgs),

    /// Run each detected backend's native upgrade action.
    Upgrade(MaintenanceArgs),

    /// List installed packages grouped by backend.
    List(ListArgs),

    /// Show package information from the owning or selected backend.
    Info(InfoArgs),

    /// Inspect Linux hardware drivers.
    Drivers(DriversArgs),

    /// Report platform, capability, backend, and self-update diagnostics.
    Doctor(DoctorArgs),

    /// Save and apply reproducible sets of installed packages.
    Profile(ProfileArgs),

    /// Securely check for and install an official Allp release.
    SelfUpdate(SelfUpdateArgs),

    #[command(hide = true)]
    InternalSnapdInstall(InternalSnapdInstallArgs),

    #[command(hide = true)]
    InternalReplace(InternalReplaceArgs),

    #[command(hide = true)]
    InternalDeferredReplace(InternalDeferredReplaceArgs),
}

impl Commands {
    pub fn is_mutating(&self) -> bool {
        match self {
            Self::Install(_)
            | Self::Remove(_)
            | Self::Update(_)
            | Self::Upgrade(_)
            | Self::SelfUpdate(_)
            | Self::InternalSnapdInstall(_)
            | Self::InternalReplace(_)
            | Self::InternalDeferredReplace(_) => true,
            Self::Drivers(args) => matches!(
                &args.command,
                DriverCommands::Install(_) | DriverCommands::Remove(_)
            ),
            Self::Profile(args) => matches!(&args.command, ProfileCommands::Install(_)),
            _ => false,
        }
    }

    pub fn common(&self) -> &CommonOptions {
        match self {
            Self::Detect(args) => &args.common,
            Self::Search(args) => &args.common,
            Self::Install(args) | Self::Remove(args) => &args.common,
            Self::Update(args) => &args.common,
            Self::Upgrade(args) => &args.common,
            Self::List(args) => &args.common,
            Self::Info(args) => &args.common,
            Self::Doctor(args) => &args.common,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Detect(a) => &a.common,
                DriverCommands::Install(a) | DriverCommands::Remove(a) => &a.common,
            },
            Self::Profile(args) => match &args.command {
                ProfileCommands::Save(a) => &a.common,
                ProfileCommands::List(a) => &a.common,
                ProfileCommands::Show(a) => &a.common,
                ProfileCommands::Install(a) => &a.common,
                ProfileCommands::Export(a) => &a.common,
                ProfileCommands::Import(a) => &a.common,
                ProfileCommands::Verify(a) => &a.common,
                ProfileCommands::Convert(a) => &a.common,
            },
            Self::SelfUpdate(args) => &args.common,
            Self::InternalSnapdInstall(args) => &args.common,
            Self::InternalReplace(args) => &args.common,
            Self::InternalDeferredReplace(args) => &args.common,
        }
    }

    pub fn no_tui(&self) -> bool {
        self.common().no_tui
    }

    pub fn backend_filter(&self) -> Option<&str> {
        match self {
            Self::Search(args) => args.backend.backend.as_deref(),
            Self::Install(args) | Self::Remove(args) => args.backend.backend.as_deref(),
            Self::Update(args) => args.backend.backend.as_deref(),
            Self::Upgrade(args) => args.backend.backend.as_deref(),
            Self::List(args) => args.backend.backend.as_deref(),
            Self::Info(args) => args.backend.backend.as_deref(),
            Self::Detect(_) | Self::Doctor(_) => None,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => {
                    a.backend.backend.as_deref()
                }
                DriverCommands::Detect(_) => None,
            },
            Self::Profile(_)
            | Self::SelfUpdate(_)
            | Self::InternalSnapdInstall(_)
            | Self::InternalReplace(_)
            | Self::InternalDeferredReplace(_) => None,
        }
    }

    pub fn search_scope(&self) -> Option<SearchScope> {
        match self {
            Self::Search(args) => args.scope.scope,
            Self::Install(args) => args.scope.scope,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => a.scope.scope,
                DriverCommands::Detect(_) => None,
            },
            Self::Update(args) => args.scope.scope,
            Self::Upgrade(args) => args.scope.scope,
            _ => None,
        }
    }

    pub fn target(&self) -> Option<DeveloperTarget> {
        match self {
            Self::Update(args) => args.target.target,
            Self::Upgrade(args) => args.target.target,
            _ => None,
        }
    }

    pub fn dry_run(&self) -> bool {
        match self {
            Self::Install(args) | Self::Remove(args) => args.mutation.dry_run,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => a.mutation.dry_run,
                DriverCommands::Detect(_) => false,
            },
            Self::Update(args) => args.mutation.dry_run || args.check_only,
            Self::Upgrade(args) => args.mutation.dry_run,
            Self::SelfUpdate(args) => args.mutation.dry_run || args.check_only,
            Self::Profile(args) => {
                matches!(&args.command, ProfileCommands::Install(a) if a.mutation.dry_run)
            }
            _ => false,
        }
    }

    pub fn no_interactive(&self) -> bool {
        match self {
            Self::Install(args) | Self::Remove(args) => args.mutation.no_interactive,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => a.mutation.no_interactive,
                DriverCommands::Detect(_) => false,
            },
            Self::Update(args) => args.mutation.no_interactive,
            Self::Upgrade(args) => args.mutation.no_interactive,
            Self::SelfUpdate(args) => args.mutation.no_interactive,
            Self::Profile(args) => {
                matches!(&args.command, ProfileCommands::Install(a) if a.mutation.no_interactive)
            }
            _ => false,
        }
    }

    pub fn yes(&self) -> bool {
        match self {
            Self::Install(args) | Self::Remove(args) => args.mutation.yes,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => a.mutation.yes,
                DriverCommands::Detect(_) => false,
            },
            Self::Update(args) => args.mutation.yes,
            Self::Upgrade(args) => args.mutation.yes,
            Self::SelfUpdate(args) => args.mutation.yes,
            Self::Profile(args) => {
                matches!(&args.command, ProfileCommands::Install(a) if a.mutation.yes)
            }
            _ => false,
        }
    }

    pub fn allow_bootstrap(&self) -> bool {
        match self {
            Self::Install(args) | Self::Remove(args) => args.mutation.allow_bootstrap,
            Self::Drivers(args) => match &args.command {
                DriverCommands::Install(a) | DriverCommands::Remove(a) => {
                    a.mutation.allow_bootstrap
                }
                DriverCommands::Detect(_) => false,
            },
            Self::Update(args) => args.mutation.allow_bootstrap,
            Self::Upgrade(args) => args.mutation.allow_bootstrap,
            Self::SelfUpdate(args) => args.mutation.allow_bootstrap,
            Self::Profile(args) => {
                matches!(&args.command, ProfileCommands::Install(a) if a.mutation.allow_bootstrap)
            }
            _ => false,
        }
    }

    pub fn json(&self) -> bool {
        self.common().json
    }

    pub fn no_color(&self) -> bool {
        self.common().no_color
    }
}

fn parse_search_scope(value: &str) -> Result<SearchScope, String> {
    value.parse()
}

fn parse_developer_target(value: &str) -> Result<DeveloperTarget, String> {
    value.parse()
}

fn parse_update_channel(value: &str) -> Result<UpdateChannel, String> {
    match value.to_ascii_lowercase().as_str() {
        "continuous" | "main" => Ok(UpdateChannel::Continuous),
        "stable" => Ok(UpdateChannel::Stable),
        "prerelease" | "pre" => Ok(UpdateChannel::Prerelease),
        _ => Err("update channel must be continuous, stable, or prerelease".to_owned()),
    }
}

#[cfg(test)]
mod driver_command_tests {
    use super::{Cli, Commands, DriverCommands};
    use clap::Parser;

    #[test]
    fn parses_driver_install_command() {
        let cli = Cli::try_parse_from(["allp", "drivers", "install", "nvidia-driver", "--dry-run"])
            .expect("driver install command should parse");
        match cli.command {
            Commands::Drivers(args) => match args.command {
                DriverCommands::Install(args) => {
                    assert_eq!(args.package, "nvidia-driver");
                    assert!(args.mutation.dry_run);
                }
                other => panic!("unexpected driver command: {other:?}"),
            },
            other => panic!("unexpected top-level command: {other:?}"),
        }
    }

    #[test]
    fn parses_driver_remove_command() {
        let cli = Cli::try_parse_from(["allp", "drivers", "remove", "nvidia-driver", "--yes"])
            .expect("driver remove command should parse");
        match cli.command {
            Commands::Drivers(args) => match args.command {
                DriverCommands::Remove(args) => {
                    assert_eq!(args.package, "nvidia-driver");
                    assert!(args.mutation.yes);
                }
                other => panic!("unexpected driver command: {other:?}"),
            },
            other => panic!("unexpected top-level command: {other:?}"),
        }
    }
}
