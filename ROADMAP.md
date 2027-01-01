# Allp Roadmap

This roadmap describes direction, not a promise. Allp keeps native package managers as the source of truth.

## Current development

Development focuses on parser reliability, real-host validation, package
identity and safe updates. See [the changelog](CHANGELOG.md) for released
changes and work in progress.

On `main` after v0.6.13, [Go and PHP/Composer](docs/GO_AND_COMPOSER.md)
support explicit Go tool paths and global Composer packages. Broader
host testing and Go binary inventory remain open.

## Current release

[Allp v0.6.13](https://github.com/allp-manager/allp-manager/releases/tag/v0.6.13)
is a public alpha. The [visual guide](docs/TERMINAL_GUIDE.md) covers the
following workflows.

- Browse package sources and results within each command.
- Select maintenance actions or a subset of a saved package profile.
- Inspect hardware and choose Ubuntu drivers with `allp drivers`.
- Follow live install, removal and maintenance progress in the terminal.

### Supported workflows

- command-first CLI for `detect`, `search`, `install`, `remove`, `update`, `upgrade`, `list`, `info`, `doctor`, `drivers`, `profile` and `self-update`;
- interactive search-scope selection;
- paged and numbered install/search result selection;
- `Exact`, `Related`, and `Fuzzy` ranking;
- bounded default search visibility;
- mandatory final confirmation for real mutating operations;
- `--yes` as an Allp-only final-confirmation bypass;
- dry-run execution planning;
- JSON envelopes for supported commands;
- centralized normal-user, root, and original-sudo-user privilege handling;
- live execution progress and native output streaming;
- an inline live dashboard for real interactive `update` and `upgrade`, with
  native logs in normal scrollback, outcome/error cards, a queue-aware footer,
  and `--no-tui` classic-stream fallback;
- stable alpha system/universal backends: APT, Pacman, DNF/DNF5, Flatpak, Snap;
- experimental system-family backends: Zypper, APK, XBPS, Portage/emerge, eopkg, swupd;
- experimental Homebrew/Linuxbrew support and official bootstrap planning;
- experimental Python support for PyPI with pip, pipx, and uv;
- experimental Node support for the npm registry with npm, pnpm, and Yarn;
- experimental Rust/Cargo support for crates.io binary tools, with optional
  `cargo-update` upgrades and no project-lockfile mutation;
- experimental Bazzite/Fedora Atomic support through rpm-ostree, including
  transactional package layering, deployment inventory, metadata refresh, and
  system-image upgrades;
- software identity warnings for known name collisions;
- Snap metadata revalidation before install planning, including canonical names, verified publishers, confinement, stable channels, architecture checks, and installed-state preflight;
- snapd REST as the primary Snap transport, authoritative exact not-found handling, REST installation, and terminal change monitoring;
- explicit Flatpak no-remotes state and separately confirmed Flathub setup;
- structured prerequisite requirements, distro-family bootstrap providers, and `--allow-bootstrap` safety;
- fresh alternative-installer routing with failed-backend exclusions;
- secure official GitHub self-update with strict manifests, checksums, target selection, rollback, Windows deferral, and guarded continuation;
- cross-platform platform/capability diagnostics through `allp doctor`;
- target-specific Linux, macOS, Windows and Android release assets and manifest generation;
- source installation through the root Makefile;
- local release preparation/finalization with tracked release titles and notes, ignored local artifacts, annotated local tags, tag-triggered GitHub Releases, and temp-repository automation tests;
- repository hygiene, Makefile workflow, and refreshed English/Persian documentation.

## Next Stabilization

- Broaden parser fixtures with real native outputs for stable and experimental backends.
- Validate experimental Linux-family backends on real distributions.
- Validate Homebrew on macOS and Linuxbrew hosts.
- Validate Cargo and rpm-ostree behavior on real Rust and Bazzite hosts.
- Validate the live dashboard in real terminals, including package-manager
  prompts, Ctrl+C, narrow terminals, redirects, and long-running backends.
- Expand Python PEP 668 and virtual-environment safety coverage.
- Harden Node project/workspace mutation policy.
- Add a richer interactive Snap channel chooser for multi-track and non-stable choices.
- Improve `detect --verbose` diagnostics for remotes, versions, and configuration.
- Add signal forwarding and Ctrl+C process-group tests.
- Keep tightening trusted-path checks before root elevation.

## Future Commands

- redacted diagnostics/support bundle export
- safe cleanup where native backends support it

## Future Development Ecosystems

- RubyGems
- Maven/Gradle

Development package managers need explicit scopes:

- global tools
- user tools
- active virtual environments
- current projects
- lockfile-owned dependencies

Allp must not silently modify project lockfiles through generic install, update, or upgrade flows.

## Later

- export/import
- history/replay
- configuration
- external backend protocol
- richer full-screen TUI modes beyond maintenance execution
- GUI
- API/SDK

Allp will never promise universal undo.
