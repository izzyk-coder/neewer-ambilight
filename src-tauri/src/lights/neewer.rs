//! NEEWER BLE light. Implemented by Team A.
//!
//! Protocol summary (verified against keefo/NeewerLite + taburineagle/NeewerLite-Python):
//!
//!   Service:  69400001-B5A3-F393-E0A9-E50E24DCCA99
//!   Write:    69400002-B5A3-F393-E0A9-E50E24DCCA99  (write-without-response)
//!   Notify:   69400003-B5A3-F393-E0A9-E50E24DCCA99
//!
//!   Packet:   [0x78] [TAG] [LEN] [payload..] [CHK]   CHK = sum(prev_bytes) & 0xFF
//!
//!   Power on:    78 81 01 01 FB
//!   Power off:   78 81 01 02 FC
//!   HSI:         78 86 04 H_lo H_hi S V CHK     (16-bit LE hue; S/V in 0..=100)
//!   CCT:         78 87 02 BRI CCT CHK           (BRI 0..=100, CCT 0x20..=0x38)
//!   Scene:       78 88 02 BRI PRESET CHK        (preset 0x01..=0x09)
//!
//!   Throttle:    min 67 ms between writes; force send every 200 ms heartbeat.
//!   Keepalive:   probe RSSI/properties every 15 s to dodge the half-dead-link bug.
//!
//! Protocol values are derived from the MIT-licensed reverse engineering in
//! `taburineagle/NeewerLite-Python` and `keefo/NeewerLite`; see NOTICE.md.

use std::time::Duration;

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use btleplug::api::{
    Central, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::ipc::ColorHsi;
use crate::lights::Light;

/// NEEWER BLE light backend. One instance per paired panel.
pub struct NeewerLight {
    address: String,
    peripheral: Option<Peripheral>,
    write_char: Option<btleplug::api::Characteristic>,
}

impl NeewerLight {
    /// Construct an unconnected light. `address` is the platform-specific
    /// BLE peripheral identifier string (matches `Peripheral::id().to_string()`).
    pub fn new(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            peripheral: None,
            write_char: None,
        }
    }

    pub const SERVICE_UUID: &'static str = "69400001-b5a3-f393-e0a9-e50e24dcca99";
    pub const WRITE_CHAR_UUID: &'static str = "69400002-b5a3-f393-e0a9-e50e24dcca99";
    pub const NOTIFY_CHAR_UUID: &'static str = "69400003-b5a3-f393-e0a9-e50e24dcca99";

    /// Parsed write-characteristic UUID. Panics only at startup if the const above
    /// becomes malformed (compile-time-ish invariant).
    fn write_char_uuid() -> Uuid {
        Uuid::parse_str(Self::WRITE_CHAR_UUID).expect("static write char UUID is valid")
    }

    /// Frame header common to every command: `[0x78, tag, len, payload..., checksum]`.
    /// Checksum is `sum(prev_bytes) & 0xFF` (wrapping add).
    pub fn frame(tag: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(3 + payload.len() + 1);
        bytes.push(0x78);
        bytes.push(tag);
        bytes.push(payload.len() as u8);
        bytes.extend_from_slice(payload);
        let checksum: u8 = bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b));
        bytes.push(checksum);
        bytes
    }

    /// Build a power on/off frame.
    pub fn power_frame(on: bool) -> Vec<u8> {
        Self::frame(0x81, &[if on { 0x01 } else { 0x02 }])
    }

    /// Build an HSI frame. Hue is little-endian u16 clamped to 0..=360,
    /// saturation/intensity clamped to 0..=100.
    pub fn hsi_frame(hsi: ColorHsi) -> Vec<u8> {
        let hue = hsi.h.min(360);
        let s = hsi.s.min(100);
        let v = hsi.v.min(100);
        let hue_lo = (hue & 0x00FF) as u8;
        let hue_hi = ((hue >> 8) & 0x00FF) as u8;
        Self::frame(0x86, &[hue_lo, hue_hi, s, v])
    }

    /// Build a CCT frame (white-light mode). `bri` 0..=100, `cct` is the
    /// kelvin-decade code 0x20..=0x38 (32..=56) i.e. 3200K..=5600K.
    pub fn cct_frame(bri: u8, cct: u8) -> Vec<u8> {
        let bri = bri.min(100);
        let cct = cct.clamp(0x20, 0x38);
        Self::frame(0x87, &[bri, cct])
    }

    /// Build a scene-preset frame. Preset 1..=9; brightness 0..=100.
    pub fn scene_frame(preset: u8, bri: u8) -> Vec<u8> {
        let preset = preset.clamp(1, 9);
        let bri = bri.min(100);
        Self::frame(0x88, &[bri, preset])
    }

    /// Best-effort discovery: scan all adapters and return the first peripheral
    /// whose `id().to_string()` matches `address`.
    async fn find_peripheral(address: &str) -> anyhow::Result<(Adapter, Peripheral)> {
        let manager = Manager::new()
            .await
            .context("creating BLE manager")?;
        let adapters = manager
            .adapters()
            .await
            .context("listing BLE adapters")?;
        let adapter = adapters
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("no BLE adapters available"))?;

        // Kick off a scan; we'll cancel after we find what we want.
        adapter
            .start_scan(ScanFilter::default())
            .await
            .context("starting BLE scan")?;

        // First, see if we already know about this peripheral (previously paired in OS).
        if let Ok(known) = adapter.peripherals().await {
            for p in known {
                if p.id().to_string() == address {
                    let _ = adapter.stop_scan().await;
                    return Ok((adapter, p));
                }
            }
        }

        // Otherwise watch the event stream for ~10 s.
        let mut events = adapter
            .events()
            .await
            .context("opening BLE event stream")?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);

        while let Some(ev) = tokio::time::timeout_at(deadline, events.next())
            .await
            .ok()
            .flatten()
        {
            // Only the discovered/updated events carry a peripheral id.
            let id = match ev {
                btleplug::api::CentralEvent::DeviceDiscovered(id) => id,
                btleplug::api::CentralEvent::DeviceUpdated(id) => id,
                _ => continue,
            };
            if id.to_string() == address {
                let p = adapter
                    .peripheral(&id)
                    .await
                    .context("resolving discovered peripheral")?;
                let _ = adapter.stop_scan().await;
                return Ok((adapter, p));
            }
        }

        let _ = adapter.stop_scan().await;
        Err(anyhow!("NEEWER peripheral {address} not found in scan window"))
    }

    /// Send a raw frame to the cached write characteristic.
    async fn write_frame(&self, frame: &[u8]) -> anyhow::Result<()> {
        let peripheral = self
            .peripheral
            .as_ref()
            .ok_or_else(|| anyhow!("NeewerLight not connected"))?;
        let ch = self
            .write_char
            .as_ref()
            .ok_or_else(|| anyhow!("NeewerLight write characteristic not discovered"))?;
        debug!(addr = %self.address, bytes = ?frame, "neewer write");
        peripheral
            .write(ch, frame, WriteType::WithoutResponse)
            .await
            .context("BLE write_without_response")?;
        Ok(())
    }
}

#[async_trait]
impl Light for NeewerLight {
    fn address(&self) -> &str {
        &self.address
    }

    async fn connect(&mut self) -> anyhow::Result<()> {
        info!(addr = %self.address, "connecting to NEEWER");
        let (_adapter, peripheral) = Self::find_peripheral(&self.address).await?;

        if !peripheral.is_connected().await.unwrap_or(false) {
            peripheral
                .connect()
                .await
                .context("BLE connect")?;
        }

        peripheral
            .discover_services()
            .await
            .context("BLE service discovery")?;

        let want = Self::write_char_uuid();
        let write_char = peripheral
            .characteristics()
            .into_iter()
            .find(|c| c.uuid == want)
            .ok_or_else(|| anyhow!("NEEWER write characteristic {want} not found"))?;

        info!(addr = %self.address, "NEEWER connected");
        self.peripheral = Some(peripheral);
        self.write_char = Some(write_char);
        Ok(())
    }

    async fn disconnect(&mut self) -> anyhow::Result<()> {
        if let Some(p) = self.peripheral.take() {
            // Best-effort: ignore errors on teardown.
            if let Err(err) = p.disconnect().await {
                warn!(addr = %self.address, ?err, "NEEWER disconnect failed");
            }
        }
        self.write_char = None;
        Ok(())
    }

    async fn set_hsi(&mut self, hsi: ColorHsi) -> anyhow::Result<()> {
        let frame = Self::hsi_frame(hsi);
        self.write_frame(&frame).await
    }

    async fn set_scene(&mut self, preset: u8) -> anyhow::Result<()> {
        // Default brightness 100; the runner can later expose this if needed.
        let frame = Self::scene_frame(preset, 100);
        self.write_frame(&frame).await
    }

    async fn set_power(&mut self, on: bool) -> anyhow::Result<()> {
        let frame = Self::power_frame(on);
        self.write_frame(&frame).await
    }

    async fn ping(&mut self) -> anyhow::Result<()> {
        // btleplug 0.11 doesn't expose read_rssi() directly, but fetching
        // properties round-trips through the platform stack and yields the
        // same half-dead-link mitigation effect.
        if let Some(p) = self.peripheral.as_ref() {
            let _ = p.properties().await.context("BLE properties probe")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_on_frame_matches_canonical() {
        assert_eq!(NeewerLight::power_frame(true), vec![0x78, 0x81, 0x01, 0x01, 0xFB]);
    }

    #[test]
    fn power_off_frame_matches_canonical() {
        assert_eq!(NeewerLight::power_frame(false), vec![0x78, 0x81, 0x01, 0x02, 0xFC]);
    }

    #[test]
    fn hsi_frame_is_8_bytes() {
        let f = NeewerLight::hsi_frame(ColorHsi { h: 0, s: 100, v: 100 });
        assert_eq!(f.len(), 8);
        assert_eq!(f[0], 0x78);
        assert_eq!(f[1], 0x86);
        assert_eq!(f[2], 0x04);
    }

    #[test]
    fn hsi_frame_hue_is_little_endian() {
        // 360 -> 0x0168 -> [0x68, 0x01]
        let f = NeewerLight::hsi_frame(ColorHsi { h: 360, s: 0, v: 0 });
        assert_eq!(f[3], 0x68);
        assert_eq!(f[4], 0x01);
    }

    #[test]
    fn hsi_frame_checksum_correct() {
        // hue=0 sat=100 val=100  => payload [0x00,0x00,0x64,0x64]
        // sum prev = 0x78 + 0x86 + 0x04 + 0x00 + 0x00 + 0x64 + 0x64 = 458 (0x1CA)
        // & 0xFF = 0xCA
        let f = NeewerLight::hsi_frame(ColorHsi { h: 0, s: 100, v: 100 });
        assert_eq!(*f.last().unwrap(), 0xCA);
    }

    #[test]
    fn scene_frame_clamps_preset() {
        let f = NeewerLight::scene_frame(99, 50);
        // preset clamped to 9
        assert_eq!(f[4], 0x09);
        // bri 50
        assert_eq!(f[3], 50);
    }
}
