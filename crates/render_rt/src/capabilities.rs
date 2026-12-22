//! What the graphics card can do, found out once at start.

use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use room_solari::prelude::SolariPlugins;

/// The graphics card as the renderer sees it. Read it to decide what to offer; the renderer itself
/// already falls back to raster when [`ray_queries`](Self::ray_queries) is false.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RenderCapabilities {
    /// Name of the graphics card.
    pub adapter: String,
    /// Whether every feature Bevy Solari needs is there: hardware ray queries and bindless arrays.
    pub ray_queries: bool,
    /// Whether it is a part of the processor and no card of its own.
    pub integrated: bool,
    /// The graphics card features Solari needs that are missing, by name. Empty when all is well.
    pub missing: Vec<String>,
    /// Whether NVIDIA DLSS can take over. Always false until it is wired up, see `docs/RENDERING.md`.
    pub dlss: bool,
}

impl RenderCapabilities {
    /// Reads the card from the render world. Call once the renderer exists (`Plugin::finish`).
    pub(crate) fn probe(app: &App) -> Self {
        let Some(render_app) = app.get_sub_app(RenderApp) else {
            return Self::default();
        };
        let world = render_app.world();
        let info = world.get_resource::<RenderAdapterInfo>();
        let adapter = info.map(|info| info.name.clone()).unwrap_or_default();
        let integrated = info.is_some_and(|i| i.device_type == wgpu::DeviceType::IntegratedGpu);
        let Some(device) = world.get_resource::<RenderDevice>() else {
            return Self {
                adapter,
                integrated,
                ..default()
            };
        };
        let wanted = SolariPlugins::required_wgpu_features();
        let missing = wanted.difference(device.features());
        Self {
            adapter,
            ray_queries: missing.is_empty(),
            integrated,
            missing: missing
                .iter_names()
                .map(|(name, _)| name.to_owned())
                .collect(),
            dlss: false,
        }
    }

    /// One line for the log: what was found and what it means.
    pub fn summary(&self) -> String {
        if self.ray_queries {
            format!("{}: ray tracing is available", self.adapter)
        } else {
            format!(
                "{}: no ray tracing (missing {}), using the raster renderer",
                self.adapter,
                self.missing.join(", ")
            )
        }
    }
}
