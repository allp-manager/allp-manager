# Allp Driver Manager

**Hardware Detection, Driver Identification & Driver Package
Management**

Allp Driver Manager is designed to identify hardware, detect active
drivers, find compatible kernel modules, and provide driver-package
management through the Allp command-line interface.

## Overview

Driver Manager is a component of Allp that aims to integrate hardware
and driver management with software package management.

The subsystem uses Linux Sysfs hardware information to inspect PCI and
USB devices.

## Implemented Features

### 1. Hardware Detection

-   PCI device detection
-   USB device detection
-   Vendor ID extraction
-   Device ID extraction
-   Subsystem Vendor ID extraction
-   Subsystem Device ID extraction
-   PCI Class Code extraction
-   Detection of the driver currently bound to a device
-   Hardware Modalias extraction

### 2. Hardware Identification

Hardware names are identified using information available on the system:

-   Reading device names from Sysfs
-   Using the PCI IDs database
-   Identifying the hardware vendor
-   Identifying the device model
-   Using Subsystem IDs for more precise model identification

PCI IDs database locations:

-   `/usr/share/hwdata/pci.ids`
-   `/usr/share/misc/pci.ids`
-   `/usr/share/pci.ids`

### 3. Driver Recommendation

The driver recommendation system uses local kernel information.

Current behavior:

-   If a device has an active driver, it is shown as the currently bound
    driver.
-   If no driver is bound, the device Modalias is resolved using
    `modprobe --resolve-alias`.
-   All compatible kernel modules found are presented as candidates.
-   If no compatible module is found, the recommendation list remains
    empty.

The recommendation basis is also identified:

-   `currently_bound`
-   `modalias`

**Note:** This feature is not yet a replacement for vendor-specific
driver package detection, such as NVIDIA package detection.

### 4. Driver Package Management

Allp provides driver package installation and removal through its
existing native package-management backends.

Commands:

``` bash
allp drivers install <package>
allp drivers remove <package>
```

Safety features:

-   Backend selection
-   Package validation
-   Execution plan review
-   Dry-run support
-   Confirmation before system changes
-   Privilege handling

**Note:** These commands manage packages. They do not directly install
or load kernel modules. The user remains responsible for selecting the
appropriate package.

## Commands

### Detect hardware

``` bash
allp drivers detect
```

### Get JSON output

``` bash
allp drivers detect --json
```

### Show detailed information

``` bash
allp drivers detect --verbose
```

### Simulate package installation

``` bash
allp drivers install nvidia-driver --dry-run
```

### Install a package

``` bash
allp drivers install nvidia-driver
```

### Simulate package removal

``` bash
allp drivers remove nvidia-driver --dry-run
```

### Remove a package

``` bash
allp drivers remove nvidia-driver
```

Use `--from` to select a package-management backend where supported.

## Technical Structure

Main modules related to Driver Manager:

  File                          Responsibility
  ----------------------------- --------------------------------
  `src/drivers/models.rs`       Hardware data models
  `src/drivers/detector.rs`     Device detection and analysis
  `src/operations/drivers.rs`   Detection command and output
  `src/operations/install.rs`   Package installation operation
  `src/operations/remove.rs`    Package removal operation
  `src/cli/args.rs`             CLI command definitions
  `src/app/bootstrap.rs`        Command-to-operation wiring

## Hardware Information Model

Each detected device is represented by the `HardwareDevice` model.

Information includes:

-   Bus
-   Address
-   Vendor ID
-   Device ID
-   Subsystem Vendor ID
-   Subsystem Device ID
-   Class Code
-   Hardware Name
-   Hardware Kind
-   Active Driver
-   Modalias
-   Recommended Drivers
-   Recommendation Basis

Hardware categories:

-   Graphics
-   Network
-   Audio
-   Bluetooth
-   USB
-   Other

## Current Limitations

-   Hardware detection is currently implemented for Linux.
-   Exact hardware identification depends on information available in
    Sysfs or the PCI IDs database.
-   Driver recommendations are currently based on kernel modules.
-   Automatic mapping from hardware devices to driver package names has
    not yet been implemented.
-   Package installation and removal use Allp's general
    package-management system.
-   Direct kernel-module loading and unloading are not performed.
-   Blacklisting, initramfs rebuilding, and Secure Boot configuration
    are outside the current feature scope.

## Security Principles

Driver Detection is a read-only operation.

It:

-   Inspects hardware only.
-   Does not load kernel modules.
-   Does not install or remove packages.
-   Does not modify system files.
-   Does not require root privileges for hardware detection.

Package installation and removal use Allp's centralized confirmation and
privilege-management mechanisms.

## Roadmap

-   [x] Driver Manager Architecture
-   [x] PCI Hardware Detection
-   [x] USB Hardware Detection
-   [x] Vendor ID / Device ID Extraction
-   [x] Active Driver Detection
-   [x] JSON Output
-   [x] Hardware Identification
-   [x] Kernel Driver Recommendation
-   [x] Driver Package Installation
-   [x] Driver Package Removal

### Future Development

-   [ ] Automatic Hardware-to-Package Mapping
-   [ ] NVIDIA Driver Detection
-   [ ] AMD Driver Package Detection
-   [ ] Intel Driver Package Detection
-   [ ] Distribution-aware Driver Recommendations
-   [ ] Driver Compatibility Verification
-   [ ] Driver Version Information
-   [ ] Installed Driver Inventory
-   [ ] Driver Installation Recovery
-   [ ] Kernel Module Management

------------------------------------------------------------------------

**Project:** Allp Manager\
**Component:** Driver Manager\
**Language:** Rust\
**Platform:** Linux\
**License:** MIT

Driver Manager is designed to make Linux hardware and driver management
more transparent, predictable, and accessible through the Allp
command-line interface.
