//! Temporal anti-aliasing and upscaling from the internal to the output resolution, and the
//! controller that moves the internal resolution to hold a frame rate.
//!
//! The camera renders a smaller, jittered picture (`MainPassResolutionOverride`, `TemporalJitter`).
//! After the transparent pass and the volumetrics, three compute passes build the output picture:
//!
//! 1. `prepare` (internal size): the way of every pixel back to last frame, whether the same thing was
//!    seen there, what the transparent pass added, thin features.
//! 2. `accumulate` (picture size): Lanczos upsampling of the jittered samples, reprojection of the
//!    history with a Catmull-Rom filter, clamping of the history to the neighbourhood in YCoCg,
//!    locks for thin features, blending. Pixels without a history get smoothed outlines instead.
//! 3. `sharpen` (screen size): contrast adaptive sharpening into the view target. If the player has set a
//!    lower resolution than the screen's, this is where the picture is stretched.
//!
//! At scale 1.0 this is a high quality TAA. See `docs/notes/rt-recon.md`.

mod controller;
pub mod jitter;
mod node;
mod pipelines;
mod prepare;
mod state;

pub use controller::{ScaleController, ScaleRange};
pub use state::{UpscaleHistory, UpscaleView, Upscaler};

use crate::camera::{GameCamera, LightingMode};
use crate::denoise::DenoiseSystems;
use crate::marks::MarkSystems;
use crate::settings::{RenderSettings, RtMode};
use crate::telemetry::RenderTelemetry;
use crate::volumetrics::AirSystems;
use bevy::asset::embedded_asset;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::sync_component::SyncComponentPlugin;
use bevy::render::view::prepare_view_targets;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::load_shader_library;
use bevy::window::{Monitor, OnMonitor, PrimaryWindow};

/// Where the upscaler sits in the frame: everything that draws at internal resolution runs
/// before it, everything at output resolution after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpscaleSystems;

/// The internal resolution scale the camera currently renders at.
#[derive(Resource, Debug)]
pub struct DynamicResolution {
    controller: ScaleController,
    /// Settings the controller was set up for, to notice changes.
    last: Option<(RtMode, f32, f32)>,
    /// Pictures per second the screen shows, if the window waits for it.
    shown_fps: Option<f32>,
}

impl Default for DynamicResolution {
    fn default() -> Self {
        Self {
            controller: ScaleController::new(1.0),
            last: None,
            shown_fps: None,
        }
    }
}

impl DynamicResolution {
    pub fn scale(&self) -> f32 {
        self.controller.scale()
    }
}

/// Notes how many pictures per second reach the eye, for [`drive_upscalers`]: with vsync, frames beyond
/// that are never drawn, and no resolution should be given away for them.
fn watch_screen(
    windows: Query<(&Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut dynamic: ResMut<DynamicResolution>,
) {
    let shown = windows.single().ok().and_then(|(window, on)| {
        // Not every desktop tells at once which of its screens a window is on.
        let monitor = on
            .and_then(|on| monitors.get(on.0).ok())
            .or_else(|| monitors.single().ok())?;
        controller::shown_fps(window.present_mode, monitor.refresh_rate_millihertz)
    });
    if dynamic.shown_fps != shown {
        dynamic.shown_fps = shown;
    }
}

/// Keeps one [`Upscaler`] on every game camera and sets its scale from the settings and, with
/// `dynamic_fps`, from the GPU time of the last frames.
fn drive_upscalers(
    mut commands: Commands,
    settings: Res<RenderSettings>,
    telemetry: Res<RenderTelemetry>,
    mut dynamic: ResMut<DynamicResolution>,
    mut cameras: Query<(Entity, &LightingMode, Option<&mut Upscaler>, &Camera), With<GameCamera>>,
) {
    let max = settings.render_scale.clamp(0.25, 1.0);
    let min = settings.min_render_scale.clamp(0.25, max);
    let key = (settings.rt, max, min);
    let mut reset = false;
    if dynamic.last != Some(key) {
        // A new mode or range: start from the best picture and let the controller find its way.
        reset = dynamic.last.is_some();
        dynamic.last = Some(key);
        dynamic.controller.reset(max);
    }
    // Ray tracing keeps more of the few pixels of a small window.
    let min = cameras
        .iter()
        .filter_map(|(_, mode, _, camera)| {
            let picture = settings.picture_size(camera.physical_viewport_size()?);
            Some(settings.least_scale(mode.0, picture.y))
        })
        .fold(min, f32::max)
        .min(max);
    let scale = match settings.dynamic_fps {
        // A card that cannot tell the time reports 0, and then the scale stays where it is. The time
        // from frame to frame is no stand-in: it also counts the waiting for a slow screen.
        Some(wanted) => {
            let fps = controller::worth_drawing(wanted, dynamic.shown_fps);
            dynamic
                .controller
                .update(telemetry.gpu_ms, ScaleRange { min, max, fps })
        }
        None => max,
    };
    for (entity, mode, upscaler, _) in &mut cameras {
        match upscaler {
            // The path tracer accumulates by itself, at full size.
            Some(_) if mode.0 == RtMode::Reference => {
                commands
                    .entity(entity)
                    .remove::<(Upscaler, TemporalJitter, MipBias)>();
            }
            None if mode.0 == RtMode::Reference => {}
            Some(mut upscaler) => {
                upscaler.lines = settings.resolution;
                upscaler.scale = scale;
                upscaler.max_scale = max;
                upscaler.reset |= reset;
            }
            None => {
                commands.entity(entity).insert(Upscaler {
                    lines: settings.resolution,
                    scale,
                    max_scale: max,
                    ..default()
                });
            }
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    load_shader_library!(app, "common.wesl");
    embedded_asset!(app, "prepare.wesl");
    embedded_asset!(app, "accumulate.wesl");
    embedded_asset!(app, "sharpen.wesl");

    app.register_type::<Upscaler>()
        .init_resource::<DynamicResolution>()
        .add_plugins(SyncComponentPlugin::<Upscaler>::default())
        .add_systems(Last, (watch_screen, drive_upscalers).chain());

    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, pipelines::init_pipelines)
        .add_systems(bevy::render::ExtractSchedule, prepare::extract_upscaler)
        .add_systems(
            Render,
            (
                prepare::prepare_views
                    .in_set(RenderSystems::PrepareViews)
                    .before(prepare_view_targets),
                prepare::prepare_textures.in_set(RenderSystems::PrepareResources),
            ),
        )
        .add_systems(
            Core3d,
            (
                node::copy_opaque
                    .after(main_opaque_pass_3d)
                    .after(DenoiseSystems)
                    .after(MarkSystems)
                    .after(AirSystems)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
                node::upscale
                    .in_set(UpscaleSystems)
                    .in_set(Core3dSystems::EarlyPostProcess),
            ),
        );
}
