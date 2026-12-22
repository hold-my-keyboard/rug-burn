//! Rendering without a window, and the pictures at the end.
//!
//! The camera draws linear light into a float texture. Frames are read back, averaged and handed to
//! [`crate::measure`], which writes the files and compares them with a reference.

use super::{Args, measure};
use bevy::app::{AppExit, ScheduleRunnerPlugin};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use std::time::Duration;

/// Bytes per pixel of the target, four half floats.
const PIXEL_BYTES: usize = 8;

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Default)]
struct Progress {
    frame: u32,
    asked: bool,
    done: bool,
}

pub fn add_plugins(app: &mut App, args: &Args) {
    app.add_plugins(
        DefaultPlugins
            .set(render_rt::render_plugin(args.gpu.clone(), true))
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .init_resource::<Progress>();
    let size = args.size();
    let mut target = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba16Float, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    app.insert_resource(Target(handle))
        .insert_resource(measure::Frames::new(size))
        .add_systems(PostUpdate, aim_cameras)
        .add_systems(Last, advance);
}

fn aim_cameras(mut commands: Commands, target: Res<Target>, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
    }
}

fn advance(
    mut commands: Commands,
    args: Res<Args>,
    target: Res<Target>,
    mut progress: ResMut<Progress>,
    mut exit: MessageWriter<AppExit>,
) {
    progress.frame += 1;
    if progress.frame >= args.frames && !progress.asked {
        progress.asked = true;
        commands
            .spawn(Readback::texture(target.0.clone()))
            .observe(collect);
    }
    if progress.done {
        exit.write(AppExit::Success);
    }
}

fn collect(
    event: On<ReadbackComplete>,
    mut commands: Commands,
    args: Res<Args>,
    mut frames: ResMut<measure::Frames>,
    mut progress: ResMut<Progress>,
) {
    if progress.done {
        return;
    }
    // Rows are padded to 256 bytes.
    let row = (frames.size.x as usize * PIXEL_BYTES).next_multiple_of(256);
    if event.len() < row * frames.size.y as usize {
        return;
    }
    frames.add(&event, row);
    if frames.count >= args.average.max(1) {
        progress.done = true;
        commands.entity(event.entity).despawn();
        frames.finish(&args);
    }
}
