# Allp v0.6.12

Allp v0.6.12 adds native Ubuntu hardware-driver support while preserving the
existing package-management and self-update behavior.

## Highlights

- `allp drivers devices` audits hardware and kernel driver bindings.
- `allp drivers list` shows packages reported by Ubuntu's native
  `ubuntu-drivers` tool.
- `allp drivers install --dry-run` shows the exact recommendation and native
  command before any mutation; `allp drivers install --yes` performs the
  explicitly approved install.
- PCI/USB bindings and visible firmware-load failures are included, so Wi-Fi,
  Bluetooth, graphics, audio, and other hardware are not reduced to package
  discovery alone.
- Unknown hardware is reported instead of guessing a vendor installer or an
  unverified package.

## Safety and compatibility

- Root-required operations use the kernel effective UID directly. Running Allp
  as root no longer adds a redundant nested `sudo`; user-scoped operations keep
  the validated original-user context when launched through `sudo`.
- Termux noninteractive APT upgrades now keep dpkg conffile handling
  noninteractive without changing other platforms' APT behavior.
- The feature is Ubuntu-specific and requires the native `ubuntu-drivers`
  executable. Other systems return a clear unavailable-backend result.

## Changelog

See `CHANGELOG.md` section `[0.6.12]`.

## Recent Commits

50ce814 fix: detect effective root without shell probes
4e9cb6b fix: keep Termux upgrades non-interactive
2d6b0de feat: audit kernel hardware drivers
6862474 feat: add ubuntu drivers support

## Local Release Output

- Source archive: `dist/allp-v0.6.12-source.tar.gz`
- SHA-256 file: `dist/allp-v0.6.12-source.tar.gz.sha256`
- Finalized notes: `dist/RELEASE_NOTES_v0.6.12.md`

The archive is generated from the exact annotated tag `v0.6.12` after the release commit.

## Verification

- `make quality` passed locally: 419 tests, Clippy with warnings denied,
  architecture checks, release build, installer regression tests, and release
  validation tests.
- The NVIDIA matching path is covered with a simulated PCI/native Ubuntu
  recommendation fixture. No physical host was mutated by the test suite.

## Checksum

SHA256: _generated during finalization_
