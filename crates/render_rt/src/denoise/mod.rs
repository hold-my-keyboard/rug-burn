//! Turns a few noisy rays per pixel into a clean picture.
//!
//! Input are the two light textures of `room_solari::realtime::SolariOutputs`: diffuse and specular light
//! without the surface colour, one or a few rays per pixel, with the distance the rays travelled
//! (below zero: no ray for this pixel this frame, zero: distance unknown). The passes, all at
//! internal resolution:
//!
//! 1. `guides`: normal, roughness, depth and own movement of every pixel in 8 bytes, slope of the depth.
//! 2. `temporal`: finds the pixel in last frame's picture and averages the new rays in. Light sticks to
//!    the surface, or moves with the car that casts it, or, in mirrors, with the virtual image.
//! 3. `tiles`, `change`: compare the rays of whole tiles with the history to notice that the light has
//!    changed: muzzle flashes, moving headlights, a lamp going out.
//! 4. `repair`: shifts the history there, and lets pixels that know little ask their neighbours.
//! 5. `atrous`, four rounds: a blur that stops at edges and at everything that has converged.
//! 6. `composite`: light times surface colour plus emission, into the view target. The player's own car
//!    ([`KeepReadable`]) gets a little light of its own where there is none.
//!
//! See `docs/notes/rt-recon.md`.

mod movers;
mod node;
mod pipelines;
mod prepare;
mod readable;
mod state;

pub use readable::KeepReadable;
pub use state::{DenoiseFrame, DenoiseHistory, DenoiseView, Denoiser};

use crate::camera::{GameCamera, LightingMode};
use crate::settings::{RenderSettings, RtMode};
use bevy::asset::embedded_asset;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponentPlugin;
use bevy::render::extract_resource::ExtractResourcePlugin;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::load_shader_library;
use room_solari::prelude::SolariLighting;

/// The denoiser and the composite that follows it run in this set, in the main pass between the
/// opaque and the transparent drawing.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DenoiseSystems;

/// Puts a [`Denoiser`] on every fully ray traced game camera and has the lighting pass hand its light over
/// instead of compositing it.
fn drive_denoisers(
    mut commands: Commands,
    settings: Res<RenderSettings>,
    mut cameras: Query<
        (
            Entity,
            &LightingMode,
            Option<&mut SolariLighting>,
            Has<Denoiser>,
        ),
        With<GameCamera>,
    >,
) {
    for (entity, mode, lighting, has) in &mut cameras {
        // The hybrid mode filters its few rays at half resolution, in `raster::half`.
        let wanted = settings.denoise && mode.0 == RtMode::Full;
        if wanted && !has {
            commands.entity(entity).insert(Denoiser);
        } else if !wanted && has {
            commands.entity(entity).remove::<Denoiser>();
        }
        if let Some(mut lighting) = lighting
            && lighting.split_output != wanted
        {
            lighting.split_output = wanted;
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    load_shader_library!(app, "common.wesl");
    load_shader_library!(app, "average.wesl");
    embedded_asset!(app, "guides.wesl");
    embedded_asset!(app, "temporal.wesl");
    embedded_asset!(app, "tiles.wesl");
    embedded_asset!(app, "change.wesl");
    embedded_asset!(app, "repair.wesl");
    embedded_asset!(app, "atrous.wesl");
    embedded_asset!(app, "composite.wesl");

    app.register_type::<Denoiser>()
        .register_type::<KeepReadable>()
        .init_resource::<movers::Movers>()
        .init_resource::<readable::ReadableBox>()
        .add_plugins((
            ExtractComponentPlugin::<Denoiser>::default(),
            ExtractResourcePlugin::<movers::Movers>::default(),
            ExtractResourcePlugin::<readable::ReadableBox>::default(),
        ))
        .add_systems(
            PostUpdate,
            (movers::track_movers, readable::track_readable).after(TransformSystems::Propagate),
        )
        .add_systems(Last, drive_denoisers);

    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, pipelines::init_pipelines)
        .add_systems(
            Render,
            prepare::prepare_textures.in_set(RenderSystems::PrepareResources),
        )
        .add_systems(
            Core3d,
            node::denoise
                .in_set(DenoiseSystems)
                .in_set(Core3dSystems::MainPass)
                .after(main_opaque_pass_3d)
                .before(main_transparent_pass_3d),
        );
}
