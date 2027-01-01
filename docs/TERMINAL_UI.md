# Terminal UI

Human output uses icons and color together:

- green `✔` for success, ready, and completed states;
- red `✖` for errors and failed operations;
- yellow `⚠` for warnings, partial coverage, and risky selections;
- cyan `ℹ` for informational details;
- accent styling for headings and selected/next-action content.

Color is disabled when:

- `--no-color` is passed;
- `NO_COLOR` is set;
- stdout is not a TTY;
- JSON output is requested;
- `TERM=dumb`.

JSON output never contains ANSI escape sequences. In the classic stream, native
package-manager output is printed directly. The live maintenance footer
described below keeps that output visible while adding only a safe terminal
projection around it; it never rewrites the planned native command, its
arguments, or its plan-level privilege requirement.

## Inline choices

Follow the [visual guide](TERMINAL_GUIDE.md) or [راهنمای تصویری](TERMINAL_GUIDE.fa.md)
for keyboard controls, preview commands and annotated examples from the terminal.

An interactive user with Node.js 18 or newer can make selections directly in
the existing command. The selector is embedded in the binary and uses built-in
Node modules. No npm install is needed. It draws only its own lines, restores
the terminal before execution and returns indices for Rust to validate.
`--no-tui`, a missing runtime, root sessions and unsupported terminals keep
the classic prompts. Color is optional. Automation and JSON bypass the picker.

- After choosing a search scope, untick any managers to leave out of the search.
  An explicit `--from` or `--scope` bypasses this step.
- Use ↑/↓ to move, Space to toggle, **a** to toggle all visible rows, **/** to
  filter and Enter to continue. Esc clears a filter, returns to the previous
  step or cancels. A filtered selection retains checks outside the filter.
- For interactive maintenance with multiple planned actions, all start checked.
  Selecting a dependent step includes its prerequisites. Unchecking a prerequisite
  removes dependent steps too. Each native batch is a single choice. Allp still
  shows the final commands before confirmation. `--yes` skips this checklist.
- In `search`, `list`, `profile list/show/verify` and `drivers devices/list`,
  press Enter to inspect one result or Esc to close. Use `--verbose` for a
  complete report, or `list --no-pager` to print the entire filtered list.
  A profile mismatch keeps its exit status even after the view closes.
- In `profile install`, all packages remaining after `--without` start checked.
  Clearing a package excludes it from prerequisite and remote checks as well
  as installation. Saved profiles stay intact.
- On Ubuntu, `drivers install` with no names can select packages reported by
  `ubuntu-drivers`. Native recommendations or a sole candidate start checked.
  Kernel-log suggestions alone never enter this checklist. The reviewed command
  names the checked packages and still requires confirmation. Explicit driver
  arguments and unattended runs keep native behavior. `--yes` skips both the
  profile and driver checklists.
- Try `allp install pycharm --dry-run` and `allp upgrade --dry-run`. The
  terminal tests run with `cargo test --test picker` on Linux.

## Scan and package progress

In a color terminal the scan bar counts the managers inspected for the current
operation. It includes checks for applicability. A completed scan says nothing
about whether updates exist or a command has run. The plan keeps the native
commands, their order and privilege labels. The short summary groups routine
checks, keeps failures visible and counts planned actions once. Use --verbose
to see the full phase log, source metadata and individual diagnostics.

An interactive install or removal uses the same bottom progress bar. Its moving
segment indicates activity until the command emits a percentage. Native
percentages may describe individual downloads. The final completed line is
drawn on success. A sudo wrapper can prompt directly on the controlling terminal,
so the package bar waits for stdout in that case. It also yields to partial
native prompts. Bootstrap and native review flows retain their own terminal.

## Live Maintenance Dashboard

Maintenance starts with a target-inspection notice. Interactive color terminals
show the manager currently being checked. `Detected tools` describes local tool
discovery; remote update checks and prerequisites determine which targets are
selected. Failed checks appear before the execution confirmation and again in
the final summary as `Check failed`, with a project path and retry check where
available. A failed target check does not discard independent npm targets.

The final human summary aligns target names, indents multiline diagnostics,
prints an overall outcome, and combines nonzero status totals on one line.
Dry runs retain their planned-operation count and explicit zero executed commands.
If all targets for a detected manager are unavailable, one reason remains
visible by default (for example, Cargo requiring `cargo-update`). Additional
optional unavailable targets remain available with `--verbose`. JSON retains
all records and the existing schema/status values without human notices.

Npm/pnpm registry probes have an explicit 45-second deadline; local probes keep
their shorter default. A timeout reports unknown update availability. Snap Store
connection errors include `snap debug connectivity` guidance and the native
error instead of only a process exit status. This does not change network
configuration or bypass native package-manager decisions.

During interactive updates and upgrades, the progress bar occupies the
bottom row. The row above shows the overall percentage, active task, current
position in the queue and elapsed time. The percentage combines completed
operations with the reported fraction of the current one. For example, a
completed refresh and a 38% upgrade give 69% overall for a two-step queue.

    Progress: [ 69%]  APT · Upgrade installed APT packages        2/2 · 8s
    ███████████████████████████████████████████████░░░░░░░░░░░░░░░░░░░░░░

While a manager is quiet, a moving segment indicates activity without
advancing the measured fill. Native output scrolls above the footer in the
ordinary terminal buffer. The renderer reserves the last column, adapts
to resizes and uses a single bar on terminals under four rows high. It
leaves scroll margins and input modes untouched. It clears the footer
before confirmation or authentication, then restores it afterwards.
Interactive native output is projected immediately even when it does not end
in a newline. While such a partial line is visible, the footer stays suspended
so a package-manager prompt cannot be hidden or overwritten. Interactive
children remain in Allp's foreground process group and can therefore read the
controlling terminal without being stopped by `SIGTTIN`.
It reads the actual terminal width and truncates its own status text before the
last column so the line cannot wrap and corrupt prompt placement. Percentages
reported by a native package manager are reflected in the bar; otherwise the
bar advances as queued operations complete. The normal maintenance summary is
printed after the live line is removed.

During a Snap refresh, the live line can show the active Snap task, including
package names and download percentages reported by the local snapd service.
These percentages describe individual downloads. The bar tracks the Allp queue.
For example, `Snap · Downloading code 91%` shows the current package download;
subsequent phases place the package name before the native task summary.
Temporary snapd read failures show a retrying message and monitoring resumes
without restarting the native refresh. If the initial snapshot cannot be read,
observed tasks are explicitly labeled `System activity:` because Allp cannot
attribute them to its own change. Ambiguous concurrent refreshes are identified
instead of silently returning to a generic action label.

The execution footer starts only for a real maintenance run when all of the following
are true:

- human (non-JSON) output is selected;
- stdin, stdout, and stderr are terminals;
- `TERM` is not `dumb`;
- the command is interactive (not `--no-interactive`); and
- `--no-tui` was not supplied.

Dry runs retain their complete plan and normal summary rather than starting live
progress. Redirected output, JSON, non-interactive maintenance, and `TERM=dumb`
retain the established classic stream so scripts keep a stable contract.
`--no-color` only removes color: it does not disable the progress line.

To force the classic stream in an interactive terminal, use:

```bash
allp update --no-tui
allp upgrade --no-tui
```

### Execution and safety boundary

The process runner remains the only component that prepares a native command,
applies the plan's privilege boundary, and starts the child process. The
progress renderer is an observer: it receives output and timing events after
that work has been decided and cannot rewrite, approve, or elevate a command.

If any selected operation needs administrator access, Allp performs one
interactive `sudo -v` preflight after the final confirmation and before the
progress renderer is created. Its standard streams stay attached to the real terminal;
Allp never reads or stores a password. During dashboard execution, privileged
children use `sudo -n -- …`. Before a later root operation, Allp checks the
cached credential with `sudo -n -v`. Both classic sudo's password-required
diagnostics and sudo-rs's `interactive authentication is required` diagnostic
are treated as renewable credential expiry. If it has expired, the footer is cleared,
an interactive `sudo -v` owns the normal terminal, and the footer is redrawn
only after authentication succeeds. A failed or unavailable revalidation
produces a structured blocked result rather than mixing a password prompt into
the progress output.

For safety, native output shown while progress is active is a terminal-safe
projection: control sequences are removed but readable content is not prefixed
or placed in UI cards. If progress output itself fails, it relinquishes the
stream and the runner falls back to ordinary stdout/stderr forwarding without
interrupting the package-manager operation.

## Search Scope Selector

When an interactive `search` or `install` command has no `--from` and no `--scope`, Allp asks:

```text
Where should Allp search?

[1] Apps and tools
[2] Developer ecosystems
[3] All sources
```

Those are the only initial scope choices. `--scope apps`, `--scope dev`, and `--scope all` select the same flows non-interactively.

## Result Selector

Install result selection uses stable global numbers. Use ↑/↓ or type a result number, then press Enter. The classic pager for large sets has the following controls.

```text
Space       next page
b           previous page
<number>    direct selection by stable result number
/           filter visible results
q / Esc     cancel
Enter       select the highlighted or first visible result where supported
```

Result numbers remain stable across pages and filters. Non-TTY output, redirected stdin/stdout, and JSON output never start the interactive selector.

## Final Confirmation

Every real mutating operation shows the final execution plan before execution confirmation. The prompts are:

- install: `Install this package? [Y/n]`
- remove: `Remove it? [y/N]`
- update batch: `Continue? [Y/n]`
- riskier upgrade batch: `Continue with upgrade? [y/N]`

Dry runs show plans and summaries but never show execution confirmation prompts.
