//! Drives the lab without a window: frames of exactly 1/60 s, pictures at given frames, timings.

use crate::Args;
use bevy::app::{AppExit, ScheduleRunnerPlugin};
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{PollType, TextureFormat};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use render_rt::prelude::*;
use std::time::Duration;

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Default)]
struct Progress {
    frame: u32,
    pending: usize,
}

pub fn build(app: &mut App, args: &Args) {
    app.add_plugins(
        DefaultPlugins
            .set(render_plugin(args.gpu.clone(), true))
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .add_plugins((
        ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        RoomRenderPlugin,
    ));
    let image = Image::new_target_texture(
        args.size.x,
        args.size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let frame_time = Duration::from_secs_f64(1.0 / 60.0);
    app.insert_resource(Target(target))
        .insert_resource(TimeUpdateStrategy::ManualDuration(frame_time))
        .init_resource::<Progress>()
        .add_systems(
            Startup,
            use_shaders_from_disk.run_if(|args: Res<Args>| args.live),
        )
        .add_systems(PostUpdate, aim)
        .add_systems(Last, advance);
    app.sub_app_mut(RenderApp)
        .add_systems(Render, one_frame_in_flight.in_set(RenderSystems::Cleanup));
}

fn aim(mut commands: Commands, target: Res<Target>, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
    }
}

/// `--live`: takes the shaders of the lens and of the light in the air from the source folder as
/// they are now, instead of those that were compiled in. Saves a build for every small change.
fn use_shaders_from_disk(registry: Res<EmbeddedAssetRegistry>, assets: Res<AssetServer>) {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for module in ["lens", "volumetrics"] {
        let folder = source.join(module).join("shaders");
        let Ok(files) = std::fs::read_dir(&folder) else {
            continue;
        };
        for file in files.flatten() {
            let Ok(text) = std::fs::read(file.path()) else {
                continue;
            };
            let name = file.file_name();
            let path = std::path::Path::new("render_rt")
                .join(module)
                .join("shaders")
                .join(&name);
            registry.insert_asset(file.path(), &path, text);
            assets.reload(format!("embedded://{}", path.display()));
        }
    }
}

/// Without a window nothing stops the CPU from running ahead of the graphics card.
fn one_frame_in_flight(
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut last: Local<Option<wgpu::SubmissionIndex>>,
) {
    if let Some(previous) = last.replace(queue.submit([])) {
        let _ = device.poll(PollType::Wait {
            submission_index: Some(previous),
            timeout: None,
        });
    }
}

fn advance(
    mut commands: Commands,
    args: Res<Args>,
    telemetry: Res<RenderTelemetry>,
    target: Res<Target>,
    mut progress: ResMut<Progress>,
    mut exit: MessageWriter<AppExit>,
) {
    progress.frame += 1;
    let frame = progress.frame;
    for (_, path) in args.shots.iter().filter(|(at, _)| *at == frame) {
        if let Some(folder) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        progress.pending += 1;
        commands
            .spawn(Screenshot::image(target.0.clone()))
            .observe(save_to_disk(path.clone()))
            .observe(
                |_: On<ScreenshotCaptured>, mut progress: ResMut<Progress>| progress.pending -= 1,
            );
    }
    if frame < args.frames || progress.pending > 0 {
        return;
    }
    println!(
        "{} | {}x{} | gpu {:.2} ms",
        telemetry.adapter, args.size.x, args.size.y, telemetry.gpu_ms
    );
    for (name, ms) in &telemetry.passes {
        println!("  {ms:6.3} ms  {name}");
    }
    exit.write(AppExit::Success);
}
