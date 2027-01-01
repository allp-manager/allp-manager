# Regression Guardrails

This is the maintainer record for cross-cutting behavior that has previously
regressed or has a high cost of regression. Keep component design detail in its
own document; use this file to record the invariant, its owner, and the proof
that must remain in place.

## Recording a behavior change

For every behavior-changing pull request:

1. Add a concise user-visible entry under `Unreleased` in `CHANGELOG.md`.
2. Add or update the relevant guardrail below, including its owning module and
   automated regression test.
3. Run `make quality`; run any guardrail-specific command shown below when the
   change touches that area.
4. Do not weaken a trust, privilege, or downgrade check merely to make an
   update appear available. Document the new, narrowly scoped exception and
   test both the allowed and rejected cases.

## Active guardrails

| Area | Invariant | Owner and automated proof | Required focused check |
| --- | --- | --- | --- |
| Inline choices and progress | Respect filtered sources, plan dependencies, checked profile entries and explicit driver arguments. Restore the TTY on cancel, resize and native prompts. Keep JSON and redirected output free of selectors. | `src/cli/picker.rs`, `src/cli/tui.rs`, `tests/picker_pty.py` and fake-path CLI tests | `cargo test --test picker` as a Linux user with Node.js 18+ and Python 3, then `make quality`. |
| sudo-rs credential expiry | The native `interactive authentication is required` diagnostic means authentication can be renewed. After a long child finishes, interactive runs must leave the live footer, authenticate through the real terminal once and resume pending root commands without replaying completed work. Noninteractive runs stay blocked and policy/TTY failures stay unavailable. | `src/execution/privilege.rs`; sudo-rs diagnostic fixture and classic/TUI/post-APT and noninteractive expiry regression tests. | `cargo test --lib sudo_rs`; `cargo test --test cli_fake_path sudo_rs_` with PTY access; `make quality`. |
| Live Snap task visibility | Read-only progress monitoring recovers after failed reads and shows package/phase/real download percentage. Without an initial snapshot, label observations as system activity. Never attribute pre-existing or ambiguous changes to the approved operation, replay refresh, or suppress native prompts. | `src/backends/universal/snap/progress.rs`; captured progress fixture and PTY tests for startup/polling failures and unrelated changes. | `cargo test --lib snap::progress`; `cargo test --test cli_fake_path maintenance_tui_` with Unix sockets/PTY available; `make quality`. |
| Homebrew metadata error evidence | A native metadata `Error:` overrides a zero process exit. Neither a freshness timestamp nor dependent outdated/upgrade checks may follow classified failure. Warnings remain non-fatal. | `src/backends/homebrew.rs`, `src/operations/maintenance.rs`; zero-exit download-error fixtures in classic and TUI CLI tests. | `cargo test --lib homebrew`; `cargo test --test cli_fake_path homebrew_`; `make quality`. |
| Snap DNS recovery | Store-host DNS lookup failures retain native evidence and explain resolver/VPN checks. Never replay a refresh or rewrite DNS automatically; inspect partial snapd changes first. | `src/backends/universal/snap.rs`; DNS fixture, classifier and classic/TUI regression tests. | `cargo test --lib snap`; `cargo test --test cli_fake_path snap_`; `make quality`. |
| Self-update parallel identity | Never replace or elevate while leaving a separate Linux/macOS installation different from the verified new binary. Same-file symlink aliases and peers already matching size and SHA-256 are safe. Inspect files only; never execute old peer binaries or mutate them. | `src/self_update/replacement.rs`; parallel-installation tests cover preflight before direct/elevated replacement, exact bytes, missing peers, and valid/broken aliases. | `cargo test --lib self_update::replacement`; `make quality`. |
| Release installation identity | Default installation must stop on differing parallel PATH/system copies. Explicit reconciliation replaces only selected writable standalone copies, backs up old binaries, stages all copies before committing, and rolls back on failure. Never modify symlinks, package-owned files, configuration, caches, or locks, or elevate implicitly. | `scripts/install-release.sh`; `scripts/test-install-release.sh` covers repeated reconciliation, PATH shadows, ownership, symlinks, package ownership, staged/commit/verification failures, and archive verification. | `make installer-test`; included in `make quality` and release CI. |
| Root multicall identity | Validate both canonical target and original invocation symlink chain, but preserve the original invocation path through root-direct and sudo execution. A trusted target must not legitimize a user-controlled alias. | `src/execution/privilege.rs`; `root_required_preparation_preserves_the_validated_invocation_path`, `invocation_chain_rejects_user_alias_even_when_target_is_trusted`, and `snap_multicall_symlink_keeps_cli_identity_across_repeated_maintenance`. | `cargo test --lib execution::privilege` and `cargo test --test cli_fake_path snap_multicall`; `make quality`. |
| APT new dependencies and Snap failure evidence | APT upgrade permits new dependencies with `--with-new-pkgs` but never uses dist/full-upgrade automatically. Snap state-lock timeouts are busy, not daemon-unavailable; a package name alone is not transport evidence. | Backend modules; `apt_upgrade_installs_required_new_dependencies_without_full_upgrade`, `daemon_errors_require_transport_evidence_not_a_package_name`, and `snap_state_lock_timeout_is_busy_not_daemon_unavailable`. | Focused APT/Snap CLI tests and `make quality`. |
| Backend maintenance reporting | APT count-only deferrals and Flatpak no-op messages have their own statuses. Pacman synchronizes repositories only as part of its full upgrade. | Backend modules; `apt_upgrade_reports_unnamed_deferred_packages`, `snap_and_flatpak_upgrade_up_to_date_outputs_are_not_generic_completed`, and `pacman_only_syncs_databases_with_a_full_upgrade`. | `make quality`. |
| Developer project selection | A project lookup stops at its Git checkout boundary. Automatic Node project maintenance follows one declared manager. A failed npm report cannot authorize a project update. | `src/backends/development/node.rs`; Node planner and fake-PATH npm regression tests. | `cargo test --test cli_fake_path npm_` and `cargo test --test cli_fake_path pnpm_`. |
| Stable release selection | A continuous tag returned by GitHub's latest-release endpoint cannot stand in for a stable release. | `src/self_update/github.rs`; `stable_lookup_falls_back_to_semantic_tags_when_latest_is_continuous`. | `cargo test --lib self_update::github`. |
| Backup retention and atomic replacement | A successful standalone self-update retains the previous executable beside the installation. A failed verification restores it. Profile and JSON state writes never move the live file aside first. | `src/self_update/replacement.rs`, `src/state/mod.rs`, and `scripts/test-install-release.sh`; success, rollback, and failed-staging fixtures. | `cargo test --lib self_update::replacement` and `make installer-test`. |
| Scoped Flatpak profiles | A profile can round-trip the same application in the user and system installations. Each replay uses the saved branch and source. | `src/profiles.rs`; `profile_round_trips_both_flatpak_installations_of_one_application`. | `cargo test --test cli_fake_path profile_`. |
| Developer tool ownership | Inventory, removal, and profiles retain the installer. Matching IDs in different installers require an explicit choice before removal. | Node and Python adapters and profile operations; tool ownership CLI fixtures. | `cargo test --test cli_fake_path tool_inventory` and `cargo test --test cli_fake_path python_tools_are_listed`. |
| Unix process execution | A captured or noninteractive Unix child has its own process group so timeout/cancellation can clean up descendants. An interactive executed child remains in Allp's foreground process group so terminal reads cannot stop it with `SIGTTIN`. The trait providing `process_group` must remain imported on Unix. | `src/execution/runner.rs`; runner timeout/descendant tests and `maintenance_tui_exposes_native_prompt_without_newline_and_keeps_child_foreground`. | `make release`, the runner tests, and the focused PTY test through `make quality`. |
| Local reinstall and self-update | `make reinstall` creates a non-official development identity with local revision `1`. It must not be classified as newer than a verified official continuous build merely because that local marker collides with a CI revision. The install target must print the full identity so a short version cannot hide a changed commit. | `src/build_identity.rs`; `verified_continuous_build_replaces_local_reinstall_on_revision_collision`, `unverified_revision_collision_cannot_replace_local_development_build`, and `self_update::tests::local_reinstall_detects_verified_continuous_main_build`. | Build/install a local binary, compare the printed commit with `git rev-parse HEAD`, then run `allp self-update --check-only` after a successful continuous publication. |
| Installed-binary resolution | A system reinstall must not imply that a PATH-shadowing user-local binary was updated. `make install` and `make reinstall` print the installed identity and warn when `command -v allp` resolves outside the selected system target. | `Makefile`; `install-resolution-warning` and `install-check`. | Run `make install-resolution-warning` and `make install-check` after every reinstall; deliberately use `make install-user` when the user-local binary is the intended executable. |
| Update trust and downgrade safety | The local-development exception applies only to an official continuous candidate. Published identity conflicts remain errors, and an older remote build must never replace the installed build. | `src/build_identity.rs`; the collision, integrity-error, and no-downgrade tests named above. | `make quality`; inspect the continuous manifest/workflow identity when changing the source. |
| Homebrew under sudo on macOS | Homebrew runs as the validated original non-root user. GUI accounts absent from `/etc/passwd` are resolved through Directory Services; no ambient `SUDO_*` value alone is trusted. | `src/execution/privilege.rs`, `src/discovery/homebrew.rs`; Directory Services parser tests and Homebrew discovery tests. | `cargo check --all-targets --target x86_64-apple-darwin` and `cargo check --all-targets --target aarch64-apple-darwin`. |
| Developer sources | Both README tables must match registered capabilities. Preserve full Go command paths, ignore bare Go keywords and restrict Composer to explicit global upgrades. | `tests/backend_docs.rs`, `tests/cli_fake_path.rs`, `tests/picker_pty.py` | `cargo test --test backend_docs --test cli_fake_path --test picker` |
| Cargo host scope | Cargo install/remove/upgrade runs as the selected/original user and manages only installed binary crates. Host maintenance must never run project `cargo add`/`cargo update` or silently write manifests and lockfiles. | `src/backends/development/rust.rs`; backend unit tests and `rust_from_cargo_uses_crates_io_and_never_mutates_a_project_manifest`. | `cargo test --lib backends::development::rust` and the focused CLI fake-PATH test. |
| Bazzite host routing | Bazzite host mutations use transactional rpm-ostree plans. DNF is unavailable on Bazzite, layering is labeled as a last resort, and Allp never reboots automatically. | `src/backends/system/dnf.rs`, `src/backends/system/rpm_ostree.rs`; backend unit tests and `rpm_ostree_bazzite_alias_plans_transactional_host_layering`. | `cargo test --lib rpm_ostree` and the focused CLI fake-PATH test. |
| Live maintenance dashboard | The dashboard is presentation-only: it must not change native argv, plan privilege, confirmation, exit classification, inherited stdin, or JSON/classic output behavior. In an eligible interactive terminal, native logs and newline-less prompts remain visible through a terminal-safe projection while the footer never overwrites a partial prompt. On UI I/O failure, normal stream forwarding resumes. | `src/execution/runner.rs`, `src/cli/tui.rs`, `src/operations/maintenance.rs`; `execution_observer_receives_both_streams_without_changing_final_status`, TUI unit tests, `interactive_apt_upgrade_confirmation_adds_native_yes_before_tui_execution`, and `maintenance_tui_exposes_native_prompt_without_newline_and_keeps_child_foreground`. | `cargo test --lib tui` and `cargo test --test cli_fake_path maintenance_tui -- --nocapture`. |
| Profile completeness and conversion | Failed detected-manager probes must prevent partial capture. Conversion preserves the original and records every source entry, including omitted or unverifiable packages. Missing optional portable managers must not erase their application IDs. | `src/profiles.rs`, `src/profiles/conversion.rs`; `tests/profile_conversion_aur.rs` covers completeness, destructive-path rejection, unavailable versus failed lookups and retained portable applications. | `cargo test --test profile_conversion_aur`; `make quality`. |
| AUR upgrade dependency and native review | Default maintenance selects one installed AUR helper, upgrades only AUR packages and requires a selected Pacman upgrade to succeed first. Stale metadata overrides do not bypass this dependency. Native review prompts stay enabled. | `src/backends/system/aur.rs`, `src/operations/maintenance.rs`; `default_upgrade_runs_one_aur_helper_after_pacman` and `pacman_failure_blocks_aur_even_with_stale_metadata_override`. | `cargo test --test profile_conversion_aur`; `make quality`. |
| Stable release evidence | Exact-source CI, WinGet and Termux must pass. Every native backend canary must pass except a proven Snap Store outage before mutation; that exception is recorded explicitly in release notes. A native preflight deadline requires exit 124, skipped Allp discovery and an independent HTTPS timeout to the exact Store host with HTTP 000. Unknown failures, started mutations, cancelled jobs and failures in another backend block publication. | `scripts/validate-release-runs.py`; policy tests include wrong commits, parser errors, incomplete jobs, missing/healthy/wrong-host probes and post-mutation failures. | `make distribution-test`; release validation artifact. |
| Automatic AUR publication | Only a published Stable release matching a successful trusted Release run can trigger automatic publication. Source checksum/commit and native Arch build/install checks precede SSH access. Reconciliation is idempotent and cannot downgrade; prereleases and branch builds cannot publish automatically. | `.github/workflows/aur.yml`, `scripts/resolve-aur-release.py`, `packaging/aur/PKGBUILD`; manual build-only and six-hour retry paths. | `make distribution-test`; native AUR workflow and public AUR version. |
| Profile prerequisites | Missing Snap/Flatpak prerequisites and Flathub setup require explicit opt-in and successful redetection before application installation. Dry runs never bootstrap a manager. | `src/profiles/prerequisites.rs`, `src/operations/profile.rs`; prerequisite fixtures in `tests/profile_conversion_aur.rs`. | `cargo test --test profile_conversion_aur`; `make quality`. |
| Maintenance check evidence | A failed npm project query must retain independent global results. Snap Store failures retain native errors and do not become missing-package claims. Human rendering preserves structured JSON results. | Node/Snap adapters and renderer; npm fake-PATH fixtures and `store_connectivity_errors_are_distinct_from_missing_snap_packages`. | `cargo test --test cli_fake_path npm_`; `make quality`. |
| Signed APT archive | Publish only verified Stable assets, retain immutable package versions and by-hash indexes, and require valid metadata signatures. Archive tests must isolate APT sources/state and never install on the host. | `scripts/prepare-apt-release.py`, `scripts/build-apt-repository.py`, `scripts/test-apt-repository.py`; signature rejection, immutable package and isolated resolution checks. | `make package-apt-test`; dedicated archive publication workflow. |
| Snap transient transport and native failure evidence | Only read-only operations may retry transient socket timeouts through the CLI. Exact missing-package responses and lost mutation responses must never authorize another install. Refresh HTTP errors retain native evidence; non-lock install/remove failures are Failed, not Busy. | Snap REST policy/unit tests and Snap HTTP-timeout/install/remove CLI fixtures; backend canary installs, runs, refreshes and removes hello-world on a disposable runner. | `cargo test --lib snap`; `cargo test --test cli_fake_path snap_`; native Snap canary. |

## Change record

### 2026-09-13 — root multicall execution and native upgrade outcomes

- Preserved validated invocation paths for both root-direct and sudo commands,
  including repeated Snap symlink execution with classic and live TUI output.
- Extended trust checks to the invocation symlink chain rather than weakening
  canonical target ownership and directory-permission validation.
- Added APT new-dependency upgrade coverage without automatic removals, and a
  real Snap state-lock-timeout fixture with truthful busy classification.

### 2026-09-12 — interactive maintenance confirmation and native prompts

- Made interactive `y` approval finalize the same backend-native maintenance
  flags as `--yes` before the exact plan is rendered; confirmed APT upgrades
  now display and execute `upgrade -y`.
- Kept interactive executed children in the foreground process group so reads
  from the controlling terminal cannot be stopped by `SIGTTIN`.
- Streamed sanitized partial native output immediately and suspended the live
  footer while a newline-less prompt is visible.
- Added PTY regressions for interactive APT confirmation, native prompt input,
  footer placement, and terminal-control sanitization.

### 2026-08-13 — local reinstall update detection, Unix runner, and macOS Homebrew

- Imported Unix `CommandExt` for `Command::process_group`, restoring release
  builds that use the captured-process cancellation path.
- Allowed a non-official local development build from `make reinstall` to take
  a newer verified continuous build, including the local revision-`1`
  collision. The exception does not permit unverified candidates, published
  identity conflicts, or downgrades.
- Added a macOS Directory Services fallback for Homebrew's validated original
  user lookup, including supplementary group lookup, so normal GUI accounts do
  not disappear when Allp is invoked with `sudo`.
- Made install, reinstall, and install-check print the complete build identity
  and expected source commit instead of a short local version that cannot
  distinguish two revision-`1` development builds.
- Added an explicit PATH-shadow warning after system install/reinstall, because
  a separate `~/.local/bin/allp` must be rebuilt deliberately rather than being
  mistaken for the just-updated `/usr/local/bin/allp` binary.
- Proof recorded for this change: `make quality`, `make release-workflow-test`,
  the macOS target checks above, a temporary-path `make reinstall`, and a live
  `self-update --check-only` against the verified continuous artifact.

### 2026-08-13 — live maintenance dashboard

- Added an inline dashboard for real interactive `update` and `upgrade`
  execution. It preserves normal scrollback and package-manager stdin instead
  of taking over the terminal with an alternate screen.
- Routed runner output/timing through a presentation-only observer so native
  commands, arguments, privilege preparation, and result classification remain
  centralized in the runner. Terminal control bytes are removed from the
  dashboard projection.
- Kept JSON, dry-run, redirected/non-TTY, `TERM=dumb`, non-interactive, and
  explicit `--no-tui` runs on the classic output contract. A failed dashboard
  writer gives output handling back to the runner rather than stopping a native
  mutation.
- Proof recorded for this change: TUI unit tests, runner observer tests, and
  PTY integration coverage for native logs, state cards, progress footer, and
  `--no-tui` fallback.
