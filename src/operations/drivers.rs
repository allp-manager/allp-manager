use crate::{cli::Renderer, domain::AllpResult, drivers::detector::detect_hardware};

pub fn detect(renderer: &Renderer) -> AllpResult<()> {
    let devices = detect_hardware()?;
    if renderer.json() {
        println!(
            "{}",
            serde_json::to_string_pretty(&devices).unwrap_or_else(|_| "[]".to_owned())
        );
        return Ok(());
    }

    renderer.info_message(&format!("Detected {} hardware device(s).", devices.len()));
    println!(
        "{:<8} {:<22} {:<12} {:<12} {:<24} NAME",
        "TYPE", "ADDRESS", "VENDOR:DEVICE", "DRIVER", "RECOMMENDED"
    );
    for device in devices {
        let identity = match (&device.vendor_id, &device.device_id) {
            (Some(vendor), Some(product)) => format!("{vendor}:{product}"),
            _ => "unknown-id".to_owned(),
        };
        println!(
            "{:<8} {:<22} {:<12} {:<12} {:<24} {}",
            device.kind_label(),
            device.address,
            identity,
            device.driver.as_deref().unwrap_or("no driver"),
            if device.recommended_drivers.is_empty() {
                "not found".to_owned()
            } else {
                device.recommended_drivers.join(",")
            },
            device.name.as_deref().unwrap_or("")
        );
        if renderer.verbose() {
            if let Some(basis) = device.recommendation_basis.as_deref() {
                println!("         recommendation basis: {basis}");
            }
        }
        if let Some(modalias) = device.modalias {
            if renderer.verbose() {
                println!("         modalias: {modalias}");
            }
        }
    }
    Ok(())
}
