//! Light trait — abstraction over a controllable RGB light.
//!
//! v1 implementor: [`neewer::NeewerLight`] (BLE)
//! v1.5 planned: `wled::WledLight` (Art-Net/DDP over UDP)
//!
//! Owned/driven by `runtime::PanelRunner`.

use async_trait::async_trait;

use crate::ipc::{ColorHsi, ColorRgb};

pub mod neewer;

#[async_trait]
pub trait Light: Send + Sync {
    fn address(&self) -> &str;

    async fn connect(&mut self) -> anyhow::Result<()>;

    async fn disconnect(&mut self) -> anyhow::Result<()>;

    async fn set_hsi(&mut self, hsi: ColorHsi) -> anyhow::Result<()>;

    async fn set_rgb(&mut self, rgb: ColorRgb) -> anyhow::Result<()> {
        let hsi = crate::processing::color::srgb_to_hsi(rgb);
        self.set_hsi(hsi).await
    }

    async fn set_scene(&mut self, _preset: u8) -> anyhow::Result<()> {
        anyhow::bail!("scene mode not supported by this light")
    }

    async fn set_power(&mut self, on: bool) -> anyhow::Result<()>;

    async fn ping(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
}
