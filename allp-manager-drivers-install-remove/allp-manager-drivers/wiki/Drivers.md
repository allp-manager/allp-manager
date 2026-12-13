# Driver detection and recommendations

`allp drivers detect` is a read-only Linux hardware inspection command.

For each detected PCI or USB device, Allp reports the currently bound kernel
the active driver and, when possible, local kernel-module candidates:

- If a driver is already bound, that active driver is reported as the current
  recommendation (`recommendation_basis: currently_bound`). This does not
  claim that it is the vendor's newest or highest-performance driver.
- Otherwise, Allp asks `modprobe --resolve-alias` to resolve the device's sysfs
  modalias against the local kernel module alias database. Every valid result
  is reported (`recommendation_basis: modalias`).
- If no candidate can be resolved, the recommendation list is empty and the
  basis is `null`.

The command does not load modules, install packages, remove drivers, or request
administrator privileges. It does not yet identify distro package names or
rank proprietary/vendor alternatives; those require a separate package-aware
recommendation layer.


## Installing and removing driver packages

Allp routes driver-package installation and removal through its existing native
package-manager backends. These commands do not download driver binaries or
load/unload kernel modules directly.

```sh
allp drivers install <package>
allp drivers remove <package>
```

Both commands inherit the normal Allp package-operation safeguards:
- native backend selection and package validation;
- a reviewable execution plan and `--dry-run`;
- explicit confirmation before mutation (unless the user deliberately supplies
  `--yes`);
- privilege handling through Allp's central execution layer.

Optional selectors and safety flags are available as with package operations,
for example `--from apt`, `--dry-run`, `--no-interactive`, and `--yes`.
Removing a package can affect more than one device or system component. Review
the selected package and backend carefully before confirming.

These commands manage packages, not individual kernel modules. They do not
perform `modprobe`, write to `/sys`, blacklist modules, rebuild initramfs, or
change Secure Boot settings. Hardware-specific driver recommendations remain
advisory; the user must select the correct package for their distribution.
