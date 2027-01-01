# CLI Contract

Official shape:

```text
allp <command> [arguments] [options]
```

Root-level behavior is limited to help and version.

## Commands

```bash
allp detect
allp detect --json
allp detect --verbose

allp search git
allp search git --from apt
allp search git --scope apps
allp search openai --scope dev
allp search chatgpt --scope all
allp search git --exact
allp search git --limit 10
allp search git --all
allp search git --json

allp install git
allp install git --from apt
allp install git --scope apps
allp install openai --scope dev
allp install chatgpt --scope all
allp install git --from apt --dry-run
allp install git --from apt --yes
allp install git --no-interactive
allp install pycharm --from snap --dry-run

allp remove git
allp remove git --from apt
allp remove git --from apt --dry-run

allp update
allp update --from apt
allp update --dry-run
allp update --scope dev --target all --dry-run
allp update --from npm --target project --dry-run
allp update --from pipx --target tools --dry-run
allp update --no-tui
allp update --skip-self-update
allp update --self-only
allp update --check-only
allp update --offline
allp update --update-channel continuous
allp update --update-channel stable
allp update --update-channel prerelease

allp upgrade
allp upgrade --from apt
allp upgrade --dry-run
allp upgrade --scope dev --target all --dry-run
allp upgrade --no-tui
allp upgrade --from aur --dry-run
allp upgrade --from yay --dry-run
allp upgrade --from paru --dry-run

allp list
allp list --from apt
allp list --from apt --filter git
allp list --from apt --limit 50
allp list --from apt --no-pager
allp list --json

allp info git
allp info git --from apt
allp info git --from apt --full
allp info git --from apt --raw
allp info git --json

allp search openai --from python
allp install black --from pipx --dry-run
allp search typescript --from node
allp install typescript --from pnpm --dry-run
allp search git --from brew

allp doctor
allp doctor homebrew
allp doctor --json

allp drivers devices
allp drivers list --json
allp drivers install --dry-run
allp drivers install --yes

allp self-update
allp self-update --check-only
allp self-update --offline
allp self-update --update-channel continuous
allp self-update --update-channel stable
allp self-update --update-channel prerelease
```

[Inline choices](TERMINAL_UI.md#inline-choices) use the existing CLI commands.
For the original prompts and streaming text, pass `--no-tui`. Read-only lists
accept Enter to inspect and Esc to close. `--no-pager` retains plain installed
package listings. `--json` and redirected output never open a selector.
`profile install` applies `--without` before package selection. Only selected
entries participate in prerequisite discovery and installation. Driver
arguments, `--yes` and noninteractive execution bypass the driver checklist.

Profile migration commands are documented in [PROFILE_MIGRATION.md](PROFILE_MIGRATION.md).
`profile verify NAME` is read-only and exits 8 on an inventory mismatch.
`profile convert NAME --to debian|ubuntu|arch|fedora` writes a new profile and
JSON report without installing anything. `--verify` checks availability using
destination managers; `--map FILE` supplies explicit TOML mappings. Incomplete
conversion still writes its report and returns JSON `complete: false`.
`profile install NAME --without snap,flatpak` skips those optional applications.
Prerequisite setup requires interactive confirmation or `--yes --allow-bootstrap`.

AUR is selected by `--from aur`, `--from yay`, or `--from paru`. Default host
upgrade selects one helper, uses AUR-only `-Sua`, and retains native PKGBUILD
review prompts. With no helper, AUR supports inventory and Pacman-based removal.
See [AUR_BACKEND.md](AUR_BACKEND.md).

`--from` accepts backend IDs and documented aliases. Examples: `python`, `pypi`, `pip`, `pipx`, `uv`, `node`, `npm`, `pnpm`, `yarn`, `rust`, `cargo`, `crates.io`, `go`, `golang`, `php`, `composer`, `packagist`, `brew`, `homebrew`, `linuxbrew`, `rpm-ostree`, and `bazzite`.

`--scope` is a broad category selector:

- `apps`: Apps and tools. Searches system package managers, universal application managers, and Homebrew formula/cask sources.
- `dev`: Developer ecosystems. Searches Python/PyPI, Node.js/npm-registry, Rust/crates.io, Go import paths and global PHP/Composer sources. See [Go and PHP support on main](GO_AND_COMPOSER.md).
- `all`: All sources. Displays results in this order: System Packages, Universal Applications, Developer Ecosystems.

`--from` is more precise than `--scope` and selects a backend, source, ecosystem, or installer. Incompatible combinations, such as `--scope dev --from apt`, are rejected with a CLI error. Without `--from` or `--scope`, interactive search and install ask the user to choose exactly one of: Apps and tools, Developer ecosystems, All sources.

Allp never silently chooses between meaningful candidates across ecosystems.

Snap install candidates use a two-stage flow. The primary transport performs wide discovery with snapd REST `GET /v2/find?q=<query>&scope=wide`; that candidate is display-only. After selection, authoritative exact resolution uses `GET /v2/find?name=<canonical-name>`. A recognized `404 snap-not-found` is stale, unavailable for install, and never triggers CLI fallback. CLI `snap find`/`snap info` fallback is limited to socket, connection, unsupported-endpoint, or unrecognized-response failures and records its reason. Exact metadata resolves canonical name, publisher verification, confinement, architecture, channels, stable availability, and installed state. Stale, unavailable, or incompatible results stop before sudo or install. REST classic installation includes `"classic": true`; CLI fallback includes `--classic` only when exact metadata requires it.

For install selection, every result has a stable global number. Large interactive result sets use the built-in selector:

```text
Space       next page
b           previous page
<number>    select that stable result number
/           filter
q / Esc     cancel
Enter       select the highlighted/first visible result where supported
```

Non-TTY and JSON output never start the interactive selector.

Mutating commands support `--yes` / `-y`. This bypasses only Allp's ordinary final confirmation prompt after all package, installer, scope, and target choices are resolved. It does not indiscriminately add native auto-confirm flags, bypass ambiguity or ownership/registry safety, or approve prerequisite/repository changes. Operation-specific flags remain explicit in the plan: APT upgrades use `-y`, while APT metadata refreshes do not. Non-interactive bootstrap requires `--yes --allow-bootstrap` after the plan is displayed.

Development maintenance supports `--target`:

- `project`
- `workspace`
- `global`
- `environment`
- `tools`
- `all`

## Live Maintenance Presentation

Interactive color previews show a separate source scan counter. The counter
tracks planning only and never signals installation or upgrade success.
Install and remove commands can display progress from the existing runner
during execution. The same output flags apply to both.

Interactive updates and upgrades use the bottom two terminal rows during
execution. The progress bar spans the last row, leaving the last column free.
The row above it shows the active backend, task, elapsed time and queue
position. Native output remains in scrollback. The footer yields to native
prompts and to authentication.

`--no-tui` forces the established classic streaming presentation for either
maintenance command:

```bash
allp update --no-tui
allp upgrade --no-tui
```

The option is presentation-only: it never changes a backend plan, native argv,
privilege boundary, confirmation, exit code, or status classification.
`--no-color` keeps the progress line but removes ANSI color. JSON, dry-run,
redirected/non-TTY output, `TERM=dumb`, and `--no-interactive` do not start the
execution progress renderer and retain the normal machine-safe or classic output contract. See
[Terminal UI](TERMINAL_UI.md) for the rendering and fallback details.

## Self-Update And Doctor

`allp update` checks the trusted official GitHub build source before backend updates unless `--skip-self-update`, `--offline`, or the guarded same-process-chain completion marker applies. Fresh state defaults to stable; migrated implicit alpha state remains continuous, and every explicit channel choice remains configured. `--self-only` stops after that phase. `--check-only` and dry run cannot replace the binary. Unsupported targets and native-package-owned binaries leave the installed binary unchanged and ordinary updates can continue.

`allp doctor` is read-only. It reports normalized platform, capability, Snap, Flatpak, backend, install-path, update-source, and data-directory state without exposing credentials. `allp doctor homebrew` scopes output to the shared validated Homebrew locator and its provider history.

## Stable Exit Codes

```text
0   Success
2   Invalid CLI or input
3   Package not found
4   Ambiguous selection / source required
5   Requested backend not detected
6   Unsupported operation
7   Native command failed
8   Partial multi-backend failure
9   Timeout or cancellation
10  Internal error
11  Package manager busy
```

## Error UX

Errors should include recovery steps, such as:

- run `allp detect --verbose`;
- use `--from <backend>`;
- use an exact package ID;
- retry with `allp search <query> --all`.
