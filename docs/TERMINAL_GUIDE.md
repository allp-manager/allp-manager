# Choosing packages in the terminal

[Allp](../README.md) · [فارسی](TERMINAL_GUIDE.fa.md) · [Terminal behavior](TERMINAL_UI.md)

These examples use Allp 0.6.13. Run Allp as your regular user in an interactive
terminal with Node.js 18 or later. Allp includes the JavaScript menu and uses
only built-in Node modules. The commands in the code blocks below inspect
packages or preview changes.

| Key | Action |
| --- | --- |
| ↑ / ↓ or j / k | Move through the visible rows. |
| Space | Toggle the highlighted checkbox. |
| a | Select all visible rows, or clear them if all are checked. Hidden selections stay checked. |
| / | Type a filter, then press Enter to apply it. |
| Enter | Open a result or continue with the checked items. |
| Esc | Clear the filter, return to the scope menu or leave the current view. |

## 1. Pick the sources for an installation

```sh
allp install pycharm --dry-run
```

Choose **Apps and tools** for desktop apps, system packages and Homebrew.
**Developer ecosystems** covers Python, Node and Cargo in v0.6.13. Builds from `main` also include [Go and PHP/Composer](GO_AND_COMPOSER.md). **All sources**
combines the two groups.

![Three search scopes with Apps and tools highlighted](assets/terminal/scope.png)

Press Enter, then use Space to clear any sources you want to skip. Here Snap
is unchecked. Press Enter to search the other three. Choose a match to see
its proposed installation command. The available sources depend on your machine.

![The PyCharm source list with three of four managers checked](assets/terminal/sources.png)

To target a manager directly, try `allp install git --from apt --dry-run`.
Either `--from` or `--scope` skips the initial source menu.

## 2. Inspect a match or an installed package

```sh
allp search git --from apt --limit 6
allp list --from apt --filter git --limit 6
```

In **Search results**, type `/gui` and press Enter. Press Enter again to
inspect the selected match. A related package can provide different software.

![The git-gui APT search result with its description and match type](assets/terminal/search.png)

In **Installed packages**, the highlighted row shows its version, database
and scope. Enter shows the item and Esc closes the list. Use `--no-pager`
to print the filtered inventory directly.

![Installed packages filtered by git with git-man highlighted](assets/terminal/list.png)

## 3. Review updates and upgrades

```sh
allp update --scope apps --skip-self-update --dry-run
allp upgrade --scope apps --dry-run
```

The first command skips the Allp self-update check. It previews metadata
refreshes for the system and app managers that need them. The completed scan
bar counts sources checked.

![APT and Homebrew metadata refreshes selected after checking four sources](assets/terminal/update.png)

The second command previews upgrades. With multiple planned actions, clear
**Flatpak (User)** to leave the current user's apps alone while keeping
**Flatpak (System)** selected. Required refreshes stay linked to their upgrades.
A native batch, such as an APT upgrade, is one choice. A single action goes
straight to the plan. Check the final command list and the zero executed count.

![Five checked operations including the system Flatpak update, with user Flatpak off](assets/terminal/upgrade.png)

During execution the last two rows show the current operation, elapsed time and
progress. The bar shows activity when the manager supplies no percentage.

![Simulated Cargo output and the live Allp footer at 64 percent](assets/terminal/progress.png)

**Demo only.** This capture uses a simulated Cargo executable. The command in
the image includes `--yes`, which approves execution. To preview a Cargo plan
use `allp upgrade --from cargo --dry-run` instead.

## 4. Restore part of a profile

```sh
allp profile list
allp profile show dev
allp profile install dev --dry-run
```

Substitute an existing profile name for `dev`. In this sample, GIMP is the
only Flatpak entry. Clearing it skips Flatpak setup without editing the saved
profile. To exclude a whole optional manager, add `--without flatpak` or
`--without snap`. These exclusions apply before the checklist.

![Sample dev profile with GIMP unchecked and four packages selected](assets/terminal/profile.png)

## 5. Review Ubuntu drivers

```sh
allp drivers devices
allp drivers list
allp drivers install --dry-run
```

Inspect device bindings first, then review the packages from `ubuntu-drivers`.
The example uses simulated devices and package names. Native recommendations
start checked, as does a sole candidate. The screenshot shows a graphics
driver and a network driver selected. The unselected graphics driver is an
alternative. Choose for your own hardware and review the final native command.

![Sample Ubuntu recommendations with the alternative graphics driver unchecked](assets/terminal/drivers.png)

Explicit driver names skip the checklist. A regular user's hardware report may
be incomplete if some device information requires administrator access.

## Classic output and automation

Use `--no-tui` for classic prompts, `--no-color` for a monochrome terminal,
and `--verbose` for a full report. Root sessions and hosts without a supported
Node runtime use the classic selectors. The Rust progress display works
independently of Node. JSON, redirected output and noninteractive execution
skip the menus. See the [CLI contract](CLI_CONTRACT.md) for automation flags.

The images render terminal captures from the official Linux x86_64 binary.
The header identifies the command and version. **DEMO** identifies sample
data, a test profile or simulated manager output.
