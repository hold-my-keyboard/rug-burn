//! The macro lens: everything between the finished 3D picture and the screen.
//!
//! Runs after the upscaler, at output resolution, as a chain of compute passes ([`node`]):
//! a half resolution copy with the blur radius of every pixel, automatic exposure for the whole
//! picture and for its bright areas, tilt-shift depth of field, glow around bright things, and one
//! last pass that puts them together, applies the tone curve and the colours of a photograph, and
//! draws the [`ScreenFx`] of the game.
//!
//! The lens replaces Bevy's bloom and tone mapping on every [`GameCamera`].

mod focus;
mod fx;
pub(crate) mod kernel;
pub(crate) mod node;
mod studio;
pub(crate) mod uniform;
pub(crate) mod view;

pub use focus::KeepSharp;
pub use fx::ScreenFx;
pub use studio::Studio;

use crate::camera::GameCamera;
use bevy::asset::embedded_asset;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping, tonemapping};
use bevy::prelude::*;
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::load_shader_library;

/// The lens has its own tone curve and dithering; Bevy's would be applied on top.
fn take_over_tone_mapping(mut commands: Commands, cameras: Query<Entity, Added<GameCamera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert((Tonemapping::None, DebandDither::Disabled));
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<ScreenFx>()
        .register_type::<KeepSharp>()
        .register_type::<Studio>()
        .register_required_components::<GameCamera, ScreenFx>()
        .add_systems(PostUpdate, take_over_tone_mapping);

    load_shader_library!(app, "shaders/base.wesl");
    load_shader_library!(app, "shaders/bindings.wesl");
    load_shader_library!(app, "shaders/focus.wesl");
    load_shader_library!(app, "shaders/grade.wesl");
    load_shader_library!(app, "shaders/local_light.wesl");
    load_shader_library!(app, "shaders/screen_fx.wesl");
    embedded_asset!(app, "shaders/motion.wesl");
    embedded_asset!(app, "shaders/prefilter.wesl");
    embedded_asset!(app, "shaders/mips.wesl");
    embedded_asset!(app, "shaders/tiles.wesl");
    embedded_asset!(app, "shaders/gather.wesl");
    embedded_asset!(app, "shaders/exposure.wesl");
    embedded_asset!(app, "shaders/areas.wesl");
    embedded_asset!(app, "shaders/bloom_first.wesl");
    embedded_asset!(app, "shaders/bloom_down.wesl");
    embedded_asset!(app, "shaders/bloom_up.wesl");
    embedded_asset!(app, "shaders/composite.wesl");

    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, node::init_kernels)
        .add_systems(ExtractSchedule, uniform::extract_lens)
        .add_systems(
            Render,
            view::prepare_lens.in_set(RenderSystems::PrepareResources),
        )
        .add_systems(
            Core3d,
            node::lens
                .before(tonemapping)
                .in_set(Core3dSystems::PostProcess),
        );
}
