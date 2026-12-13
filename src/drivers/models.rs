use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HardwareKind {
    Graphics,
    Network,
    Audio,
    Bluetooth,
    Usb,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HardwareDevice {
    pub bus: String,
    pub address: String,

    pub vendor_id: Option<String>,
    pub device_id: Option<String>,

    pub subsystem_vendor_id: Option<String>,
    pub subsystem_device_id: Option<String>,

    pub class_code: Option<String>,

    pub name: Option<String>,
    pub kind: HardwareKind,
    pub driver: Option<String>,
    pub modalias: Option<String>,

    /// Kernel modules compatible with this device, when resolvable locally.
    pub recommended_drivers: Vec<String>,
    /// `currently_bound` or `modalias`; absent when no recommendation is known.
    pub recommendation_basis: Option<String>,
}

impl HardwareDevice {
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            HardwareKind::Graphics => "Graphics",
            HardwareKind::Network => "Network",
            HardwareKind::Audio => "Audio",
            HardwareKind::Bluetooth => "Bluetooth",
            HardwareKind::Usb => "USB",
            HardwareKind::Other => "Other",
        }
    }
}
