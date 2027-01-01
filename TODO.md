# Allp TODO

Implementation tasks live here. Product direction and larger milestones live in [ROADMAP.md](ROADMAP.md).

## On main after 0.6.13

- [x] Resolve Go modules and install versioned Go commands.
- [x] Manage global PHP packages using Composer and check both README tables against backend capabilities.
- [ ] Validate both managers on more hosts and evaluate Go binary inventory.

## Completed In 0.3.3

- [x] Update repository URL in `Cargo.toml`
- [x] Revalidate Snap install candidates with `snap info` before plan construction
- [x] Treat Snap `snap find` rows as discovery candidates until exact resolution succeeds
- [x] Add classic-confinement Snap install plans
- [x] Normalize decorated Snap publishers into publisher name plus verification state
- [x] Add repository-specific ignore rules and untrack generated command logs
- [x] Add safe root Makefile workflow
- [x] Refresh English and Persian README documentation
- [x] Add source install/reinstall/uninstall Makefile workflow
- [x] Add local-only release prepare/finalize workflow with Git hook
- [x] Add tag-triggered GitHub Release workflow and release-title metadata
- [x] Add temp-repository tests for release automation safety

## Completed In 0.3.4

- [x] Add cross-platform platform context and central executable capability registry
- [x] Add structured backend requirements and Linux bootstrap providers
- [x] Use snapd REST for primary discovery, exact resolution, installation, and change monitoring
- [x] Keep CLI Snap fallback reasoned and block fallback after authoritative REST not-found
- [x] Model Flatpak executable/remotes independently and require explicit Flathub setup
- [x] Exclude failed backends and discard cached results during alternative routing
- [x] Add trusted GitHub self-update with manifest target selection, SHA-256, rollback, and guarded relaunch
- [x] Add `allp doctor`, target-specific CI/release assets, and release-manifest generation

## Completed In 0.4.0

- [x] Restore the Unix `CommandExt` import required by the process-group
  cancellation path.
- [x] Let a local `make reinstall` build take a newer verified continuous
  main-branch build even when both have local/CI revision `1`.
- [x] Strengthen Homebrew's original-user path under sudo, including macOS
  Directory Services account resolution and a deterministic sanitized runtime
  environment.
- [x] Add the inline live maintenance dashboard for real interactive `update`
  and `upgrade`, with native logs, colored outcome cards, a live footer, and
  `--no-tui` classic-stream fallback.

## Completed In 0.5.0

- [x] Add Rust/Cargo package management for crates.io binary tools without
  mutating project manifests or lockfiles.
- [x] Add optional Cargo binary upgrades through the community `cargo-update`
  subcommand.
- [x] Add transactional rpm-ostree package and system-image support for
  Bazzite/Fedora Atomic hosts.
- [x] Disable DNF host mutations on Bazzite and document the Homebrew,
  Flatpak, and container preference before package layering.
- [x] Bump Cargo/release metadata and English/Persian documentation to 0.5.0.

## Remaining Implementation Work

- [ ] Keep native package-manager prompts visible and interactive inside the maintenance TUI
  - Priority: P1
  - Reason: After the user confirms `allp upgrade`, an interactive APT plan can
    wait for its own confirmation while the live footer hides that prompt and
    makes the command appear stuck.
  - Module: `src/cli/tui.rs`, `src/execution/runner.rs`,
    `src/operations/maintenance.rs`, `src/backends/system/apt.rs`
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - `allp upgrade` followed by `y` keeps APT's native confirmation visible
      and accepts terminal input without disabling the TUI globally.
    - `--no-tui` retains the classic native stream and visible prompt.
    - PTY coverage proves that prompt input and Ctrl+C cannot be consumed or
      obscured by the live renderer.

- [ ] Stabilize `-y` as the documented short alias for `--yes`
  - Priority: P1
  - Reason: The alias already works, but it needs an explicit compatibility
    contract so later CLI refactors cannot remove it accidentally.
  - Module: `src/cli/args.rs`, `docs/CLI_CONTRACT.md`, README command examples,
    `tests/cli_fake_path.rs`
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - `allp upgrade -y` and `allp upgrade --yes` produce equivalent plans and
      confirmation behavior.
    - Both forms add APT's native `-y` only after explicit user authorization.
    - CLI help and English/Persian documentation show the short and long forms.

- [ ] Make profile installation transactional at the planning boundary and complete at the reporting boundary
  - Priority: P1
  - Reason: The current package loop can install several entries, stop on the
    first failure, skip the remaining entries, and return without a useful
    per-package summary.
  - Module: `src/profiles.rs`, `src/operations/install.rs`, profile domain
    types, CLI output, `tests/cli_fake_path.rs`
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - Resolve and preflight every profile entry before the first mutation.
    - Render the complete set of exact native commands and request one aggregate
      confirmation instead of prompting once per package.
    - `--yes` skips only that aggregate Allp confirmation, while `--dry-run`
      renders the same plan and executes nothing.
    - After execution starts, an independent package failure does not hide or
      silently skip later entries; every entry receives an explicit outcome.
    - Always print a final profile summary containing installed,
      already-installed, failed, skipped, cancelled, and dry-run counts, then
      return a partial-failure exit code when appropriate.

- [ ] Make saved profile versions explicitly informational rather than pins
  - Priority: P1
  - Reason: `ProfilePackage.version` records the captured version but install
    currently requests only the package ID, so the latest backend-selected
    version can be installed even though the old version is displayed.
  - Module: `src/profiles.rs`, profile JSON/TOML documentation, README files
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - Human output labels the value as `captured version` and states that it is
      not enforced during installation.
    - TOML schema v1 remains readable and existing exported profiles remain
      compatible.
    - Documentation distinguishes inventory snapshots from reproducible
      version-lock or pin files.
    - Tests prove that displaying a captured version cannot be mistaken for a
      versioned native install request.

- [ ] Rewrite the README around user-visible product value
  - Priority: P1
  - Reason: The README grew while important behavior remains hard to discover;
    development and release-maintainer detail currently competes with the
    install, search, safety, and decision flow a new user needs first.
  - Module: `README.md`, `README.fa.md`, maintainer documentation, `Makefile`
    documentation checks
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - Lead with install, search, selection, upgrade, profile, and safety flows.
    - Explain parallel search, scope pruning, JSON `schema_version: 2`, and how
      Allp differs from or complements tools such as topgrade.
    - Correct the no-shell-execution claim by documenting the narrow reviewed
      Homebrew installer-script exception.
    - Move Makefile, local release, and contributor detail into dedicated docs
      and materially shorten both README files without losing Persian parity.
    - Keep installation limitations and the status of `.deb`, `.rpm`, and AUR
      distribution explicit.

- [ ] Replace debug-formatted identity confidence with stable user-facing labels
  - Priority: P2
  - Reason: Rendering `IdentityConfidence` with `{:?}` exposes Rust enum names as
    accidental CLI UX and makes harmless internal renames user-visible changes.
  - Module: `src/domain/software_identity.rs`, `src/cli/output.rs`
  - Target: next 0.6.x maintenance release
  - Acceptance:
    - Add an explicit `Display` or presentation mapping for every confidence
      state.
    - Human-output tests lock the intended labels without changing JSON enum
      compatibility unexpectedly.

- [ ] Broaden backend parser fixture coverage
  - Priority: P1
  - Reason: Real distro output varies more than fake-path fixtures can cover.
  - Module: `src/backends/*`, `tests/fixtures/*`
  - Target: 0.4.x alpha hardening

  Stable search coverage for APT, DNF4/DNF5, Pacman, Flatpak, and Snap is now
  complete; remaining work applies to experimental backend families.

- [ ] Validate experimental Linux-family backends on real distributions
  - Priority: P1
  - Reason: Zypper, APK, XBPS, Portage, eopkg, and swupd are implemented but need host validation.
  - Module: `src/backends/system/family.rs`
  - Target: 0.4.x alpha hardening

- [ ] Add richer `detect --verbose` probes
  - Priority: P2
  - Reason: Current probes are intentionally lightweight; richer version/remotes diagnostics would improve support reports.
  - Module: `src/discovery`, backend probes
  - Target: 0.5

- [ ] Validate Homebrew on macOS and Linuxbrew hosts
  - Priority: P1
  - Reason: Homebrew support is implemented but still marked experimental.
  - Module: `src/backends/homebrew.rs`, `src/bootstrap/homebrew.rs`
  - Target: 0.4.x alpha hardening

- [ ] Validate Cargo and rpm-ostree on real hosts
  - Priority: P1
  - Reason: Parser and plan coverage uses deterministic fixtures; Cargo output
    and Bazzite deployment behavior still need physical-host validation.
  - Module: `src/backends/development/rust.rs`,
    `src/backends/system/rpm_ostree.rs`
  - Target: 0.5.x alpha hardening

- [ ] Validate the live maintenance dashboard in real terminals
  - Priority: P1
  - Reason: PTY coverage proves stream/card/footer behavior, but native prompts,
    Ctrl+C, terminal resize, narrow widths, and long-running real backends still
    need host validation.
  - Module: `src/cli/tui.rs`, `src/execution/runner.rs`,
    `src/operations/maintenance.rs`
  - Target: 0.4.x alpha hardening

- [ ] Expand Python PEP 668 and virtual-environment edge-case tests
  - Priority: P1
  - Reason: Python install/update safety depends on environment ownership and policy details.
  - Module: `src/backends/development/python.rs`
  - Target: 0.4.x alpha hardening

- [ ] Harden Node project/workspace mutation policy
  - Priority: P1
  - Reason: Project-scope package changes can modify manifests and lockfiles.
  - Module: `src/backends/development/node.rs`
  - Target: 0.5

- [ ] Add signal forwarding and Ctrl+C process-group tests
  - Priority: P2
  - Reason: Long-running native commands should terminate predictably.
  - Module: `src/execution/runner.rs`
  - Target: 0.5

- [ ] Harden trusted-path validation before root elevation
  - Priority: P1
  - Reason: Root-required child execution should keep tightening executable trust checks.
  - Module: `src/execution/privilege.rs`
  - Target: 0.5

- [ ] Add an interactive Snap channel chooser
  - Priority: P1
  - Reason: Allp blocks ambiguous or non-stable Snap channels instead of silently choosing; a future UX should let users choose stable tracks and explicitly confirm riskier channels.
  - Module: `src/backends/universal/snap.rs`, CLI prompts
  - Target: 0.5

- [x] Publish checksum-verified prebuilt installation instructions
  - Priority: P2
  - Reason: Release archives can now be installed without a Rust toolchain.
  - Module: `scripts/install-release.sh`, documentation, release workflow
  - Target: next release

- [ ] Publish native `.deb`, `.rpm`, and AUR packages only with repository-owned updates
  - Priority: P1
  - Reason: A native package owns `/usr/bin/allp`; Allp must never replace that
    file behind dpkg, rpm, or Pacman. The runtime guard is implemented, but the
    repository/signing/update delivery path is not.
  - Module: packaging, repository infrastructure, `src/self_update/authority.rs`
  - Target: after the public binary release

## Explicit Non-Goals For 0.5.0

- A general-purpose full-screen TUI beyond the maintenance dashboard
- Plugin marketplace
- Telemetry
- Recommendation engine
- Background daemon
- Allp-owned package cache
- Automatic native confirmation flags
- Universal undo
