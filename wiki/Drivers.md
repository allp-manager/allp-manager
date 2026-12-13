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
