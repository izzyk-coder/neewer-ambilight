//! Mode trait — one mode instance bound to one Light. Tick produces the
//! next desired color; the PanelRunner throttles + writes.
//!
//! Implementors:
//!   - [`mirror::MirrorMode`] — pulls from a Source
//!   - [`solid::SolidMode`]   — static color
//!   - [`scene::SceneMode`]   — vendor-native preset; emits None per tick (light handles it)
//!   - [`off::OffMode`]       — no-op

use async_trait::async_trait;

use crate::ipc::ColorRgb;

pub mod mirror;
pub mod off;
pub mod scene;
pub mod solid;

/// What a mode emits each tick.
#[derive(Debug, Clone)]
pub enum Emit {
    /// Drive the light to this color.
    Color(ColorRgb),
    /// Drive the light to a vendor-native preset (mode handles internal state).
    Scene(u8),
    /// No update this tick.
    None,
}

#[async_trait]
pub trait Mode: Send + Sync {
    /// Produce the next emit. Called by PanelRunner at ~30 Hz; throttling and
    /// delta filtering happen downstream.
    async fn tick(&mut self) -> anyhow::Result<Emit>;

    /// Stop and release any owned resources (e.g. video decoder, screen
    /// capturer).
    async fn close(&mut self) {}
}
