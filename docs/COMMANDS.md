# Command Semantics

For interactive examples with screenshots, see the [visual guide](TERMINAL_GUIDE.md)
or [راهنمای تصویری](TERMINAL_GUIDE.fa.md). The optional selector uses Node.js 18+
on a regular user terminal. Use `--no-tui` for classic prompts and output.

## Canonical Shape

```text
allp <command> [arguments] [options]
```

Do document command-first examples:

```bash
allp update --dry-run
allp install git --from apt --dry-run
```

Do not present mutation flags before the command as the primary form.

## `detect`

```bash
allp detect
allp detect --json
allp detect --verbose
```

Shows every built-in backend, detection state, resolved executable paths, and capability names.

## `search <query>`

```bash
allp search git
allp search git --from apt
allp search git --from brew
allp search openai --from python
allp search typescript --from node
allp search git --exact
allp search git --limit 10
allp search git --all
allp search git --json
```

Search uses detected backends with `Search` capability. Backends produce normalized candidates; generic search assigns `Exact`, `Related`, or `Fuzzy`.

Default policy:

- show all exact matches;
- show at most five related matches per backend;
- show at most 25 visible results;
- hide fuzzy matches unless `--all` is used.

Backend failures are reported as issues. Recognized empty output is a completed
zero-result search; unrecognized non-empty output is an incomplete parser error.
Valid candidates from a partially parsed backend remain visible.

Without `--from` or `--scope`, interactive search and installation ask for
a scope. The inline menu then lets you uncheck sources with Space. Enter
on a search result displays details. JSON and noninteractive input default
to apps and tools unless a selector is explicit. Matching names across ecosystems do not imply the same software;
verified identities may be grouped for recognition without choosing a source.

## `install <query>`

```bash
allp install git
allp install git --from apt
allp install git --from apt --dry-run
allp install black --from pipx --dry-run
allp install typescript --from pnpm --dry-run
allp install git --no-interactive
allp install git --from apt --yes
allp install pycharm --from snap --dry-run
```

Flow:

1. discover;
2. search eligible `Search + Install` backends;
3. rank candidates;
4. show meaningful choices;
5. construct an immutable execution plan;
6. print the exact native command;
7. execute unless `--dry-run` is set.

Related matches are kept visible when multiple backends have meaningful candidates. Allp does not assume similar names represent the same software.

When exactly one strong candidate remains and every eligible backend completed successfully, Allp may select that package for planning. Selection is not execution permission: real installs still render the execution plan and ask `Install this package? [Y/n]` unless `--yes` is supplied.

Python, Node, and Rust registry packages show source/registry separately from installer choices. Fuzzy Python, Node, or Rust matches are never installed automatically.

Snap install planning is metadata-gated:

1. primary search uses snapd REST wide discovery and marks results as not yet verified;
2. the selected candidate is resolved exactly with a separate snapd REST name request;
3. exact resolution, not discovery, is the source of truth for installation;
4. Allp uses the canonical `name`, not the display title;
5. publisher decorations such as `**` are stored as verification state;
6. architecture, stable channel, confinement, and installed state are inspected;
7. classic confinement adds REST `"classic": true`, or CLI fallback `--classic`;
8. stale or unavailable results fail before sudo, final confirmation, or any install child process starts.

A recognized snapd `404 snap-not-found` is authoritative stale metadata and cannot trigger `snap info`. CLI fallback is limited to explicit REST transport/compatibility failures and records the reason.

If a Snap has no stable channel, or multiple stable tracks without a safe default, Allp refuses to silently choose candidate, beta, edge, or an arbitrary track.

## `remove <query>`

```bash
allp remove git
allp remove git --from apt
allp remove git --from apt --dry-run
```

Remove queries installed inventories only. It does not search remote repositories first. If multiple installed copies match, the user chooses the backend-owned installation to remove.

## `update`

```bash
allp update
allp update --from apt
allp update --dry-run
allp update --dry-run --json
allp update --scope dev --target all --dry-run
allp update --from npm --target project --dry-run
allp update --from npm --target global --dry-run
allp update --from pip --target environment --dry-run
allp update --from pipx --target tools --dry-run
allp update --from uv --target tools --dry-run
allp update --no-tui
allp update --skip-self-update
allp update --self-only
allp update --check-only
allp update --offline
allp update --update-channel continuous
allp update --update-channel stable
```

Runs a guarded Allp self-update check, refreshes platform/capability state, then runs each detected backend's declared update action. Semantics are backend-owned and shown in the action label.

Examples:

- APT refreshes package metadata.
- DNF refreshes metadata cache.
- Snap and Flatpak report installed package refreshes under `allp upgrade`.
- Use `allp upgrade --from pacman` to synchronize repositories and upgrade installed packages together.
- npm project update uses `npm update` after `npm outdated --json` inspection.
- npm global update uses `npm update --global` after global outdated inspection.
- pnpm checks for outdated global packages before planning global maintenance. Workspace maintenance runs recursively from the workspace root once.
- Yarn update detects the Yarn major version and uses Yarn 1 or modern Yarn commands.
- pip uses the active virtual environment or an existing project `.venv`. From your project root, run `python3 -m venv .venv` to create one (`python -m venv .venv` on Windows). Allp uses that interpreter for installation, inventory, removal, and outdated checks.
- PyPI search and package information can use the public PyPI JSON API when pip is missing. Installing still requires a Python environment with pip, pipx, or uv.
- pipx tools update uses `pipx upgrade-all`.
- uv tools update uses `uv tool upgrade --all`.

Mutating backend operations run sequentially and continue after failures. Any failure returns exit code `8`.

`--skip-self-update` bypasses only the GitHub phase. `--self-only` never runs backend updates. `--check-only` and `--dry-run` do not replace the Allp binary. `--offline` contacts neither GitHub nor backend remote sources. Fresh state defaults to verified `stable`; migrated implicit alpha state remains `continuous`, and any explicit `--update-channel` choice is persisted.

For real execution, Allp first renders the complete plan, explains child-only privilege elevation for root-required plans, and prompts once for the batch. `--no-interactive` cannot provide that confirmation; use `--dry-run`, run interactively, or provide fully resolved choices with `--yes`.

When multiple actions are planned, the inline menu starts with all actions
checked. Removing a prerequisite also clears dependent actions. Rechecking an
upgrade restores its required refresh. Each native batch is one choice. The
checklist is available during dry runs and skipped with `--yes`.

During interactive execution, the bottom two rows show the current backend,
action, elapsed time, queue position and a full-width progress bar. Native logs
remain in scrollback. Use `allp update --no-tui` to force the
classic stream. Live progress is disabled
for JSON, dry runs, redirected/non-TTY output, `TERM=dumb`, and
`--no-interactive`. For selected root-required maintenance plans, Allp performs
one `sudo -v` preflight after final confirmation and before progress starts,
then uses `sudo -n --` for those children. The renderer does not rewrite the
planned native argv or plan-level privilege requirement.

## `upgrade`

```bash
allp upgrade
allp upgrade --from apt
allp upgrade --dry-run
allp upgrade --dry-run --json
allp upgrade --scope dev --target all --dry-run
allp upgrade --from pnpm --target project --dry-run
allp upgrade --from yarn --target project --dry-run
allp upgrade --no-tui
```

Runs each detected backend's declared bulk-upgrade action. Unsupported backends are reported as skipped; Allp does not invent upgrade-all behavior.

Upgrade prompts default to No for riskier batches because they may cross constraints, alter manifests, update lockfiles, or change application behavior.

The same live maintenance footer and `--no-tui` fallback used by `update`
apply to real interactive upgrades. See [Terminal UI](TERMINAL_UI.md) for the
terminal/JSON fallback and safe-output rules.

## `list`

```bash
allp list
allp list --from apt
allp list --from apt --filter git
allp list --from apt --limit 50
allp list --from apt --no-pager
allp list --json
```

Filtering happens before limiting. In the inline list, Enter displays the
highlighted package and Esc closes the list. Classic output groups packages
by backend and can page large inventories using `$PAGER`, `less -FRSX` or
`more`. Redirected output, JSON and `--no-pager` skip the menu and pager.

## `info <query>`

```bash
allp info git
allp info git --from apt
allp info git --from apt --full
allp info git --from apt --raw
allp info git --json
```

First inspects installed inventories. If no installed match exists, it queries remote information through searchable backends.

Default info output is curated: backend, package ID, display name, version, installed state, important normalized fields such as architecture/homepage when available, source, scope, artifact type, and description.

`--full` includes normalized extended metadata. `--raw` prints native backend info output when supported. `--json` returns the structured normalized model.

## `doctor`

```bash
allp doctor
allp doctor homebrew
allp doctor --json
```

Reports platform, user/privilege context, Allp ownership and writability, resolved executable paths, backend states, Snap socket, Flatpak remotes, trusted update source, release target, and data directories. A backend argument scopes the report; `doctor homebrew` includes the shared locator's provider attempts, selected and resolved paths, version, prefix, and owner. It is read-only and does not print credentials.

## `drivers`

```bash
allp drivers devices
allp drivers list --json
allp drivers install --dry-run
allp drivers install --yes
allp drivers install nvidia-driver-550 --dry-run
```

On Ubuntu, this command delegates driver-package detection, recommendation,
and installation to the native `ubuntu-drivers` executable. It also audits
PCI and USB hardware with `lspci -nnk` and `lsusb -t`, checking kernel driver
binding for graphics, network/Wi-Fi, Bluetooth, audio, USB and other devices;
kernel-log firmware load failures are surfaced when readable. `devices` and
`list` report both applicable packages and hardware findings. `install`
detects first. With a complete report and no explicit driver names, the
inline menu can select packages reported by Ubuntu. Recommendations or a
sole candidate start checked. The reviewed plan names the selected packages.
In classic and unattended runs without names, Ubuntu Drivers makes its
native selection at execution time. `--dry-run` never installs a
driver. If Linux exposes no safe package mapping for a missing kernel module,
Allp reports that evidence instead of guessing a package or downloading a
manufacturer installer. Systems without `ubuntu-drivers` return a clear
unavailable-backend error.

## `profile`

```bash
allp profile save dev
allp profile list
allp profile show dev
allp profile export dev dev.toml
allp profile import dev.toml
allp profile import dev.toml --name laptop-dev
allp profile install dev --dry-run
allp profile install dev
```

Package profiles are an experimental, versioned TOML inventory. `save` records
the package IDs and backend IDs returned by installed-package discovery. `show`
and `list` inspect Allp's profile store; `export` and `import` move a profile as
an ordinary TOML file. Import uses the embedded profile name unless `--name`
overrides it.

`install` applies `--without` before showing the package checklist. It verifies
managers and prerequisites for the selected entries before installing any
applications. The selection leaves the stored profile unchanged. It then applies packages sequentially through
the ordinary `allp install` path. Use `--dry-run` before a real restore.

Format version 1 preserves observed package versions as inventory metadata but
does not pin them. Backend IDs are also preserved: Allp does not translate an
APT package into a DNF package or infer cross-ecosystem equivalence. Native
system listings may include dependencies, so exported profiles must be reviewed
before being moved to another host.

New Flatpak entries record the user or default system installation, remote,
and branch when available. Existing profiles without these fields can still
be loaded. Profile restore requires the saved package ID in the chosen backend.
Python and Node tool entries also record their installer so a saved pipx, uv,
pnpm, or Yarn Classic tool uses the same manager when restored.

## `self-update`

```bash
allp self-update
allp self-update --check-only
allp self-update --offline
allp self-update --update-channel continuous
allp self-update --update-channel stable
allp self-update --update-channel prerelease
```

Checks only the trusted official GitHub repository. Continuous candidates must identify a successful trusted main-branch workflow and an unexpired Actions artifact; stable candidates remain semantic-version releases. Compatible assets are selected from the authoritative manifest by OS, architecture, libc, and target, then checked by SHA-256. If the installed build is newer than the selected channel, Allp reports that distinct local-ahead state and does not downgrade. Verification, replacement, rollback, Windows deferral, and guarded re-execution are documented in [SELF_UPDATE.md](SELF_UPDATE.md).
