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
//!   HSI:         78 86 04 H_lo H_hi S V CHK     (use this for Mirror mode)
//!   CCT:         78 87 02 BRI CCT CHK           (BRI 0..0x64, CCT 0x20..0x38)
//!   Scene:       78 88 ?? PRESET CHK            (preset 0x01..0x09)
//!
//!   Throttle:    min 67 ms between writes; force send every 200 ms heartbeat.
//!   Keepalive:   read RSSI every 15 s to dodge the half-dead-link bug.

use async_trait::async_trait;

use crate::ipc::{ColorHsi, ColorRgb};
use crate::lights::Light;

pub struct NeewerLight {
    address: String,
    // TODO(team-a): hold a btleplug Peripheral + the discovered write Characteristic
}

impl NeewerLight {
    pub fn new(address: impl Into<String>) -> Self {
        Self { address: address.into() }
    }

    pub const SERVICE_UUID: &'static str = "69400001-b5a3-f393-e0a9-e50e24dcca99";
    pub const WRITE_CHAR_UUID: &'static str = "69400002-b5a3-f393-e0a9-e50e24dcca99";
    pub const NOTIFY_CHAR_UUID: &'static str = "69400003-b5a3-f393-e0a9-e50e24dcca99";

    /// Frame header common to every command: `[0x78, tag, len, payload..., checksum]`.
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
}

#[async_trait]
impl Light for NeewerLight {
    fn address(&self) -> &str {
        &self.address
    }

    async fn connect(&mut self) -> anyhow::Result<()> {
        anyhow::bail!("TODO(team-a): NeewerLight::connect")
    }

    async fn disconnect(&mut self) -> anyhow::Result<()> {
        Ok(())
    }

    async fn set_hsi(&mut self, _hsi: ColorHsi) -> anyhow::Result<()> {
        anyhow::bail!("TODO(team-a): NeewerLight::set_hsi")
    }

    async fn set_rgb(&mut self, _rgb: ColorRgb) -> anyhow::Result<()> {
        anyhow::bail!("TODO(team-a): NeewerLight::set_rgb")
    }

    async fn set_power(&mut self, _on: bool) -> anyhow::Result<()> {
        anyhow::bail!("TODO(team-a): NeewerLight::set_power")
    }
}
