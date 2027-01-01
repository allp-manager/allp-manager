use crate::{
    backends::builtin_backends,
    bootstrap::{
        self as official_bootstrap,
        providers::{select_provider, BootstrapProvider},
    },
    capabilities::{CapabilityAvailability, CapabilityRegistry},
    cli::{
        confirm_execution, select_search_scope, Cli, Commands, ConfirmationRequest,
        ProfileCommands, Renderer,
    },
    diagnostics::DoctorReport,
    discovery::{BackendDiscovery, DetectionState, DiscoveryResult},
    domain::{
        AllpError, AllpResult, ExecutionPlan, OperationKind, PrivilegeRequirement, SearchScope,
    },
    execution::{privilege::runtime_context, ProcessRunner, StdProcessRunner},
    operations::{self, OperationContext},
    platform::PlatformContext,
    requirements::bootstrap_requirement_for_backend,
    self_update::{
        apply_replacement, detect_update_authority, resolve_update_channel, stage_release,
        CurlHttpClient, ExpectedBinary, ExpectedBuildIdentity, GitHubActionsBuildSource,
        ReplacementOutcome, SelfUpdateState, SelfUpdater, UpdateAuthority, UpdateAvailability,
        UpdateChannel, SELF_UPDATE_COMPLETED_ENV, SELF_UPDATE_VERSION_ENV,
    },
    state,
};
use std::{ffi::OsString, fs, io::IsTerminal, path::Path, process::Command, sync::Arc};

pub struct App {
    detector: BackendDiscovery,
    runner: Arc<dyn ProcessRunner>,
}

impl App {
    pub fn new() -> Self {
        Self {
            detector: BackendDiscovery::new(builtin_backends()),
            runner: Arc::new(StdProcessRunner),
        }
    }

    pub fn run(&self, cli: Cli) -> AllpResult<u8> {
        let Cli { verbose, command } = cli;
        let dry_run = command.dry_run();
        let json = command.json();
        let no_interactive = command.no_interactive();
        let no_tui = command.no_tui();
        let yes = command.yes();
        let allow_bootstrap = command.allow_bootstrap();
        let no_color = command.no_color();
        let backend_filter = command.backend_filter().map(str::to_owned);
        let doctor_backend_filter = match &command {
            Commands::Doctor(args) => args.backend.clone(),
            _ => None,
        };
        let mut search_scope = command.search_scope();
        let target = command.target();

        if json && command.is_mutating() && !dry_run {
            return Err(AllpError::InvalidInput(
                "--json is supported for mutating commands only together with --dry-run in v0.3.3"
                    .to_owned(),
            ));
        }

        let renderer = Renderer::new(no_color, json)
            .with_verbose(verbose)
            .with_inline_style(!no_tui && !no_interactive);
        let privilege_context = runtime_context();
        if let Commands::InternalSnapdInstall(args) = &command {
            validate_internal_socket(&args.socket)?;
            crate::backends::universal::snap::run_snapd_install(
                &args.socket,
                &args.name,
                &args.channel,
                args.classic,
            )?;
            return Ok(0);
        }
        if let Commands::InternalReplace(args) = &command {
            let binary = ExpectedBinary::from_internal_args(&args.binary_sha256, args.binary_size)?;
            let identity = ExpectedBuildIdentity::from_internal_args(
                args.commit.as_deref(),
                args.build_id.as_deref(),
                args.target.as_deref(),
            )?;
            run_internal_replacement(
                &args.staged,
                &args.destination,
                &args.version,
                &binary,
                identity.as_ref(),
            )?;
            return Ok(0);
        }
        if let Commands::InternalDeferredReplace(args) = &command {
            let binary = ExpectedBinary::from_internal_args(&args.binary_sha256, args.binary_size)?;
            let identity = ExpectedBuildIdentity::from_internal_args(
                args.commit.as_deref(),
                args.build_id.as_deref(),
                args.target.as_deref(),
            )?;
            run_internal_deferred_replacement(
                &args.staged,
                &args.destination,
                &args.version,
                &binary,
                identity.as_ref(),
                &args.cleanup_dir,
                &args.continuation,
            )?;
            return Ok(0);
        }
        let platform = PlatformContext::detect(&privilege_context);
        cleanup_deferred_update(&platform);
        persist_deferred_update_success(&platform)?;
        let no_interactive = no_interactive || json || !std::io::stdin().is_terminal();

        if renderer.compact() {
            match &command {
                Commands::Update(_) => renderer.operation_banner("update", dry_run),
                Commands::Upgrade(_) => renderer.operation_banner("upgrade", dry_run),
                _ => {}
            }
        }
        match self.run_early_self_update_phase(
            &command,
            &renderer,
            &platform,
            EarlySelfUpdateOptions {
                dry_run,
                no_interactive,
                yes,
                json,
            },
        )? {
            EarlySelfUpdateOutcome::Continue => {}
            EarlySelfUpdateOutcome::Exit(code) => return Ok(code),
        }

        if let Commands::Drivers(args) = &command {
            return crate::drivers::run(
                &args.command,
                self.runner.as_ref(),
                &renderer,
                &privilege_context,
                dry_run,
                no_interactive,
                yes,
            );
        }

        let mut capabilities = CapabilityRegistry::probe_defaults(&platform);
        let mut root_context_notice_shown = false;

        let mut discovery = self.detector.discover_with_context_filtered(
            self.runner.as_ref(),
            &platform,
            &privilege_context,
            doctor_backend_filter.as_deref(),
        );
        capabilities.apply_discovery(&discovery.report);
        let mut selected_sources = None;
        if search_scope.is_none()
            && backend_filter.is_none()
            && matches!(&command, Commands::Search(_) | Commands::Install(_))
        {
            if no_interactive {
                search_scope = Some(SearchScope::AppsAndTools);
            } else {
                if privilege_context.is_root() {
                    renderer.runtime_context_notice(&privilege_context);
                    root_context_notice_shown = true;
                }
                let selection = if no_tui {
                    None
                } else {
                    let (query, install) = match &command {
                        Commands::Search(args) => (&args.query, false),
                        Commands::Install(args) => (&args.package, true),
                        _ => unreachable!(),
                    };
                    crate::cli::picker::select_sources(
                        &discovery.detected,
                        query,
                        install,
                        renderer.color(),
                    )?
                };
                if let Some((scope, sources)) = selection {
                    renderer.info_message(&format!(
                        "Searching {} · {}",
                        scope.label(),
                        sources.join(", ")
                    ));
                    search_scope = Some(scope);
                    selected_sources = Some(sources);
                } else {
                    search_scope = Some(select_search_scope(no_interactive)?);
                }
            }
        }

        let mut selected_profile = None;
        if let Commands::Profile(args) = &command {
            if let ProfileCommands::Install(args) = &args.command {
                let profile = crate::profiles::select_for_install(
                    &platform.config_dir,
                    &args.name,
                    &args.without,
                    renderer.menu_color().filter(|_| !yes),
                )?;
                let missing = crate::profiles::missing_for_profile(&profile, &discovery.detected)?;
                selected_profile = Some(profile);
                if !missing.is_empty() && (!no_interactive || allow_bootstrap || dry_run) {
                    // Plan every supported prerequisite before executing any of
                    // them, including distributions where Snap needs manual setup.
                    for backend in &missing {
                        let requirement = bootstrap_requirement_for_backend(backend)
                            .expect("universal backend requirement");
                        if select_provider(&requirement, &platform, &capabilities).is_none() {
                            return Err(AllpError::InvalidInput(format!(
                                "{backend} apps were found in this profile, but automatic setup is unavailable on this distribution. Snap on Arch requires snapd from AUR and service setup; install it manually or use --without {backend}. No packages were installed."
                            )));
                        }
                    }
                    renderer.info_message(&format!("This profile contains apps from {}. Set up these managers before installing applications.", missing.join(", ")));
                    for backend in &missing {
                        self.bootstrap_explicit_backend(
                            backend,
                            &renderer,
                            &platform,
                            &mut capabilities,
                            &mut discovery,
                            dry_run,
                            no_interactive,
                            yes,
                            allow_bootstrap,
                            &privilege_context,
                        )?;
                    }
                    if dry_run {
                        renderer.info_message("Prerequisite dry run completed. After setup, rerun profile install to resolve applications; no command was executed.");
                        return Ok(0);
                    }
                }
            }
        }
        if matches!(&command, Commands::Install(_)) {
            if let Some(filter) = backend_filter.as_deref() {
                match self.bootstrap_explicit_backend(
                    filter,
                    &renderer,
                    &platform,
                    &mut capabilities,
                    &mut discovery,
                    dry_run,
                    no_interactive,
                    yes,
                    allow_bootstrap,
                    &privilege_context,
                )? {
                    PrerequisiteOutcome::NotNeeded => {}
                    PrerequisiteOutcome::DryRunComplete => return Ok(0),
                    PrerequisiteOutcome::Installed => {}
                }
            }
        }
        let bootstrap_query_available = match &command {
            Commands::Install(args) => official_bootstrap::has_bootstrap_candidate(&args.package),
            Commands::Search(args) => official_bootstrap::has_bootstrap_candidate(&args.query),
            _ => false,
        };

        if discovery.detected.is_empty()
            && !matches!(
                &command,
                Commands::Detect(_)
                    | Commands::Doctor(_)
                    | Commands::SelfUpdate(_)
                    | Commands::Update(_)
                    | Commands::Profile(_)
            )
            && !bootstrap_query_available
        {
            return Err(AllpError::BackendNotDetected(
                "no supported package managers were detected".to_owned(),
            ));
        }

        if verbose > 1
            && !matches!(
                &command,
                Commands::Detect(_) | Commands::Doctor(_) | Commands::SelfUpdate(_)
            )
        {
            renderer.detection(&discovery.report, true);
        } else if verbose > 0
            && !matches!(
                &command,
                Commands::Detect(_)
                    | Commands::Doctor(_)
                    | Commands::SelfUpdate(_)
                    | Commands::Update(_)
                    | Commands::Upgrade(_)
            )
        {
            renderer.detected_summary(&discovery.report);
        }

        let context = OperationContext {
            backends: &discovery.detected,
            discovery: &discovery.report,
            runner: self.runner.as_ref(),
            renderer: &renderer,
            privilege_context: &privilege_context,
            dry_run,
            no_interactive,
            no_tui,
            yes,
            allow_bootstrap,
            allow_stale_metadata: matches!(
                &command,
                Commands::Upgrade(args) if args.allow_stale_metadata
            ),
            verbose,
            state_dir: &platform.state_dir,
            config_dir: &platform.config_dir,
            backend_filter: backend_filter.as_deref(),
            search_scope,
            selected_sources: selected_sources.as_deref(),
            target,
            root_context_notice_shown,
        };

        match command {
            Commands::Detect(_) => {
                operations::detect::run(&renderer, &discovery.report, verbose > 0)
            }
            Commands::Search(args) => {
                operations::search::run(&context, &args.query, args.exact, args.limit, args.all)?;
            }
            Commands::Install(args) => {
                operations::install::run(&context, &args.package)?;
            }
            Commands::Remove(args) => {
                operations::remove::run(&context, &args.package)?;
            }
            Commands::Update(_) => {
                renderer.phase("Phase 3: Backend metadata/developer update planning");
                let report = operations::update::run(&context)?;
                if report.has_failures() {
                    return Ok(crate::domain::AllpExitCode::PartialFailure.code());
                }
            }
            Commands::Upgrade(_) => {
                let report = operations::upgrade::run(&context)?;
                if report.has_failures() {
                    return Ok(crate::domain::AllpExitCode::PartialFailure.code());
                }
            }
            Commands::List(args) => {
                operations::list::run(&context, args.filter.as_deref(), args.limit, args.no_pager)?;
            }
            Commands::Info(args) => {
                operations::info::run(&context, &args.package, args.full, args.raw)?;
            }
            Commands::Profile(args) => match args.command {
                ProfileCommands::Save(args) => operations::profile::save(&context, &args.name)?,
                ProfileCommands::List(_) => operations::profile::list(&context)?,
                ProfileCommands::Show(args) => operations::profile::show(&context, &args.name)?,
                ProfileCommands::Install(_) => crate::profiles::install_selected(
                    &context,
                    selected_profile.expect("profile validated before dispatch"),
                )?,
                ProfileCommands::Export(args) => {
                    operations::profile::export(&context, &args.name, &args.path)?
                }
                ProfileCommands::Import(args) => {
                    operations::profile::import(&context, &args.path, args.name.as_deref())?
                }
                ProfileCommands::Verify(args) => operations::profile::verify(&context, &args.name)?,
                ProfileCommands::Convert(args) => operations::profile::convert(&context, &args)?,
            },
            Commands::Doctor(args) => {
                let mut report = DoctorReport::collect(
                    platform,
                    &capabilities,
                    &discovery.report,
                    &discovery.detected,
                    self.runner.as_ref(),
                    &crate::backends::universal::snap::snapd_socket_path(),
                );
                if let Some(filter) = args.backend.as_deref() {
                    if !report.retain_backend(filter) {
                        return Err(AllpError::BackendNotDetected(filter.to_owned()));
                    }
                }
                renderer.doctor(&report);
            }
            Commands::Drivers(_) => unreachable!("drivers command exits before backend discovery"),
            Commands::SelfUpdate(_) => unreachable!("self-update exits before backend discovery"),
            Commands::InternalSnapdInstall(_)
            | Commands::InternalReplace(_)
            | Commands::InternalDeferredReplace(_) => unreachable!(),
        }

        Ok(0)
    }

    fn run_early_self_update_phase(
        &self,
        command: &Commands,
        renderer: &Renderer,
        platform: &PlatformContext,
        options: EarlySelfUpdateOptions,
    ) -> AllpResult<EarlySelfUpdateOutcome> {
        match command {
            Commands::SelfUpdate(args) => {
                if std::env::var_os(SELF_UPDATE_COMPLETED_ENV).is_some() {
                    renderer.info_message("Allp self-update completed in this process chain.");
                } else {
                    self.run_self_update(
                        renderer,
                        platform,
                        args.update_channel,
                        args.check_only || args.mutation.dry_run,
                        args.offline,
                        options.no_interactive,
                        options.yes,
                        true,
                    )?;
                }
                Ok(EarlySelfUpdateOutcome::Exit(0))
            }
            Commands::Update(args) => {
                let self_update_completed = std::env::var_os(SELF_UPDATE_COMPLETED_ENV).is_some();
                let test_offline = cfg!(debug_assertions)
                    && std::env::var_os("ALLP_SELF_UPDATE_TEST_OFFLINE").is_some();
                let self_check_offline = args.offline || test_offline;
                if !args.skip_self_update && !self_update_completed {
                    renderer.phase("Phase 1: Allp self-update check");
                    match self.run_self_update(
                        renderer,
                        platform,
                        args.update_channel,
                        args.check_only || options.dry_run,
                        self_check_offline,
                        options.no_interactive,
                        options.yes,
                        !options.json,
                    ) {
                        Ok(SelfUpdatePhase::Updated) => {
                            if args.self_only {
                                return Ok(EarlySelfUpdateOutcome::Exit(0));
                            }
                            let code = reexecute_after_self_update(&platform.current_executable)?;
                            return Ok(EarlySelfUpdateOutcome::Exit(code));
                        }
                        Ok(SelfUpdatePhase::Deferred) => {
                            return Ok(EarlySelfUpdateOutcome::Exit(0));
                        }
                        Ok(SelfUpdatePhase::NoChange) => {}
                        Err(error) if args.self_only => return Err(error),
                        Err(error) => {
                            renderer.warn(&format!("Allp self-update check failed: {error}"));
                            if !options.no_interactive
                                && !confirm_execution(
                                    false,
                                    false,
                                    ConfirmationRequest {
                                        prompt: "Continue with backend updates?".to_owned(),
                                        default_yes: true,
                                        non_interactive_hint: String::new(),
                                    },
                                )?
                            {
                                renderer.info_message("Update cancelled");
                                return Ok(EarlySelfUpdateOutcome::Exit(0));
                            }
                        }
                    }
                } else {
                    renderer.info_message(if args.skip_self_update {
                        "Allp self-update check skipped by --skip-self-update."
                    } else {
                        "Allp self-update already completed in this process chain."
                    });
                }
                if args.self_only {
                    return Ok(EarlySelfUpdateOutcome::Exit(0));
                }
                if args.offline {
                    renderer.info_message(
                        "Offline mode: backend metadata updates were not contacted or executed.",
                    );
                    return Ok(EarlySelfUpdateOutcome::Exit(0));
                }
                renderer.phase("Phase 2: Platform and capability refresh");
                if !renderer.compact() {
                    renderer.info_message(&format!(
                        "{} · {} · {}",
                        platform.os.label(),
                        platform.architecture.as_str(),
                        platform
                            .target_triple()
                            .unwrap_or_else(|| "unsupported release target".to_owned())
                    ));
                }
                Ok(EarlySelfUpdateOutcome::Continue)
            }
            _ => Ok(EarlySelfUpdateOutcome::Continue),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_self_update(
        &self,
        renderer: &Renderer,
        platform: &PlatformContext,
        requested_channel: Option<UpdateChannel>,
        check_only: bool,
        offline: bool,
        no_interactive: bool,
        yes: bool,
        render_check: bool,
    ) -> AllpResult<SelfUpdatePhase> {
        let update_authority = detect_update_authority(platform, self.runner.as_ref());
        if matches!(
            update_authority,
            UpdateAuthority::NativePackageManager { .. }
        ) {
            renderer.self_update_managed(&update_authority, &platform.current_executable);
            return Ok(SelfUpdatePhase::NoChange);
        }
        let state_path = platform.state_dir.join("self-update.json");
        let (channel, persisted) = resolve_update_channel(&state_path, requested_channel)?;
        let client = CurlHttpClient::default();
        let source =
            GitHubActionsBuildSource::official_with_etag(&client, persisted.etag.as_deref());
        let updater = SelfUpdater::new(&source, platform, state_path);
        let check = {
            let _checking = crate::cli::Spinner::start(
                "Checking Allp releases",
                renderer.compact() && !offline,
            );
            updater.check(channel, offline)?
        };
        if render_check {
            renderer.self_update_check(&check);
        }
        if check.availability != UpdateAvailability::Available || check_only {
            return Ok(SelfUpdatePhase::NoChange);
        }
        let release = check
            .release
            .as_ref()
            .expect("available update has a release descriptor");
        let asset = check
            .asset
            .as_ref()
            .expect("available update has a compatible asset");
        let confirmed = confirm_execution(
            no_interactive,
            yes,
            ConfirmationRequest {
                prompt: "Update Allp before continuing?".to_owned(),
                default_yes: true,
                non_interactive_hint:
                    "Review with `allp self-update --check-only`, then run `allp self-update --yes`."
                        .to_owned(),
            },
        )?;
        if !confirmed {
            renderer.info_message("Allp self-update cancelled");
            return Ok(SelfUpdatePhase::NoChange);
        }
        if let Some(identity) = &release.build_identity {
            updater.mark_attempted_build(identity)?;
        } else {
            updater.mark_attempted(release.version)?;
        }
        let staged = stage_release(release, asset, platform)?;
        let outcome = apply_replacement(&staged, platform)?;
        match outcome {
            ReplacementOutcome::Replaced { backup } => {
                renderer.info_message(&format!(
                    "Previous Allp binary saved to {}",
                    backup.display()
                ));
            }
            ReplacementOutcome::RequiresElevation { command } => {
                let plan = ExecutionPlan {
                    backend_id: "allp-self-update".to_owned(),
                    backend_name: "Allp".to_owned(),
                    operation: OperationKind::Update,
                    action: "Atomically replace the installed Allp binary".to_owned(),
                    package_id: Some(format!("allp {}", staged.display_version)),
                    source: Some(format!(
                        "official GitHub {} channel",
                        release.channel.as_str()
                    )),
                    scope: Some(platform.current_executable.display().to_string()),
                    details: vec![("Rollback".to_owned(), "Enabled".to_owned())],
                    command,
                    privilege: PrivilegeRequirement::RootRequired,
                    requires_root: true,
                    interactive: false,
                };
                renderer.planned_operations(std::slice::from_ref(&plan), &runtime_context());
                let status = self.runner.execute(&plan)?;
                if !status.success {
                    return Err(AllpError::CommandFailed {
                        backend: "Allp self-update".to_owned(),
                        command: "privileged atomic replacement".to_owned(),
                        code: status.code,
                        stderr: if status.stderr.trim().is_empty() {
                            status.stdout
                        } else {
                            status.stderr
                        },
                    });
                }
            }
            ReplacementOutcome::DeferredForWindows { staged_binary } => {
                debug_assert_eq!(staged_binary, staged.binary_path);
                let continuation = std::env::args_os().skip(1).collect::<Vec<_>>();
                crate::self_update::schedule_deferred_replacement(
                    &staged,
                    platform,
                    &continuation,
                )?;
                renderer.info_message(
                    "Verified Windows replacement scheduled; Allp will continue after this process exits.",
                );
                return Ok(SelfUpdatePhase::Deferred);
            }
        }
        if let Some(identity) = &release.build_identity {
            updater.mark_successful_build(identity)?;
        } else {
            updater.mark_successful(release.version)?;
        }
        let _ = fs::remove_dir_all(&staged.staging_dir);
        renderer.success_message(&format!(
            "Allp {} installed successfully.",
            staged.display_version
        ));
        Ok(SelfUpdatePhase::Updated)
    }

    #[allow(clippy::too_many_arguments)]
    fn bootstrap_explicit_backend(
        &self,
        filter: &str,
        renderer: &Renderer,
        platform: &PlatformContext,
        capabilities: &mut CapabilityRegistry,
        discovery: &mut DiscoveryResult,
        dry_run: bool,
        no_interactive: bool,
        yes: bool,
        allow_bootstrap: bool,
        privilege_context: &crate::domain::RuntimePrivilegeContext,
    ) -> AllpResult<PrerequisiteOutcome> {
        let Some(entry) = discovery.report.entries.iter().find(|entry| {
            entry.backend_id.eq_ignore_ascii_case(filter)
                || entry.backend_name.eq_ignore_ascii_case(filter)
                || entry
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(filter))
        }) else {
            return Ok(PrerequisiteOutcome::NotNeeded);
        };
        if matches!(
            entry.state,
            DetectionState::Ready | DetectionState::FoundButUnconfigured
        ) {
            return Ok(PrerequisiteOutcome::NotNeeded);
        }
        let Some(requirement) = bootstrap_requirement_for_backend(&entry.backend_id) else {
            return Ok(PrerequisiteOutcome::NotNeeded);
        };
        let provider = select_provider(&requirement, platform, capabilities).ok_or_else(|| {
            AllpError::BackendNotDetected(format!(
                "{} is unavailable and no safe bootstrap provider is configured for this distribution; install {} manually and retry",
                entry.backend_name, requirement.id
            ))
        })?;
        let bootstrap = provider
            .plan(&requirement, platform, capabilities)
            .map_err(AllpError::InvalidInput)?;
        renderer.planned_operations(
            std::slice::from_ref(&bootstrap.execution),
            privilege_context,
        );
        if dry_run {
            renderer.success_message("Dry run complete; prerequisite bootstrap was not executed.");
            return Ok(PrerequisiteOutcome::DryRunComplete);
        }
        let confirmed = confirm_execution(
            no_interactive,
            yes && allow_bootstrap,
            ConfirmationRequest {
                prompt: "Install this required component?".to_owned(),
                default_yes: false,
                non_interactive_hint: "Prerequisite installation requires `--yes --allow-bootstrap` after reviewing the plan."
                    .to_owned(),
            },
        )?;
        if !confirmed {
            return Err(AllpError::InvalidInput(
                "prerequisite bootstrap cancelled".to_owned(),
            ));
        }
        let status = self.runner.execute(&bootstrap.execution)?;
        if !status.success {
            return Err(AllpError::CommandFailed {
                backend: bootstrap.execution.backend_name.clone(),
                command: crate::execution::render_execution_plan_with_context(
                    &bootstrap.execution,
                    privilege_context,
                ),
                code: status.code,
                stderr: if status.stderr.trim().is_empty() {
                    status.stdout
                } else {
                    status.stderr
                },
            });
        }
        capabilities.refresh_executable(&requirement.id);
        *discovery =
            self.detector
                .discover_with_context(self.runner.as_ref(), platform, privilege_context);
        capabilities.apply_discovery(&discovery.report);
        let verified = capabilities
            .executable(&requirement.id)
            .is_some_and(|capability| capability.availability == CapabilityAvailability::Available)
            && discovery.report.entries.iter().any(|entry| {
                (entry.backend_id.eq_ignore_ascii_case(filter)
                    || entry
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(filter)))
                    && matches!(
                        entry.state,
                        DetectionState::Ready | DetectionState::FoundButUnconfigured
                    )
            });
        if !verified {
            return Err(AllpError::BackendNotDetected(format!(
                "{} bootstrap command succeeded, but capability refresh did not verify a ready backend; service activation or manual configuration may still be required",
                requirement.id
            )));
        }
        renderer.success_message(&format!(
            "{} installed and verified through {}.",
            requirement.id,
            provider.id()
        ));
        Ok(PrerequisiteOutcome::Installed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelfUpdatePhase {
    NoChange,
    Updated,
    Deferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EarlySelfUpdateOutcome {
    Continue,
    Exit(u8),
}

#[derive(Debug, Clone, Copy)]
struct EarlySelfUpdateOptions {
    dry_run: bool,
    no_interactive: bool,
    yes: bool,
    json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrerequisiteOutcome {
    NotNeeded,
    DryRunComplete,
    Installed,
}

fn validate_internal_socket(path: &Path) -> AllpResult<()> {
    if !path.is_absolute() {
        return Err(AllpError::InvalidInput(
            "internal snapd socket path must be absolute".to_owned(),
        ));
    }
    Ok(())
}

fn run_internal_replacement(
    staged: &Path,
    destination: &Path,
    version: &str,
    binary: &ExpectedBinary,
    identity: Option<&ExpectedBuildIdentity>,
) -> AllpResult<()> {
    if !staged.is_absolute() || !destination.is_absolute() {
        return Err(AllpError::InvalidInput(
            "internal replacement paths must be absolute".to_owned(),
        ));
    }
    let current = std::env::current_exe()?;
    if current != destination {
        return Err(AllpError::InvalidInput(format!(
            "internal replacement destination does not match the running executable: {}",
            destination.display()
        )));
    }
    let backup = crate::self_update::replace_binary_atomically_verified(
        staged,
        destination,
        version,
        binary,
        identity,
    )?;
    println!("Previous Allp binary saved to {}", backup.display());
    Ok(())
}

fn run_internal_deferred_replacement(
    staged: &Path,
    destination: &Path,
    version: &str,
    binary: &ExpectedBinary,
    identity: Option<&ExpectedBuildIdentity>,
    cleanup_dir: &Path,
    continuation: &[OsString],
) -> AllpResult<()> {
    if !staged.is_absolute() || !destination.is_absolute() || !cleanup_dir.is_absolute() {
        return Err(AllpError::InvalidInput(
            "internal deferred replacement paths must be absolute".to_owned(),
        ));
    }
    crate::self_update::run_deferred_replacement_verified(
        staged,
        destination,
        version,
        binary,
        identity,
        cleanup_dir,
        continuation,
    )
}

fn cleanup_deferred_update(platform: &PlatformContext) {
    let Some(path) = std::env::var_os("ALLP_SELF_UPDATE_CLEANUP_DIR").map(std::path::PathBuf::from)
    else {
        return;
    };
    let safe_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(".allp-update-"));
    if !safe_name || !path.starts_with(&platform.cache_dir) {
        return;
    }
    for _ in 0..20 {
        match fs::remove_dir_all(&path) {
            Ok(()) => break,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                ) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(_) => break,
        }
    }
}

fn persist_deferred_update_success(platform: &PlatformContext) -> AllpResult<()> {
    if std::env::var_os(SELF_UPDATE_COMPLETED_ENV).is_none() {
        return Ok(());
    }
    let Some(version) = std::env::var_os(SELF_UPDATE_VERSION_ENV) else {
        return Ok(());
    };
    let expected_display = version.to_string_lossy();
    let installed_build = crate::build_identity::AllpBuildIdentity::current();
    if installed_build.display_version() != expected_display {
        return Err(AllpError::InvalidInput(format!(
            "deferred self-update completed with build {}, expected {expected_display}",
            installed_build.display_version()
        )));
    }
    let state_path = platform.state_dir.join("self-update.json");
    let mut persisted = state::read_json::<SelfUpdateState>(&state_path)?.unwrap_or_default();
    persisted.last_successful_version = Some(installed_build.base_version);
    persisted.last_successful_build = Some(installed_build);
    state::write_json_atomically(&state_path, &persisted)
}

fn reexecute_after_self_update(executable: &Path) -> AllpResult<u8> {
    let args = std::env::args_os().skip(1).collect::<Vec<OsString>>();
    let mut command = build_reexecute_command(executable, args);
    let status = command.status()?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(1))
}

fn build_reexecute_command(executable: &Path, args: Vec<OsString>) -> Command {
    let mut command = Command::new(executable);
    command
        .args(args)
        .env_clear()
        .env(SELF_UPDATE_COMPLETED_ENV, "1");
    for key in [
        "PATH",
        "HOME",
        "USER",
        "LOGNAME",
        "SHELL",
        "LANG",
        "LC_ALL",
        "TERM",
        "NO_COLOR",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
        "SUDO_USER",
        "SUDO_UID",
        "SUDO_GID",
        "NVM_DIR",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "PYENV_ROOT",
        "PIPX_HOME",
        "PIPX_BIN_DIR",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    command
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn reexecute_command_uses_the_install_path_passed_by_platform_detection() {
        let executable = Path::new("/opt/allp/bin/allp");
        let command = build_reexecute_command(executable, vec![OsString::from("update")]);

        assert_eq!(command.get_program(), executable.as_os_str());
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            vec![OsStr::new("update")]
        );
        assert!(command.get_envs().any(|(key, value)| {
            key == OsStr::new(SELF_UPDATE_COMPLETED_ENV) && value == Some(OsStr::new("1"))
        }));
    }
}
