//! BLE smoke test. Run with: `cargo run --bin smoke`
//!
//! Scans for NEEWER devices, connects to the first one found, cycles through
//! red / green / blue / white / off to verify the protocol port + the
//! throttle + the disconnect path all work on real hardware.

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::Manager;
use tokio::time::sleep;
use tracing::info;

use neewer_ambilight_lib::ipc::ColorRgb;
use neewer_ambilight_lib::lights::neewer::NeewerLight;
use neewer_ambilight_lib::lights::Light;

const SCAN_SECONDS: u64 = 5;

fn looks_like_neewer(name: &str) -> bool {
    let up = name.to_uppercase();
    up.starts_with("NEEWER") || up.starts_with("NW-")
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,btleplug=warn")),
        )
        .init();

    println!("== NEEWER BLE smoke test ==");
    println!("scanning for {SCAN_SECONDS} seconds...");

    let manager = Manager::new().await.context("BLE manager init")?;
    let adapters = manager.adapters().await.context("listing BLE adapters")?;
    let adapter = adapters
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("no BLE adapters available"))?;
    info!("adapter: {}", adapter.adapter_info().await.unwrap_or_default());

    adapter
        .start_scan(ScanFilter::default())
        .await
        .context("starting BLE scan")?;
    sleep(Duration::from_secs(SCAN_SECONDS)).await;
    let peripherals = adapter.peripherals().await.context("listing peripherals")?;
    let _ = adapter.stop_scan().await;

    let mut found = Vec::new();
    for p in peripherals {
        let props = match p.properties().await {
            Ok(Some(props)) => props,
            _ => continue,
        };
        let name = props.local_name.clone().unwrap_or_default();
        if looks_like_neewer(&name) {
            found.push((p, name, props.rssi));
        }
    }

    if found.is_empty() {
        println!("no NEEWER-looking devices found.");
        return Ok(());
    }

    println!("found {} NEEWER device(s):", found.len());
    for (p, name, rssi) in &found {
        println!("  - {}  ({})  rssi={:?}", p.id(), name, rssi);
    }

    let (peripheral, name, _) = found.into_iter().next().unwrap();
    let address = peripheral.id().to_string();
    println!("\nconnecting to first device: {name} ({address})");

    let mut light = NeewerLight::new(address);
    light.connect().await.context("NeewerLight::connect")?;
    println!("connected.");

    println!("powering on");
    light.set_power(true).await.context("set_power(true)")?;
    sleep(Duration::from_millis(500)).await;

    let cycle: &[(&str, ColorRgb)] = &[
        ("red", ColorRgb { r: 255, g: 0, b: 0 }),
        ("green", ColorRgb { r: 0, g: 255, b: 0 }),
        ("blue", ColorRgb { r: 0, g: 0, b: 255 }),
        ("white", ColorRgb { r: 255, g: 255, b: 255 }),
    ];
    for (name, color) in cycle {
        println!("→ {name}  ({}, {}, {})", color.r, color.g, color.b);
        light.set_rgb(*color).await.context("set_rgb")?;
        sleep(Duration::from_secs(1)).await;
    }

    println!("powering off");
    light.set_power(false).await.context("set_power(false)")?;
    sleep(Duration::from_millis(200)).await;

    println!("disconnecting");
    light.disconnect().await.context("disconnect")?;

    println!("done.");
    Ok(())
}
