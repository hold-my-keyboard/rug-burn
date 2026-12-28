//! Everything between a list of meshes and the picture on the screen.
//!
//! Built on Bevy 0.20 on Vulkan with Bevy Solari (vendored and extended in `vendor/room_solari`).
//! See `docs/RENDERING.md`.

pub mod camera;
pub mod capabilities;
pub mod cards;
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
    pub use crate::cards::GraphicsCards;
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
    pub use crate::{RoomRenderPlugin, render_plugin, use_shaders};
    pub use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d, SkyPortal};
}

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::settings::{
    Backends, PowerPreference, RenderCreation, WgpuFeatures, WgpuSettings,
};
use room_solari::pathtracer::PathtracingPlugin;
use room_solari::prelude::SolariPlugins;
use std::path::Path;

/// What the game talks to the graphics card through: Metal on a Mac, Vulkan everywhere else.
pub(crate) fn backends() -> Backends {
    if cfg!(target_os = "macos") {
        Backends::METAL
    } else {
        Backends::VULKAN
    }
}

/// Bevy's renderer, set up for [`backends`]. `gpu` is part of the name of the graphics card to use.
/// `wait_for_shaders` compiles shaders before they are needed instead of popping in later.
pub fn render_plugin(gpu: Option<String>, wait_for_shaders: bool) -> RenderPlugin {
    RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: Some(backends()),
            power_preference: PowerPreference::HighPerformance,
            adapter_name: gpu,
            // Metal allows 32 timer buffers at once. Bevy makes one per frame in flight, and one too many
            // ends the game as a lost device.
            disabled_features: cfg!(target_os = "macos").then_some(
                WgpuFeatures::TIMESTAMP_QUERY
                    | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS
                    | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES,
            ),
            ..default()
        })),
        synchronous_pipeline_compilation: wait_for_shaders,
        ..default()
    }
}

/// Puts the shader files in `root` in place of the ones that were compiled in, to try a change without
/// building anything. The folder looks like `crates/render_rt/src`; what is missing in it stays as it
/// is. Call it after adding [`RoomRenderPlugin`].
pub fn use_shaders(app: &App, root: &Path) {
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    let server = app.world().resource::<AssetServer>();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = file.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "wesl")
                && let Ok(text) = std::fs::read(&path)
                && let Ok(place) = path.strip_prefix(root)
            {
                let name = Path::new("render_rt").join(place);
                registry.insert_asset(path, &name, text);
                // The compiled-in version may be on its way already.
                server.reload(format!("embedded://{}", name.display()));
            }
        }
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
