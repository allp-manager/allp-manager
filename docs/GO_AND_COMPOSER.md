# Go tools and global PHP packages

Both backends are experimental on `main` after v0.6.13. To test the checkout
without replacing an installed copy, run `cargo build --locked --release`
and substitute `./target/release/allp` for `allp` below.

Run `allp detect --verbose` to see the managers on your PATH. In an interactive
search or install, choose **Developer ecosystems** or **All sources**. Use
**Space** to toggle a manager and **Enter** to search. Use `--from` to
select a manager directly. The `apps` scope excludes both.

| Source | Required command | Values for `--from` | Scope |
|---|---|---|---|
| Go / Modules | `go` | `go`, `golang` | User command binaries |
| PHP / Composer | `composer` | `php`, `composer`, `packagist` | User's global Composer project |

## Go

```bash
allp search golang.org/x/tools/cmd/stringer --from go
allp info golang.org/x/tools/cmd/stringer --from golang --full
allp install golang.org/x/tools/cmd/stringer@v0.30.0 --from go --dry-run
```

Supply the full import path, optionally followed by `@latest` (the default)
or a version such as `@v0.30.0`. A bare keyword such as `stringer` skips the
Go lookup. Allp uses `go list -m` to resolve the module, trying parent paths
when a subdirectory has no matching module. It keeps the complete command
path and the resolved version in the `go install` plan.

A module match does not establish that a subdirectory is an executable.
Go verifies that when it builds the command. Review the path and version
before executing code from a module. Go manages the binary destination
through `GOBIN` or `GOPATH/bin`. Allp reports unknown installation status
and offers no Go inventory, removal, metadata refresh or bulk upgrade.

## PHP

```bash
allp search php-cs-fixer --from composer
allp info friendsofphp/php-cs-fixer --from php --full
allp install friendsofphp/php-cs-fixer --from composer --dry-run
allp list --from composer --json
allp upgrade --from composer --dry-run
allp remove friendsofphp/php-cs-fixer --from php --dry-run
```

The PHP runtime alone does not expose this source. Allp uses Composer's
configured global repositories. It accepts a `vendor/package` name for
installation and removal, and lists only direct global dependencies.
An uninitialized global project has an empty inventory.

Composer runs with plugins, scripts and interactive prompts disabled.
Allp uses the global project's `composer.json` and leaves the current
application's manifest and lockfile alone. Packages that depend on plugins
or scripts may require separate setup.

A default `allp upgrade` skips Composer. Use `--from composer` or explicitly
include global packages with `--target global` or `--target all`. The latter
two may also select other managers. The plan runs one `composer global update`
for the global project. Composer resolves transitive dependencies as needed.
Neither backend has a standalone `allp update` operation.

Dry runs perform lookups and can use the network and package caches. They
skip the planned install, removal or upgrade command. See the
[capability matrix](CAPABILITY_MATRIX.md) and [CLI contract](CLI_CONTRACT.md).
