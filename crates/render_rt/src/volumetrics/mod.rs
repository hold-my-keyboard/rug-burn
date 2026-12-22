//! Light in the air: sunbeams between the blind slats, lamp cones in dusty corners.
//!
//! There is no fog in general, only dust that light makes visible:
//!
//! 1. `sun`: one depth map of the window (`SkyPortal`) as the sun sees it, ray traced against Solari's scene or
//!    taken from the shadow maps, so blinds, furniture and cars cut into the beams.
//! 2. `march`: per pixel of a small picture, a walk along the view ray through the part of the
//!    room behind the window, and a few looks at the lamps, dealt out by how much light they add.
//! 3. `filter`: temporal and spatial smoothing.
//! 4. `add`: the light goes onto the opaque picture before smoke and other transparent things are
//!    drawn; afterwards, what they covered of the light in front of them comes back.
//! 5. `motes`: dust motes that flash in the beams, for the lens to add at the very end.

mod motes;
mod node;
mod scene;
mod view;

pub use scene::{DustVolume, HazeFrom, HazeShare};

use crate::denoise::DenoiseSystems;
use crate::lens;
use crate::marks::MarkSystems;
use crate::particles::ParticleSystems;
use bevy::asset::embedded_asset;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::{
    ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems, init_gpu_resource,
};
use bevy::shader::load_shader_library;
use room_solari::scene::RaytracingSceneBindings;

/// Draws the light in the air onto the opaque picture. What compares pictures before and after the
/// transparent pass has to look after this.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AirSystems;

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<DustVolume>()
        .register_type::<HazeFrom>()
        .register_type::<HazeShare>();
    load_shader_library!(app, "shaders/air.wesl");
    load_shader_library!(app, "shaders/bindings.wesl");
    embedded_asset!(app, "shaders/noise.wesl");
    embedded_asset!(app, "shaders/sun_rays.wesl");
    embedded_asset!(app, "shaders/sun_shadow_maps.wesl");
    embedded_asset!(app, "shaders/march.wesl");
    embedded_asset!(app, "shaders/filter.wesl");
    embedded_asset!(app, "shaders/add.wesl");
    embedded_asset!(app, "shaders/motes.wesl");

    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .init_resource::<scene::ExtractedAir>()
        .add_systems(
            RenderStartup,
            (
                node::init_kernels.after(init_gpu_resource::<RaytracingSceneBindings>),
                motes::init_motes,
            ),
        )
        .add_systems(ExtractSchedule, scene::extract_air)
        .add_systems(
            Render,
            view::prepare_air.in_set(RenderSystems::PrepareResources),
        )
        .add_systems(
            Core3d,
            (
                node::scatter
                    .in_set(AirSystems)
                    .after(main_opaque_pass_3d)
                    .after(DenoiseSystems)
                    .after(MarkSystems)
                    .before(main_transparent_pass_3d),
                node::add_over_smoke
                    .after(main_transparent_pass_3d)
                    .after(ParticleSystems::Soft),
            )
                .in_set(Core3dSystems::MainPass),
        )
        .add_systems(
            Core3d,
            motes::motes
                .before(lens::node::lens)
                .in_set(Core3dSystems::PostProcess),
        );
}
