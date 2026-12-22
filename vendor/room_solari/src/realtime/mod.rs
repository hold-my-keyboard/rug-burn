mod extract;
mod node;
mod outputs;
mod prepare;
mod preview;

pub use outputs::{SOLARI_OUTPUT_FORMAT, SolariOutputs};
pub use preview::SplitPreviewMode;

use crate::{SolariPlugins, scene::RaytracingSceneBindings};
use bevy_app::{App, Plugin};
use bevy_asset::embedded_asset;
use bevy_camera::Hdr;
use bevy_core_pipeline::{
    core_3d::main_opaque_pass_3d,
    prepass::{DeferredPrepass, DepthPrepass, MotionVectorPrepass},
    schedule::{Core3d, Core3dSystems},
};
use bevy_ecs::{component::Component, reflect::ReflectComponent, schedule::IntoScheduleConfigs};
use bevy_pbr::DefaultOpaqueRendererMethod;
use bevy_reflect::{Reflect, std_traits::ReflectDefault};
use bevy_render::{
    ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems, init_gpu_resource,
    renderer::RenderDevice,
};
use bevy_shader::load_shader_library;
use extract::extract_solari_lighting;
use node::{init_solari_lighting_pipelines, solari_lighting};
use outputs::prepare_solari_outputs;
use prepare::prepare_solari_lighting_resources;
use preview::{init_split_preview_pipeline, split_preview};
use tracing::debug;

/// Raytraced direct and indirect lighting.
///
/// When using this plugin, it's highly recommended to set `shadow_maps_enabled: false` on all lights, as Solari replaces
/// traditional shadow mapping.
pub struct SolariLightingPlugin;

impl Plugin for SolariLightingPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "surface.wesl");
        load_shader_library!(app, "bindings.wesl");
        load_shader_library!(app, "random.wesl");
        load_shader_library!(app, "outputs.wesl");
        load_shader_library!(app, "light_grid.wesl");
        load_shader_library!(app, "bounce.wesl");
        load_shader_library!(app, "world_cache_query.wesl");
        embedded_asset!(app, "world_cache_compact.wesl");
        embedded_asset!(app, "world_cache_update.wesl");
        embedded_asset!(app, "lighting.wesl");
        embedded_asset!(app, "preview.wesl");

        app.insert_resource(DefaultOpaqueRendererMethod::deferred());
    }

    fn finish(&self, app: &mut App) {
        let features = app
            .sub_app(RenderApp)
            .world()
            .resource::<RenderDevice>()
            .features();
        if !features.contains(SolariPlugins::required_wgpu_features()) {
            debug!(
                "SolariLightingPlugin not loaded. GPU lacks support for required features: {:?}.",
                SolariPlugins::required_wgpu_features().difference(features)
            );
            return;
        }

        app.sub_app_mut(RenderApp)
            .add_systems(
                RenderStartup,
                (
                    init_solari_lighting_pipelines,
                    init_split_preview_pipeline.after(init_solari_lighting_pipelines),
                )
                    .after(init_gpu_resource::<RaytracingSceneBindings>),
            )
            .add_systems(ExtractSchedule, extract_solari_lighting)
            .add_systems(
                Render,
                (prepare_solari_lighting_resources, prepare_solari_outputs)
                    .in_set(RenderSystems::PrepareResources),
            )
            .add_systems(
                Core3d,
                (
                    solari_lighting.before(main_opaque_pass_3d),
                    split_preview
                        .after(solari_lighting)
                        .before(main_opaque_pass_3d),
                )
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

/// A component for a 3d camera entity to enable the Solari raytraced lighting system.
///
/// Must be used with `CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING)`, and
/// `Msaa::Off`.
#[derive(Component, Reflect, Clone)]
#[reflect(Component, Default, Clone)]
#[require(Hdr, DeferredPrepass, DepthPrepass, MotionVectorPrepass)]
pub struct SolariLighting {
    /// Shadow rays per pixel towards lamps, windows and glowing things. The sun has one of its own
    /// on top, but only where it can shine.
    ///
    /// Each ray picks one light, in proportion to how much it matters for the pixel. More rays help
    /// where several lights of similar strength overlap. Pictures of up to about one million pixels
    /// take two at least.
    pub light_samples: u32,

    /// Longest chain of rays: 1 is a single bounce, 2 shows chrome reflected in chrome, and so on.
    /// Light that bounces between ordinary surfaces does not depend on it, that comes from the
    /// world cache.
    pub max_bounces: u32,

    /// How responsive the world cache is to changes in lighting.
    ///
    /// Higher values accumulate more temporal history, giving more stable but
    /// less responsive (slower to update) lighting. Lower values react faster
    /// but are noisier and less stable.
    pub world_cache_max_temporal_samples: f32,

    /// How many shadow rays towards lights each world cache cell takes when it is updated.
    pub world_cache_light_samples: u32,

    /// Maximum distance to trace GI rays between two world cache cells. Should reach across the
    /// room: whatever is further away counts as open sky.
    pub world_cache_max_gi_ray_distance: f32,

    /// Soft upper limit on the number of world cache cells to update each frame.
    ///
    /// Only takes effect when more cells than this are in use: each is then updated with
    /// probability `target / active_cells`. New cells are always updated.
    pub world_cache_cell_updates_soft_target: u32,

    /// Size of a world cache cell right at the camera, in world units.
    ///
    /// Smaller values give finer indirect light at the cost of more cells to fill and update.
    /// Larger values are cheaper but coarser, which can cause light leaking.
    pub world_cache_position_base_cell_size: f32,

    /// Distance to the camera, in world units, over which cells double in size for the first time.
    pub world_cache_position_lod_scale: f32,

    /// Write the light into the textures of [`SolariOutputs`] instead of the view target, for a
    /// denoiser: diffuse and specular light separately, without the surface colour, with the
    /// distance the rays travelled. Everything else about the view target stays as it was.
    ///
    /// With `false` the pass composites the picture itself, without denoising.
    pub split_output: bool,

    /// With `split_output`: draw the two textures into the view target without denoising, to look
    /// at them. A debugging aid; leave it `Off` when a denoiser composites.
    pub split_preview: SplitPreviewMode,

    /// Set to true to delete the saved temporal history (past frames).
    ///
    /// Useful for preventing ghosting when the history is no longer
    /// representative of the current frame, such as in sudden camera cuts.
    ///
    /// After setting this to true, it will automatically be toggled
    /// back to false at the end of the frame.
    pub reset: bool,
}

impl Default for SolariLighting {
    fn default() -> Self {
        Self {
            light_samples: 1,
            max_bounces: 2,
            world_cache_max_temporal_samples: 32.0,
            world_cache_light_samples: 2,
            world_cache_max_gi_ray_distance: 600.0,
            world_cache_cell_updates_soft_target: 40_000,
            world_cache_position_base_cell_size: 1.2,
            world_cache_position_lod_scale: 15.0,
            split_output: false,
            split_preview: SplitPreviewMode::Off,
            reset: true, // No temporal history on the first frame
        }
    }
}
