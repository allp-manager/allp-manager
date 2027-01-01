//! Read-only previews and explicit selections from the native hardware report.
use super::{unique_packages, validate_driver_name, DriverDevice, DriverReport};
use crate::{
    cli::{
        picker::{self, Browse},
        Renderer,
    },
    domain::AllpResult,
};
use serde_json::{json, Value};

fn device_name(device: &DriverDevice) -> &str {
    device
        .model
        .as_deref()
        .or(device.vendor.as_deref())
        .unwrap_or(&device.path)
}

pub(super) fn devices(renderer: &Renderer, report: &DriverReport) -> AllpResult<()> {
    let selection = renderer.browse("Hardware devices", || {
        let devices = report.devices.iter().map(|d| {
            let packages = d
                .recommendations
                .iter()
                .map(|r| r.package.as_str())
                .collect::<Vec<_>>();
            json!({"name":device_name(d), "tag":"ubuntu-drivers", "meta":d.path,
                "detail":packages.join(" · ")})
        });
        let audit = report.hardware.iter().map(|d| {
            json!({"name":d.name, "tag":d.status.replace('_', " "), "meta":d.path,
                "detail":format!("{} · driver {} · modules {}", d.source,
                    d.driver.as_deref().unwrap_or("none"), d.modules.join(", "))})
        });
        devices.chain(audit).collect()
    })?;
    match selection {
        Browse::Classic => {
            renderer.driver_report("drivers devices", report);
            return Ok(());
        }
        Browse::Chosen(i) if i < report.devices.len() => {
            let d = &report.devices[i];
            renderer.info_message(&format!("{} · {}", device_name(d), d.path));
            for r in &d.recommendations {
                println!(
                    "  {}  {}",
                    r.package,
                    r.description.as_deref().unwrap_or_default()
                );
            }
        }
        Browse::Chosen(i) => {
            let d = &report.hardware[i - report.devices.len()];
            renderer.info_message(&format!("{} · {} · {}", d.source, d.path, d.name));
            println!(
                "  {} · driver {} · modules {}",
                d.status.replace('_', " "),
                d.driver.as_deref().unwrap_or("none"),
                d.modules.join(", ")
            );
        }
        Browse::Closed => {}
    }
    renderer.driver_summary(report);
    Ok(())
}

// Suggestions from the kernel log are never install candidates.
fn candidates(report: &DriverReport) -> Vec<String> {
    unique_packages(report.recommended.iter().chain(&report.available).cloned())
}

fn package_items(report: &DriverReport, packages: &[String]) -> Vec<Value> {
    packages
        .iter()
        .map(|name| {
            let mut models = Vec::new();
            let mut recommended = false;
            let mut descriptions = Vec::new();
            for d in &report.devices {
                for r in d.recommendations.iter().filter(|r| r.package == *name) {
                    recommended |= r.recommended;
                    models.push(device_name(d));
                    if let Some(description) = &r.description {
                        descriptions.push(description.as_str());
                    }
                }
            }
            json!({"name":name, "tag":if recommended {"recommended"} else {"applicable"},
            "meta":models.join(" · "), "detail":descriptions.join(" · "),
            "checked":recommended || packages.len() == 1})
        })
        .collect()
}

pub(super) fn drivers(renderer: &Renderer, report: &DriverReport) -> AllpResult<()> {
    let packages = candidates(report);
    match renderer.browse("Available drivers", || package_items(report, &packages))? {
        Browse::Classic => {
            renderer.driver_report("drivers list", report);
            return Ok(());
        }
        Browse::Chosen(i) => {
            renderer.info_message(&packages[i]);
            for device in &report.devices {
                for r in device
                    .recommendations
                    .iter()
                    .filter(|r| r.package == packages[i])
                {
                    println!(
                        "  {} · {}",
                        device_name(device),
                        r.description.as_deref().unwrap_or(&device.path)
                    );
                }
            }
        }
        Browse::Closed => {}
    }
    renderer.driver_summary(report);
    Ok(())
}

pub(super) fn install(
    renderer: &Renderer,
    report: &DriverReport,
) -> AllpResult<Option<Vec<String>>> {
    let Some(color) = renderer.menu_color() else {
        return Ok(None);
    };
    let mut packages = candidates(report);
    packages.retain(|name| validate_driver_name(name).is_ok());
    if packages.is_empty() {
        return Ok(None);
    }
    let items = package_items(report, &packages);
    Ok(
        picker::select_packages("Install hardware drivers", items, color)?
            .map(|indices| indices.into_iter().map(|i| packages[i].clone()).collect()),
    )
}
