# Changelog

All notable changes to Allp will be documented in this file.

## [Unreleased]

### Added

- Resolve and install versioned Go command paths with `--from go`.
- Search, inspect, install, list and remove global PHP packages with Composer.
  Global upgrades require an explicit source or global target.
- Show both sources in the developer picker and check their capabilities
  against the English and Persian README tables.

## [0.6.13] - 2027-01-01

### Release Title

Allp v0.6.13 — Inline Package Selection and Live Progress

### Added

- Pick search sources, filter search and installed results, and inspect a
  package with Enter. Use Space to toggle actions before update or upgrade.
- Browse profiles, compare inventories and choose packages before checking
  their prerequisites. Inspect hardware, review Ubuntu recommendations and
  select specific drivers before confirmation.

### Changed

- Keep progress on the bottom two rows while native output scrolls above it.
  The bar follows terminal resizes and shows activity when a manager supplies
  no percentage. Compact reports group routine checks and retain failures.
- Use `--no-tui` for classic prompts and streaming output. Existing CLI flags,
  machine-readable reports and unattended workflows remain available.

### Known limitations

- Interactive selectors require Node.js 18+ and a normal user terminal. The
  progress display works independently. Native batch upgrades remain a single
  choice. Driver discovery requires Ubuntu's `ubuntu-drivers` tool.

## [0.6.12] - 2026-12-15

### Release Title

Allp v0.6.12 — Native Hardware Driver Detection and Safe Installation

### Added

- Add `allp drivers devices`, `allp drivers list`, and `allp drivers install`
  for Ubuntu hardware detection and driver installation through the native
  `ubuntu-drivers` tool.
- Audit PCI and USB kernel bindings plus readable firmware-load failures, so
  Wi-Fi, Bluetooth, graphics, audio, storage, and other hardware findings are
  not limited to package rows returned by `ubuntu-drivers`.
- Keep Ubuntu's native recommendation authoritative and refuse to guess a
  vendor package when Linux does not expose a verified package mapping.

### Changed

- Root-required plans now read the effective UID directly from the kernel
  credential, so a process already running as root does not receive a nested
  `sudo` command. User-scoped operations still preserve the validated original
  user context when Allp was started through `sudo`.
- Termux noninteractive APT upgrades add dpkg's conffile policy only for the
  approved `allp upgrade --yes` path, preventing a conffile prompt from
  hanging an automated upgrade while preserving existing configuration.

### Fixed

- Add a safe `driver` alias and explicit dry-run/JSON output for driver audits
  and installation plans.
- Make the root privilege decision independent of `/proc` parsing and shell
  probes, which fixes false non-root decisions in restricted/containerized
  environments.

### Known Limitations

- Driver operations require Ubuntu's native `ubuntu-drivers` executable; other
  distributions return a clear unavailable-backend result.
- Driver installation is intentionally limited to packages recommended by
  Ubuntu Drivers. A missing kernel module or firmware without a verified native
  mapping is reported for manual review rather than guessed or downloaded from
  a manufacturer installer.
- The release test suite validates the NVIDIA matching path with a simulated
  PCI/native recommendation fixture and performs read-only hardware smoke
  checks; it does not mutate a physical NVIDIA host during CI.

## [0.6.11] - 2026-11-13

### Release Title

Allp v0.6.11 — Renew Sudo Sessions and Show Live Snap Tasks

### Changed

- Recognize a native Snap preflight deadline as a proven external outage only
  when an independent Store HTTPS probe also times out and Allp never executed.

### Fixed

- Recognize sudo-rs credential expiration after long operations. Interactive
  maintenance safely renews authentication and resumes pending privileged plans;
  noninteractive runs remain blocked without opening a password prompt.

### Included repairs

- Include the live Snap task/percentage display, Snap DNS guidance and truthful
  Homebrew metadata results from the unpublished v0.6.9/v0.6.10 candidates.

### Known Limitations

- Native Store outages remain visible as failed canaries. Only proven failures
  before mutation may be recorded separately; application/mutation failures block release.

## [0.6.10] - 2026-11-13

### Release Title

Allp v0.6.10 — Live Snap Tasks and Truthful Homebrew Updates

### Changed

- Allow the native Snap canary's first installation enough time to bootstrap
  base/snapd snaps and restart the daemon, while preserving every lifecycle check.

### Fixed

- Include v0.6.9's live Snap task progress, DNS recovery guidance and truthful
  Homebrew metadata failure handling in the published Stable release.

### Known Limitations

- The public v0.6.9 source tag is retained unchanged. Its release stopped before
  binary publication after external Snap rate limits and a cold-start timeout.


## [0.6.9] - 2026-11-13

### Release Title

Allp v0.6.9 — Live Snap Tasks and Truthful Homebrew Updates

### Fixed

- Keep Snap task progress visible after temporary snapd read failures, showing
  package names, download percentages, and install/wait/rollback phases.
- Label observed Snap progress as system activity if the initial snapshot is
  unavailable, preserving truthful attribution when concurrent changes exist.
- Treat Homebrew metadata download errors as failures even when its auto-update
  wrapper exits successfully; do not mark the cache fresh or plan dependent upgrades.
- Recognize Snap Store DNS failures with resolver/VPN checks and partial-change
  inspection guidance, preserving native errors without replaying a refresh.

### Known Limitations

- Native downloads still require working system DNS and network access. Progress
  monitoring does not restart refreshes or change VPN/proxy configuration.

## [0.6.8] - 2026-11-12

### Release Title

Allp v0.6.8 — Snap Reliability and Automatic AUR Releases

### Changed

- Automatically reconcile the tested AUR source package after a successful
  published Stable release, with six-hour retries and monotonic version checks.
- Record a proven pre-mutation Snap Store outage separately from exact-source
  CI, while retaining blocking checks for application and mutation failures.
- Wait for pending exact-source checks and run backend canaries automatically on main and prerelease pushes.

### Fixed

- Read colored GitHub Actions logs with both old and new GitHub CLI versions, keeping raw escape sequences inside the validation parser.
- Include the Snap timeout/error-reporting fixes and verified installation lifecycle from the unpublished v0.6.7 candidate.

## [0.6.7] - 2026-11-12

### Release Title

Allp v0.6.7 — Snap Recovery and Native Installation Checks

### Fixed

- Recover read-only Snap discovery and resolution from transient REST timeouts
  through the native CLI, without replaying installations or ignoring exact 404s.
- Report Snap Store refresh HTTP errors and preserve native diagnostic output;
  classify install/removal failures as Failed rather than Busy unless locked.
- Extend the Snap canary to install, run, refresh and remove a real test snap
  on a disposable Ubuntu runner.

### Known Limitations

- Snap Store HTTP errors can still prevent native Snap operations. Connectivity
  checks can pass while a refresh request fails; native errors remain authoritative.
- The new socket recovery applies to read-only lookups. A lost installation
  response is not retried automatically because the operation may already exist.

## [0.6.6] - 2026-11-12

### Release Title

Allp v0.6.6 — Profile Migration, AUR and APT Distribution

### Added

- Verify saved inventories against the host and convert profiles between
  Debian/Ubuntu, Arch and Fedora with explicit mappings and per-package reports.
- Prompt for optional Snap/Flatpak prerequisites before profile installation;
  allow intentionally skipping their applications with `--without`.
- Support AUR search, install, info, inventory, removal and AUR-only upgrades
  using yay or paru. Default upgrades run only one helper after Pacman succeeds.
- Add DEB/RPM artifact packaging, an opt-in artifact build workflow, and a
  checksum-based Homebrew tap formula generator.
- Publish signed Stable APT packages for amd64/arm64 through the dedicated
  `allp-manager/apt` feed, with checksum-verified release packaging, isolated
  APT tests and automated metadata refresh.
- Show read-only Snap refresh task and download details in live maintenance
  progress while preserving native execution and prompts.

### Fixed

- Keep independent npm targets when a project update check fails, use a bounded
  registry-specific deadline, and report the project and retry check.
- Classify Snap Store connectivity failures and preserve native error details
  with a read-only diagnostic command.
- Distinguish detected tools from update readiness; show failed checks before
  confirmation and compact human maintenance totals without hiding an entire
  unavailable manager's reason.
- Refuse profile capture when a detected manager's probe fails instead of
  silently omitting that manager's installed packages.
- Preserve foreign Pacman package ownership in inventories without duplicating
  entries when an AUR helper is installed.

### Known Limitations

- Cross-distribution conversion maps inventories, not complete operating systems,
  configuration or data. Review reports and retain original profiles.
- AUR remains experimental and requires an installed yay/paru for build operations.
  Real helper build/review flows have not been validated on every supported Arch host.
- The independent APT feed requires one-time source/key setup; Debian/Ubuntu
  archive inclusion is a separate review process. Snap channels are not captured.

## [0.6.5] - 2026-11-10

### Release Title

Allp v0.6.5

### Changed

- Report native test results and retain per-platform logs for prerelease branches.
- Keep pip, pipx, uv, npm, pnpm, and Yarn Classic inventories tied to their native
  installer for removal and profile restore.
- Display the three-part version for tagged Stable releases. Public Continuous
  snapshots now require an explicit workflow dispatch.

### Fixed

- Resolve macOS account IDs from Directory Services using its tabular listing.
- Search PyPI without system pip, and use the project's `.venv` consistently
  for pip install, inventory, removal, and maintenance.
- Check pnpm global availability before planning upgrades and explain missing
  optional tools when a backend is explicitly selected.
- Parse tab-delimited search results on newer DNF5 versions while keeping DNF4 support.
- Run Snap CLI fixtures on ARM64 and parse macOS account records consistently in
  Windows tests.

- Report deferred APT packages even when only a count is available, exclude
  residual configuration entries from inventory, and fail metadata refreshes
  when a repository fetch fails.
- Report Flatpak no-op upgrades by installation scope and install the selected
  remote and branch. Keep Pacman repository synchronization in the full upgrade.
- Keep Node project discovery inside the current Git checkout and select one
  manager for automatic project updates. Reject invalid npm outdated reports
  and distinguish local tool versions from upgrade checks.
  Inspect Python packages with the virtual environment's interpreter and use the
  native tool inventories for pipx and uv.
- Require an exact match for unattended installs and report backend failures
  before making unattended removal choices. Keep Snap diagnostics valid UTF-8,
  report truncated probe output, and recover stable update lookup when GitHub
  marks a continuous build as latest.
- Plan pnpm workspaces once from their root and skip projects with no outdated
  packages. Preserve Flatpak installation, branch, and remote in profiles while
  continuing to read existing profiles. Reject invalid npm inventories and
  propagate Homebrew inventory errors. Preserve exact Zypper package names.
- Keep the previous executable after a successful self-update, restore it on
  verification failure, and parse the replacement helper's version argument.
  Replace local state files atomically. Recover the
  release installer's stable-tag lookup when the latest manifest is unavailable.
- Refresh the compiled Git identity after the checked-out branch advances.
- Use the native Snap installer with the resolved channel when a user-local
  Allp build cannot run its privileged snapd installation helper.

### Documentation

- Replace unavailable release-installer download instructions in both READMEs
  and installation wiki pages with source installation using `make install`.
  Document Rust/Cargo prerequisites, `make install-user`, PATH setup and current
  Termux limitations; align the documentation gate with the source workflow.

### Added

- Native WinGet support for the community source on Windows.
- Native package management for the Android Termux app user and Bionic release
  binaries for ARM64 and x86-64.
- Add a manually dispatched Arch User Repository build and publish workflow
  for already published stable releases.
- Release installer `--sync-existing` and repeatable `--replace-existing`
  reconcile explicitly scoped standalone Allp copies with private backups,
  all-target preflight, same-directory atomic replacement, and failure rollback.
  Conflicting PATH copies now stop installation rather than silently shadowing
  the new binary. Package-owned files, symlinks, configuration, package-manager
  caches, and locks are not changed; privilege escalation is never automatic.
- Linux/macOS self-update refuses replacement or elevation when another PATH,
  system, or user installation would remain different from the verified new
  binary. Same-file aliases and copies already matching the new release are
  allowed; diagnostics direct users to the scoped release installer.

## [0.6.4] - 2026-09-13

### Release Title

Allp v0.6.4 — Correct Native Command Identity

### Fixed

- Preserve validated root-required invocation paths instead of executing their
  canonical targets, so multicall symlinks such as `snap -> snapd` retain CLI
  identity in direct-root and sudo execution. Validate the invocation symlink
  chain as well as the canonical target to preserve the privilege boundary.
- APT upgrades use `--with-new-pkgs` to permit required new dependencies without
  allowing package removals, matching `apt upgrade` behavior.
- Report Snap state-lock timeouts as busy and require actual daemon transport
  evidence before claiming daemon unavailability; package names and generic
  daemon diagnostics no longer hide the native failure.

### Validation

- 332 automated tests cover repeated multicall symlink execution, sudo/direct
  command preparation, TUI/classic parity, untrusted alias rejection, APT new
  dependencies, and native Snap state-lock diagnostics.

## [0.6.3] - 2026-09-12

### Release Title

Allp v0.6.3 — Reliable Interactive Maintenance

### Fixed

- Interactive maintenance approval now finalizes backend-native
  noninteractive flags before displaying the plan, so answering `y` runs the
  same reviewed APT `upgrade -y` command as `--yes` instead of waiting on a
  second hidden confirmation.
- Interactive native children remain in Allp's foreground process group and
  newline-less prompts are streamed through the terminal-safe TUI projection,
  preventing `SIGTTIN` stops and invisible package-manager prompts without
  exposing terminal control sequences.

### Validation

- The complete quality gate passes with formatting, all-target checking,
  Clippy warnings denied, 327 automated tests, architecture checks, an
  optimized release build, and documentation validation.

## [0.6.2] - 2026-09-08

### Release Title

Allp v0.6.2 — Reliable Package Profile Snapshots

### Fixed

- Python runtimes without pip no longer block package-profile snapshots; they
  contribute an empty Python inventory instead.
- `profile save` now reports the exact backend inventory failures that prevented
  a complete snapshot and confirms that no partial profile was written.

## [0.6.1] - 2026-09-08

### Release Title

Allp v0.6.1 — Safer Search, Updates, and Package Profiles

### Added

- Structured backend search reports with explicit unrecognized-output,
  incomplete-metadata, and partial-result states.
- Sanitized APT, DNF4/DNF5, Pacman, and Flatpak search fixtures covering valid,
  no-match, malformed, and partial output.
- Domain-level candidate identity groups with stable selection numbers and
  negative coverage preventing same-name unrelated packages from merging.
- The initial auditable cross-backend identity mapping for Firefox across APT,
  DNF, Pacman, Flatpak, and Snap, including confidence provenance.
- A checksum-verifying prebuilt release installer and scheduled real-backend
  canaries for APT, DNF, Pacman, Flatpak, and Snap.
- Native dpkg/rpm/Pacman update-authority detection so built-in self-update
  never overwrites a package-manager-owned binary.
- Experimental TOML package profiles for saving, listing, reviewing, exporting,
  importing, dry-running, and reinstalling backend-qualified package sets.

### Changed

- Fresh installations default to the stable update channel; existing implicit
  alpha state migrates once to continuous and explicit choices remain sticky.
- Noninteractive search without explicit selectors defaults to apps and tools.
- Human search results are compact by default, with identity and backend detail
  under verbose output and clearly separated probable/conflicting regions.
- CLI JSON moved to schema version 2. Search JSON now exposes effective scope,
  candidate groups, backend summaries, and structured parser issues.

### Fixed

- Native output that no longer matches a backend parser cannot be reported as a
  successful no-match result.
- Read-only and offline self-update checks no longer mutate update-channel
  provenance.
- Completed the profile CLI integration omitted across the merged profile PRs,
  restored locked builds, and preflight all required profile backends before
  any package installation begins.

### Known Limitations

- Package profiles preserve backend-qualified package IDs and do not translate
  them across distributions. Saved versions are inventory metadata, not pins,
  and system package inventories can include automatically installed
  dependencies.
- Profile installation executes packages sequentially after backend preflight;
  a package missing from an otherwise available backend can still stop a run
  after earlier packages were installed.
- Interactive APT upgrades in the live TUI can hide the native confirmation
  prompt. Use `allp upgrade --yes` for an approved unattended run or
  `allp upgrade --no-tui` to keep the native prompt visible.

## [0.5.0] - 2026-08-25

### Release Title

Allp v0.5.0 — Homebrew, Rust/Cargo, and Bazzite

### Added

- A Rust/Cargo development backend for crates.io binary tools, including
  search, install, remove, list, info, original-user execution, and optional
  global upgrades through the community `cargo-update` subcommand.
- A transactional rpm-ostree backend for Bazzite and Fedora Atomic-style
  systems, including repository search, package layering/removal, booted
  deployment inventory, rpm-md refresh, and system-image upgrade plans.
- Canonical Rust and Cargo identities, a dedicated Rust package domain, CLI
  aliases, capability documentation, fake-PATH integration coverage, and
  English/Persian release documentation.

### Changed

- Bazzite is recognized as a Fedora-family image-based distribution. DNF host
  mutations are disabled there so package changes route through rpm-ostree.
- rpm-ostree layering plans explain that the change is staged until reboot and
  that Bazzite recommends Homebrew, Flatpak, or containers before host
  layering.
- Cargo host maintenance is restricted to global binary tools and never runs
  project dependency or lockfile mutation commands.
- Confirmed maintenance runs validate administrator access with `sudo -v`
  before the live dashboard starts, then use noninteractive `sudo -n --` for
  root-required children.
- The maintenance footer now labels queue completion explicitly and advances
  only when queued operations finish, never merely because time elapsed.

### Fixed

- Self-update now reports an installed build newer than the selected channel as
  `LocalAhead` and explicitly declines to downgrade instead of calling it up to
  date.
- APT metadata refreshes no longer receive `-y`; the flag remains limited to
  confirmed APT upgrades.
- PTY fake-PATH tests now preserve their isolated PATH inside the spawned shell,
  preventing host-installed developer tools from affecting alternative-search
  coverage.

### Known Limitations

- Cargo upgrade needs the optional community `cargo-update` subcommand.
- Cargo and rpm-ostree parser behavior still needs broader validation on real
  Rust and Bazzite hosts.

## [0.4.0] - 2026-08-13

### Release Title

Allp v0.4.0 — Live Maintenance Dashboard

### Added

- An inline live dashboard for real interactive `update` and `upgrade` runs.
  Native output remains in normal scrollback while colored outcome cards and a
  live footer show the active backend, exact action, elapsed time, and queue
  progress.
- `--no-tui` for the established classic maintenance stream. JSON, dry runs,
  redirected/non-TTY output, `TERM=dumb`, and non-interactive runs retain their
  safe existing contracts automatically.
- A presentation-only process observer, safe terminal-output projection, PTY
  coverage, and a deterministic illustrated dashboard asset for the README.
- A compiled build identity and verified continuous main-branch update channel
  with build revision, commit, workflow/build ID, target, timestamp, and
  provenance diagnostics.

### Changed

- The process runner now centralizes live stdout/stderr forwarding while
  retaining the captured result for native status classification. Dashboard
  failure yields back to classic forwarding without interrupting a mutation.
- Homebrew discovery, doctor, and execution use one revalidated owner-specific
  locator. Elevated user-scoped commands reconstruct a deterministic
  original-user environment through a validated `sudo -H -u` boundary.
- Homebrew metadata refresh prefers `brew update-if-needed`; refresh previews
  contain each Homebrew environment override only once.
- Self-update checks run before backend discovery, fall back deterministically
  across ineligible continuous workflows, and preserve strict manifest,
  checksum, target, and provenance checks.

### Fixed

- Unix release builds import `CommandExt`, restoring the
  `Command::process_group` cancellation path.
- A local development binary installed with `make reinstall` can now replace
  itself with a newer verified continuous build from `main` even when its local
  revision-`1` marker collides with the CI revision. Downgrades and unverified
  identity conflicts remain blocked.
- macOS Homebrew can re-resolve a validated GUI user through Directory Services
  when that account is absent from `/etc/passwd`.
- Install, reinstall, and install-check print the full build identity and
  source commit, preventing a local revision-`1` display from hiding a changed
  checkout.
- System install/reinstall warns when a PATH-shadowing user-local `allp` is
  still selected, so the user-local binary can be rebuilt deliberately.
- APT metadata dependency, phased/held result parsing, Homebrew lock handling,
  and trusted executable/elevation boundaries received regression coverage.

### Known Limitations

- The dashboard has PTY and unit coverage, but package-manager prompts, Ctrl+C,
  resize behavior, and long-running native commands still need validation on
  diverse physical terminals.
- Homebrew's macOS code paths compile for Intel and Apple Silicon and have
  parser coverage; final original-user execution smoke tests still require a
  physical macOS host.

## [0.3.5] - 2026-07-20

### Release Title

Allp v0.3.5 - Pacman Update Planning

### Changed

- Pacman now participates in `allp update` with an explicit `pacman -Sy` package-database synchronization plan and a partial-upgrade policy note.

## [0.3.4] - 2026-07-18

### Release Title

Allp v0.3.4 — Modular Backend Recovery and Secure Self-Update

### Added

- Cross-platform platform context, shared capability registry, structured backend requirements, and APT/DNF/Pacman/Zypper/APK prerequisite providers.
- Primary snapd REST discovery, exact resolution, installation requests, and asynchronous change monitoring, with reasoned CLI fallback.
- Explicit Flatpak installed-without-remotes state and separately confirmed user-scoped Flathub setup.
- Fresh alternative-installer routing that excludes failed backends and discards cached candidates.
- Trusted GitHub self-update with stable/prerelease channels, strict SemVer, release manifests, target selection, ETags, SHA-256 verification, safe extraction, atomic rollback, Windows deferral, and guarded continuation.
- `allp doctor`, platform-aware state paths, Linux/macOS/Windows CI coverage, target binary archives, and release-manifest generation.

### Changed

- `allp update` now has explicit self-update, platform refresh, planning, confirmation, execution, and summary phases, with skip/self-only/check-only/offline controls.
- Prerequisite and remote mutations require separate approval; `--yes` alone cannot bootstrap them, while `--yes --allow-bootstrap` can approve a displayed plan.
- Release CI now builds only advertised native targets and verifies every binary checksum and manifest entry before tag-only publication.

### Fixed

- A valid snapd `404 snap-not-found` is authoritative unavailable and cannot fall through to `snap info`, sudo, or installation.
- Flatpak without remotes is no longer misreported as a package no-match state.
- `Try another installer` no longer reuses or redisplays the failed Snap result.
- Root-owned executable writability uses effective UID/group permissions, and replacement preserves mode/ownership with rollback.

### Known Limitations

- Snap stable-track selection remains conservative when multiple tracks require an explicit choice.
- Existing GitHub releases without a valid target manifest cannot be consumed by automatic self-update.

## [0.3.3] - 2026-07-17

### Release Title

Allp v0.3.3 - Snap Validation and Repository Stabilization

### Added

- Software identity metadata for candidates: name match kind, identity confidence, distribution relationship, software type, canonical identity, official-source flag, and warnings.
- Curated canonical identity catalog for Homebrew, system package managers, universal app managers, Python tools, and Node tools.
- Official Homebrew bootstrap candidate with an explicit native plan that downloads the official installer to a temp file before running it with `/bin/bash`.
- Documentation for software identity, official bootstrap behavior, name collisions, Homebrew bootstrap, and the v0.3.3 test plan.
- Snap install metadata validation through `snap info` after candidate selection.
- Explicit Snap discovery and resolution states so `snap find` rows are treated as unverified discovery candidates until exact metadata resolves.
- Canonical Snap package-name resolution, publisher verification normalization, channel metadata, architecture checks, and installed-state preflight.
- Separate Snap diagnostics for wide discovery and exact resolution commands, including candidate state, stdout, stderr, and exit codes.
- Classic-confinement Snap install plans, including `snap install <package> --classic` when metadata requires it.
- Safe root `Makefile` targets for formatting, checking, testing, architecture checks, release build, quality gate, docs check, running, version, and Git status.
- Source installation targets for `/usr/local/bin/allp`, user-local installs, reinstall/uninstall checks, and PATH diagnostics.
- A local-only release workflow with `make hooks-install`, `make release-prepare`, post-commit release finalization, annotated local tags, source archives, checksums, and finalized local release notes.
- Release title files, `make release-push`, and a tag-triggered GitHub Actions workflow for creating GitHub Releases only from pushed semantic-version tags.
- Temporary-repository release automation tests that avoid creating tags or artifacts in the developer repository.
- Repository-specific `.gitignore` coverage for build output, logs, temp files, editor state, local env files, secrets, caches, and generated packages.
- Complete English and Persian README files for v0.3.3.

### Changed

- Official installer candidates rank before registry package-name collisions.
- Search and install output now labels identity relationships such as `Official installer`, `Exact package name`, and `Conflicting name`.
- `allp install Homebrew` no longer treats the unrelated npm package named `homebrew` as the Homebrew package manager.
- npm global installs preflight the configured global prefix for current-user writability before real execution.
- Snap search publishers such as `jetbrains**` are normalized into publisher name plus verification state instead of storing decoration as part of the publisher.
- Snap search output now labels wide search results as discovery/search matches with availability not yet verified instead of installable exact package names.
- Snap install plans now include release-relevant details such as software title, publisher, channel, confinement, and architectures when available.
- Generated `cargo-check.log` is no longer tracked.
- The crate repository URL now matches the real project remote.
- Local release output under `dist/` and readiness markers under `.release-state/` are ignored while `.githooks/`, release titles, release-note drafts, scripts, documentation, and release metadata remain trackable.

### Fixed

- npm `homebrew` is labeled as a conflicting exact-name match and requires separate default-No identity confirmation for real installation.
- `--yes` does not bypass conflicting-identity confirmation.
- DNF rpmdb failures and missing pip failures now produce targeted Allp diagnostics.
- Raw `snap find` rows no longer become install plans directly.
- Snap search rows that fail exact resolution are reported as unavailable candidates with search status, install status, and native error text.
- PyCharm-like classic Snap packages now plan `snap install <package> --classic` after metadata validation.
- Strict Snap packages no longer receive `--classic`.
- Stale or unavailable Snap search results fail before execution with a targeted diagnostic.
- Snap packages without stable availability, unsupported architecture metadata, or ambiguous stable tracks are blocked before normal install planning.

### Known Limitations

- Snap channel selection is conservative in v0.3.3; when multiple stable tracks need a human choice, Allp stops instead of silently selecting a channel.
- Broader real Snap Store output coverage is still needed beyond the fake fixtures added for this stabilization pass.

## [0.3.2] - 2026-07-15

### Release Title

Allp v0.3.2 — Confirmed Operations and Developer Ecosystem Updates

### Added

- Mandatory final Allp confirmation for every real mutating operation, including one exact install result.
- `--yes` / `-y` to bypass only Allp's final confirmation after choices are fully resolved.
- `--target` for development update and upgrade targets: `project`, `workspace`, `global`, `environment`, `tools`, and `all`.
- Python and Node participation in `allp update` and `allp upgrade` with target-level plans or precise skip reasons.
- npm project/global inspection through native outdated JSON before planning `npm update` or `npm update --global`.
- pnpm project, workspace, global, and latest-upgrade plans using native pnpm commands.
- Yarn major-version detection with Yarn 1 and modern Yarn update command mapping.
- pip active-environment outdated inspection through structured JSON and `python -m pip install --upgrade ...` plans.
- `pipx upgrade-all` and `uv tool upgrade --all` plans for isolated Python tools.

### Changed

- Remove confirmation now defaults to No.
- Upgrade batch confirmation defaults to No for riskier operations.
- Dry runs build real plans but never ask for execution confirmation or invoke sudo.
- Maintenance summaries show skip reasons by default.
- Original-user execution now restores the original user's HOME when de-escalating from sudo.

### Fixed

- Node and Python no longer appear as generic silent skipped backends during update/upgrade.
- Allp running as root still requires operation confirmation but never adds nested sudo.
- `--yes` never adds native package-manager auto-confirm flags.

### Known Limitations

- pip package selection is currently represented in the generated plan from inspected outdated packages; a richer interactive per-package selector remains planned.
- npm latest-crossing project upgrades are conservative and do not invoke external updaters such as npm-check-updates automatically.
- Yarn modern project support uses version-aware native commands, but deeper workspace package selection remains experimental.

### Added

- Command-specific Clap option structs and command-first examples.
- Explicit detection states and capability data in detection reports.
- `Exact`, `Related`, and `Fuzzy` search ranking.
- Bounded default search visibility with per-backend related limits.
- Versioned JSON envelopes for detect, search, list, info, and dry-run maintenance commands.
- Stable alpha exit-code model.
- Backend action descriptions in execution plans and maintenance summaries.
- Per-query timeout handling for captured native query commands.
- Fake-PATH integration tests for discovery, search, install, remove, update dry run, partial failure, JSON purity, and shell-injection resistance.
- Documentation for CLI, JSON, backend contract, capability matrix, and security model.
- Privilege explanation before root-required child execution.
- Interactive confirmation before real update/upgrade execution.
- Snap usability probe during discovery.
- Backend-diverse search limiting.
- Automatic pager support for large human-readable list output.
- `list --filter`, `list --limit`, and `list --no-pager`.
- Curated `info` output with `--full` and `--raw`.
- Experimental Linux package-manager family coverage for Zypper, APK, XBPS, Portage/emerge, eopkg, and swupd.
- Experimental Homebrew/Linuxbrew backend.
- Experimental Python ecosystem backend with PyPI source and pip/pipx/uv installer choices.
- Experimental Node ecosystem backend with npm registry source and npm/pnpm/Yarn installer choices.
- Package-domain grouping for system, universal, Homebrew, Python, and Node candidates.
- Central `PrivilegeRequirement` and runtime privilege context model.
- Original-user de-escalation for sudo-invoked user-scoped plans.
- Colored terminal status icons with `NO_COLOR`, `--no-color`, non-TTY, `TERM=dumb`, and JSON safeguards.
- Documentation for privilege, terminal UI, Linux coverage, Homebrew, Python, and Node.

### Changed

- `install` no longer discards meaningful related matches when one exact match exists across backends.
- `remove` keeps related installed copies visible instead of stopping at the first exact installed match.
- Pacman no longer advertises APT-style `Update`; `Upgrade` uses `pacman -Syu`.
- Human output now uses labels such as `Exact`, `Related`, `Dry run`, and `Failed` instead of raw Rust enum debug forms.
- Multi-backend update/upgrade return exit code `8` on partial failure.
- Update/upgrade output now separates detected-ready backends from selected backends and avoids repeating full commands in the final summary.
- Root-required plans no longer use a backend-local sudo flag; the central runner handles root, normal-user, and original-user execution.
- Python and Node fuzzy registry matches are not automatically installed.

### Known Limitations

- Parser behavior still needs broader validation across real distributions and package-manager versions.
- `detect --verbose` still has limited probes beyond Snap usability.
- Trusted-path validation before root elevation needs hardening before stable release.
- Signal forwarding and process-group cancellation need deeper tests.
- Experimental backend validation is still needed on real Zypper, APK, XBPS, Portage, eopkg, swupd, Homebrew, Python, and Node hosts.
- Python/Node registry search and project-scope policy need deeper hardening before stable release.

## [0.1.0-alpha.2] - 2026-07-13

### Fixed

- Fixed duplicate `Renderer::info` method names.
- Allowed JSON serialization of slices.
- Fixed Pacman parser mutable-borrow conflict.
- Fixed partial moves when reporting install and remove failures.

## [0.1.0-alpha.1] - Unreleased

Initial public alpha target.
