use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::domain::{AllpError, AllpResult};

use super::models::{HardwareDevice, HardwareKind};

/// Enumerate PCI and USB devices through sysfs.
/// This is intentionally read-only.
pub fn detect_hardware() -> AllpResult<Vec<HardwareDevice>> {
    if !cfg!(target_os = "linux") {
        return Err(AllpError::UnsupportedOperation {
            backend: std::env::consts::OS.to_owned(),
            operation: "Linux hardware driver detection".to_owned(),
        });
    }

    let mut devices = Vec::new();
    let pci_ids = load_pci_ids();

    scan_pci(
        Path::new("/sys/bus/pci/devices"),
        &mut devices,
        pci_ids.as_ref(),
    )?;
    scan_usb(Path::new("/sys/bus/usb/devices"), &mut devices)?;

    devices.sort_by(|a, b| (&a.bus, &a.address).cmp(&(&b.bus, &b.address)));

    Ok(devices)
}

fn scan_pci(
    root: &Path,
    devices: &mut Vec<HardwareDevice>,
    pci_ids: Option<&PciIds>,
) -> AllpResult<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(AllpError::Io(error)),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        let class_code = read_trimmed(path.join("class"));

        let class_num = class_code
            .as_deref()
            .and_then(|value| u32::from_str_radix(value.trim_start_matches("0x"), 16).ok());

        let kind = classify_pci(class_num);
        let vendor_id = read_trimmed(path.join("vendor"));
        let device_id = read_trimmed(path.join("device"));
        let subsystem_vendor_id = read_trimmed(path.join("subsystem_vendor"));
        let subsystem_device_id = read_trimmed(path.join("subsystem_device"));
        let name = read_trimmed(path.join("label")).or_else(|| {
            pci_ids.and_then(|ids| {
                ids.device_name(
                    vendor_id.as_deref()?,
                    device_id.as_deref()?,
                    subsystem_vendor_id.as_deref(),
                    subsystem_device_id.as_deref(),
                )
            })
        });

        let driver = bound_driver(&path);
        let modalias = read_trimmed(path.join("modalias"));
        let (recommended_drivers, recommendation_basis) =
            recommend_drivers(driver.as_deref(), modalias.as_deref());

        devices.push(HardwareDevice {
            bus: "pci".to_owned(),
            address: entry.file_name().to_string_lossy().into_owned(),

            vendor_id,
            device_id,

            subsystem_vendor_id,
            subsystem_device_id,

            class_code,

            name,
            kind,
            driver,
            modalias,
            recommended_drivers,
            recommendation_basis,
        });
    }

    Ok(())
}

fn scan_usb(root: &Path, devices: &mut Vec<HardwareDevice>) -> AllpResult<()> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(AllpError::Io(error)),
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        let Some(vendor_id) = read_trimmed(path.join("idVendor")) else {
            continue;
        };

        let Some(device_id) = read_trimmed(path.join("idProduct")) else {
            continue;
        };

        let name =
            read_trimmed(path.join("product")).or_else(|| read_trimmed(path.join("manufacturer")));

        let driver = bound_driver(&path);
        let modalias = read_trimmed(path.join("modalias"));
        let (recommended_drivers, recommendation_basis) =
            recommend_drivers(driver.as_deref(), modalias.as_deref());

        devices.push(HardwareDevice {
            bus: "usb".to_owned(),
            address: entry.file_name().to_string_lossy().into_owned(),

            vendor_id: Some(vendor_id),
            device_id: Some(device_id),

            subsystem_vendor_id: None,
            subsystem_device_id: None,

            class_code: None,

            name,
            kind: HardwareKind::Usb,
            driver,
            modalias,
            recommended_drivers,
            recommendation_basis,
        });
    }

    Ok(())
}

#[derive(Debug, Default)]
struct PciIds {
    vendors: HashMap<String, String>,
    devices: HashMap<(String, String), String>,
    subsystems: HashMap<(String, String, String, String), String>,
}

impl PciIds {
    fn parse(contents: &str) -> Self {
        let mut ids = Self::default();
        let mut current_vendor: Option<String> = None;
        let mut current_device: Option<String> = None;

        for raw_line in contents.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim_end();
            if line.trim().is_empty() || line.starts_with('C') {
                continue;
            }

            let indent = line.len() - line.trim_start_matches('\t').len();
            let mut fields = line.split_whitespace();
            let Some(first) = fields.next() else { continue };
            let second = fields.next();

            match indent {
                0 if is_hex_id(first, 4) => {
                    let name = std::iter::once(second.unwrap_or(""))
                        .chain(fields)
                        .collect::<Vec<_>>()
                        .join(" ");
                    if name.is_empty() {
                        continue;
                    }
                    let id = first.to_ascii_lowercase();
                    current_vendor = Some(id.clone());
                    current_device = None;
                    ids.vendors.insert(id, name);
                }
                1 if is_hex_id(first, 4) => {
                    if let Some(vendor) = current_vendor.as_ref() {
                        let name = std::iter::once(second.unwrap_or(""))
                            .chain(fields)
                            .collect::<Vec<_>>()
                            .join(" ");
                        if name.is_empty() {
                            continue;
                        }
                        let id = first.to_ascii_lowercase();
                        current_device = Some(id.clone());
                        ids.devices.insert((vendor.clone(), id), name);
                    }
                }
                2 => {
                    if let (Some(vendor), Some(device), Some(sub_device)) =
                        (current_vendor.as_ref(), current_device.as_ref(), second)
                    {
                        let name = fields.collect::<Vec<_>>().join(" ");
                        if is_hex_id(first, 4) && is_hex_id(sub_device, 4) && !name.is_empty() {
                            ids.subsystems.insert(
                                (
                                    vendor.clone(),
                                    device.clone(),
                                    first.to_ascii_lowercase(),
                                    sub_device.to_ascii_lowercase(),
                                ),
                                name,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        ids
    }

    fn device_name(
        &self,
        vendor: &str,
        device: &str,
        subsystem_vendor: Option<&str>,
        subsystem_device: Option<&str>,
    ) -> Option<String> {
        let vendor = normalize_hex_id(vendor);
        let device = normalize_hex_id(device);
        let vendor_name = self.vendors.get(&vendor);
        let device_name = self.devices.get(&(vendor.clone(), device.clone()));

        let subsystem_name = subsystem_vendor.zip(subsystem_device).and_then(|(sv, sd)| {
            self.subsystems.get(&(
                vendor.clone(),
                device.clone(),
                normalize_hex_id(sv),
                normalize_hex_id(sd),
            ))
        });

        match (vendor_name, device_name, subsystem_name) {
            (Some(vendor), Some(device), Some(subsystem)) => {
                Some(format!("{vendor} {device} ({subsystem})"))
            }
            (Some(vendor), Some(device), None) => Some(format!("{vendor} {device}")),
            (Some(vendor), None, _) => Some(vendor.clone()),
            (None, Some(device), _) => Some(device.clone()),
            (None, None, _) => None,
        }
    }
}

fn load_pci_ids() -> Option<PciIds> {
    const DATABASES: &[&str] = &[
        "/usr/share/hwdata/pci.ids",
        "/usr/share/misc/pci.ids",
        "/usr/share/pci.ids",
    ];

    DATABASES.iter().find_map(|path| {
        fs::read_to_string(path)
            .ok()
            .map(|contents| PciIds::parse(&contents))
    })
}

/// Resolve a device modalias against the local kernel module alias database.
/// This is read-only: `modprobe --resolve-alias` prints matching module names
/// without loading them or changing system state.
fn recommend_drivers(bound: Option<&str>, modalias: Option<&str>) -> (Vec<String>, Option<String>) {
    if let Some(bound) = bound {
        let active = bound
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !active.is_empty() {
            return (active, Some("currently_bound".to_owned()));
        }
    }

    let Some(alias) = modalias.filter(|value| !value.trim().is_empty()) else {
        return (Vec::new(), None);
    };

    let output = match Command::new("modprobe")
        .arg("--resolve-alias")
        .arg(alias)
        .output()
    {
        Ok(output) if output.status.success() => output,
        _ => return (Vec::new(), None),
    };

    let modules = parse_module_candidates(&output.stdout);
    let basis = (!modules.is_empty()).then(|| "modalias".to_owned());
    (modules, basis)
}

fn parse_module_candidates(output: &[u8]) -> Vec<String> {
    let mut modules = output
        .split(|byte| *byte == b'\n')
        .filter_map(|line| std::str::from_utf8(line).ok())
        .map(str::trim)
        .filter(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    modules.sort();
    modules.dedup();
    modules
}

fn is_hex_id(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn normalize_hex_id(value: &str) -> String {
    value.trim().trim_start_matches("0x").to_ascii_lowercase()
}

fn read_trimmed(path: PathBuf) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn bound_driver(device_path: &Path) -> Option<String> {
    let mut names = Vec::new();

    if let Some(name) = driver_link_name(&device_path.join("driver")) {
        names.push(name);
    }

    // USB functions may be bound at interface level.
    if let Ok(entries) = fs::read_dir(device_path) {
        for entry in entries.flatten() {
            if let Some(name) = driver_link_name(&entry.path().join("driver")) {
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
        assert_eq!(classify_pci(Some(0x030000)), HardwareKind::Graphics);
        assert_eq!(classify_pci(Some(0x020000)), HardwareKind::Network);
        assert_eq!(classify_pci(Some(0x040300)), HardwareKind::Audio);
        assert_eq!(classify_pci(Some(0x0d1100)), HardwareKind::Bluetooth);
        assert_eq!(classify_pci(Some(0x060000)), HardwareKind::Other);
    }

    #[test]
    fn handles_missing_class() {
        assert_eq!(classify_pci(None), HardwareKind::Other);
    }

    #[test]
    fn prefers_a_bound_driver_as_the_current_recommendation() {
        let (drivers, basis) = super::recommend_drivers(Some("iwlwifi"), Some("pci:v00008086"));
        assert_eq!(drivers, vec!["iwlwifi"]);
        assert_eq!(basis.as_deref(), Some("currently_bound"));
    }

    #[test]
    fn does_not_recommend_when_no_driver_or_modalias_is_available() {
        let (drivers, basis) = super::recommend_drivers(None, None);
        assert!(drivers.is_empty());
        assert_eq!(basis, None);
    }

    #[test]
    fn parses_and_deduplicates_module_candidates_safely() {
        let modules =
            super::parse_module_candidates(b"iwlwifi\nath9k\niwlwifi\ninvalid module\n../unsafe\n");
        assert_eq!(modules, vec!["ath9k", "iwlwifi"]);
    }

    #[test]
    fn resolves_pci_vendor_device_and_subsystem_names() {
        use super::PciIds;

        let database = "\
8086  Intel Corporation\n\
\t1234  Example Graphics Controller\n\
\t\t1028 0999  Dell OEM Graphics Controller\n";
        let ids = PciIds::parse(database);

        assert_eq!(
            ids.device_name("0x8086", "0x1234", Some("0x1028"), Some("0x0999")),
            Some(
                "Intel Corporation Example Graphics Controller (Dell OEM Graphics Controller)"
                    .to_owned()
            )
        );
        assert_eq!(
            ids.device_name("8086", "1234", None, None),
            Some("Intel Corporation Example Graphics Controller".to_owned())
        );
    }

    #[test]
    fn unknown_pci_ids_do_not_produce_a_fake_name() {
        use super::PciIds;
        let ids = PciIds::parse("8086  Intel Corporation\n");
        assert_eq!(ids.device_name("ffff", "eeee", None, None), None);
    }
}
