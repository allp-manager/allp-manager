# Allp v0.6.13

Choose what to search, install or upgrade directly in the command you run.
Use the arrow keys to move, Space to toggle, `/` to filter, Enter to continue
and Esc to go back or close the list.

## Try it

- `allp search git` lets you narrow the sources, filter matches and inspect one.
  `allp list` does the same for installed packages.
- `allp install pycharm --dry-run` shows the exact command for your selection.
- `allp update --dry-run` and `allp upgrade --dry-run` let you uncheck planned
  operations. Dependencies stay together. Each native batch is a single choice.
- `allp profile list` opens a saved inventory. With `allp profile install NAME --dry-run`,
  uncheck packages to skip their prerequisite checks without editing the profile.
- On Ubuntu, inspect hardware with `allp drivers devices` and browse packages
  with `allp drivers list`. Review checked packages with
  `allp drivers install --dry-run`. Named drivers keep their explicit arguments.

## Live progress

During execution, a wide bar stays below native output, adapts to the terminal
width and yields to prompts. It shows activity until the manager reports a
percentage. Dry runs show the scan and plan without executing native changes.

## Compatibility

The optional selector is embedded and uses Node.js 18+ built-ins. No npm
install is needed. Use `--no-tui` for classic prompts. Root sessions and hosts
without Node.js keep the classic selection flow. JSON, redirected output and
unattended commands stay free of interactive selectors. Progress runs in Rust.
