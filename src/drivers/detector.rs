use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::domain::{AllpError, AllpResult};

use super::models::{HardwareDevice, HardwareKind};

/// Enumerate PCI and USB devices through sysfs.
/// This is intentionally read-only and does not require
/// lspci, lsusb, root privileges, or a package manager.
pub fn detect_hardware() -> AllpResult<Vec<HardwareDevice>> {
    if !cfg!(target_os = "linux") {
        return Err(AllpError::UnsupportedOperation {
            backend: std::env::consts::OS.to_owned(),
            operation: "Linux hardware driver detection".to_owned(),
        });
    }

    let mut devices = Vec::new();

    scan_pci(
        Path::new("/sys/bus/pci/devices"),
        &mut devices,
    )?;

    scan_usb(
        Path::new("/sys/bus/usb/devices"),
        &mut devices,
    )?;

    devices.sort_by(|a, b| {
        (&a.bus, &a.address).cmp(&(&b.bus, &b.address))
    });

    Ok(devices)
}

fn scan_pci(
    root: &Path,
    devices: &mut Vec<HardwareDevice>,
) -> AllpResult<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(());
        }
        Err(error) => return Err(AllpError::Io(error)),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        let class = read_trimmed(path.join("class"));

        let class_num = class
            .as_deref()
            .and_then(|v| {
                u32::from_str_radix(
                    v.trim_start_matches("0x"),
                    16,
                )
                .ok()
            });

        let kind = classify_pci(class_num);

        devices.push(HardwareDevice {
            bus: "pci".to_owned(),
            address: entry
                .file_name()
                .to_string_lossy()
                .into_owned(),

            vendor_id: read_trimmed(path.join("vendor")),
            device_id: read_trimmed(path.join("device")),

            name: None,
            kind,

            driver: bound_driver(&path),
            modalias: read_trimmed(path.join("modalias")),
        });
    }

    Ok(())
}

fn scan_usb(
    root: &Path,
    devices: &mut Vec<HardwareDevice>,
) -> AllpResult<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(());
        }
        Err(error) => return Err(AllpError::Io(error)),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        let Some(vendor_id) =
            read_trimmed(path.join("idVendor"))
        else {
            continue;
        };

        let Some(device_id) =
            read_trimmed(path.join("idProduct"))
        else {
            continue;
        };

        let name = read_trimmed(path.join("product"))
            .or_else(|| {
                read_trimmed(path.join("manufacturer"))
            });

        devices.push(HardwareDevice {
            bus: "usb".to_owned(),

            address: entry
                .file_name()
                .to_string_lossy()
                .into_owned(),

            vendor_id: Some(vendor_id),
            device_id: Some(device_id),

            name,
            kind: HardwareKind::Usb,

            driver: bound_driver(&path),
            modalias: read_trimmed(path.join("modalias")),
        });
    }

    Ok(())
}

fn read_trimmed(path: PathBuf) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn bound_driver(device_path: &Path) -> Option<String> {
    let mut names = Vec::new();

    if let Some(name) =
        driver_link_name(&device_path.join("driver"))
    {
        names.push(name);
    }

    // USB functions are commonly bound at interface level.
    if let Ok(entries) = fs::read_dir(device_path) {
        for entry in entries.flatten() {
            if let Some(name) =
                driver_link_name(&entry.path().join("driver"))
            {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }

    (!names.is_empty()).then(|| names.join(","))
}

fn driver_link_name(path: &Path) -> Option<String> {
    let target = fs::read_link(path).ok()?;

    target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

fn classify_pci(class: Option<u32>) -> HardwareKind {
    match class.map(|value| value >> 16) {
        Some(0x03) => HardwareKind::Graphics,
        Some(0x02) => HardwareKind::Network,
        Some(0x04) => HardwareKind::Audio,
        Some(0x0d) => HardwareKind::Bluetooth,
        _ => HardwareKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::classify_pci;
    use crate::drivers::HardwareKind;

    #[test]
    fn classifies_common_pci_classes() {
        assert_eq!(
            classify_pci(Some(0x030000)),
            HardwareKind::Graphics
        );

        assert_eq!(
            classify_pci(Some(0x020000)),
            HardwareKind::Network
        );

        assert_eq!(
            classify_pci(Some(0x040300)),
            HardwareKind::Audio
        );

        assert_eq!(
            classify_pci(Some(0x0d1100)),
            HardwareKind::Bluetooth
        );

        assert_eq!(
            classify_pci(Some(0x060000)),
            HardwareKind::Other
        );
    }
}
