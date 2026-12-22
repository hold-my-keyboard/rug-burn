//! Everything between a list of meshes and the picture on the screen.
//!
//! Built on Bevy 0.20 on Vulkan with Bevy Solari (vendored and extended in `vendor/room_solari`).
//! See `docs/RENDERING.md`.

pub mod camera;
pub mod capabilities;
mod culling;
pub mod denoise;
pub mod hybrid;
pub mod lens;
pub mod lod;
pub mod marks;
pub mod materials;
pub mod particles;
pub mod raster;
pub mod settings;
pub mod surfaces;
pub mod telemetry;
pub mod upscale;
pub mod volumetrics;

// Bevy's half of DLSS alone would stop the game at its start.
#[cfg(feature = "dlss")]
compile_error!("DLSS is not wired up yet, see its section in docs/RENDERING.md");

pub mod prelude {
    pub use crate::camera::{GameCamera, LensFocus, LightingMode};
    pub use crate::capabilities::RenderCapabilities;
    pub use crate::denoise::KeepReadable;
    pub use crate::lens::{KeepSharp, ScreenFx};
    pub use crate::lod::{LodLevel, LodStats, lod_meshes};
    pub use crate::marks::{Mark, MarkId, MarkKind, Marks};
    pub use crate::materials::state::{Glow, PaintDamage};
    pub use crate::materials::toy::ToyMaterial;
    pub use crate::particles::{
        ParticleSystems, Particles, Puff, PuffLook, Spark, SparkShape, glow,
    };
    pub use crate::raster::bake::{FixedRoom, KeepQuiet, RoomUnfinished};
    pub use crate::settings::{QualityTier, RenderSettings, RtMode};
    pub use crate::surfaces::{
        Lods, SurfaceHandle, SurfaceLibrary, SurfaceOf, Surfaces, coat, set_shown, visual,
        visual_lods,
    };
    pub use crate::telemetry::RenderTelemetry;
    pub use crate::volumetrics::DustVolume;
    pub use crate::{RoomRenderPlugin, render_plugin};
    pub use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d, SkyPortal};
}

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::settings::{Backends, PowerPreference, RenderCreation, WgpuSettings};
use room_solari::pathtracer::PathtracingPlugin;
use room_solari::prelude::SolariPlugins;

/// Bevy's renderer, set up for Vulkan. `gpu` is part of the name of the graphics card to use.
/// `wait_for_shaders` compiles shaders before they are needed instead of popping in later.
pub fn render_plugin(gpu: Option<String>, wait_for_shaders: bool) -> RenderPlugin {
    RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: Some(Backends::VULKAN),
            power_preference: PowerPreference::HighPerformance,
            adapter_name: gpu,
            ..default()
        })),
        synchronous_pipeline_compilation: wait_for_shaders,
        ..default()
    }
}

/// Add after `DefaultPlugins` (with [`render_plugin`] set).
pub struct RoomRenderPlugin;

impl Plugin for RoomRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            SolariPlugins,
            PathtracingPlugin,
            RenderDiagnosticsPlugin,
            camera::plugin,
            culling::plugin,
            surfaces::plugin,
            telemetry::plugin,
        ));
        app.add_plugins((
            denoise::plugin,
            upscale::plugin,
            hybrid::plugin,
            raster::plugin,
            lens::plugin,
            volumetrics::plugin,
            materials::plugin,
            lod::plugin,
            particles::plugin,
            marks::plugin,
        ));
    }

    fn finish(&self, app: &mut App) {
        let capabilities = capabilities::RenderCapabilities::probe(app);
        if capabilities.ray_queries {
            info!("{}", capabilities.summary());
        } else {
            // A release logs only warnings, and this one explains why the picture looks simpler.
            warn!("{}", capabilities.summary());
        }
        app.insert_resource(capabilities);
    }
}
