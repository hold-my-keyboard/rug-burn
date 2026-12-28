//! Drives the lab without a window: frames of exactly 1/60 s, pictures, mode switches, timings.

use crate::Args;
use bevy::app::{AppExit, ScheduleRunnerPlugin};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::render_resource::{PollType, TextureFormat, WgpuFeatures};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::settings::RenderCreation;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use render_rt::prelude::*;
use render_rt::raster::bake::BakeState;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Frames before timings count: shaders, acceleration structures and histories have settled.
const WARMUP: u32 = 150;
/// Give up waiting for the light of the room after this many frames in all.
const LONGEST_WAIT: u32 = 20_000;

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Default)]
pub struct Progress {
    /// Counts only while the light of the room is there, if the mode needs it.
    pub frame: u32,
    waited: u32,
    pending: usize,
    last: Option<Instant>,
    frame_ms: Vec<f32>,
}

pub fn build(app: &mut App, args: &Args) {
    let mut render = render_plugin(args.gpu.clone(), true);
    if let (true, RenderCreation::Automatic(settings)) = (args.no_rays, &mut render.render_creation)
    {
        // On top of what is off on this system anyway.
        *settings.disabled_features.get_or_insert_default() |= WgpuFeatures::EXPERIMENTAL_RAY_QUERY;
    }
    if args.offscreen {
        app.add_plugins(
            DefaultPlugins
                .set(render)
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
        let image = Image::new_target_texture(
            args.size.x,
            args.size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.insert_resource(Target(handle))
            .add_systems(PostUpdate, aim);
        app.sub_app_mut(RenderApp)
            .add_systems(Render, one_frame_in_flight.in_set(RenderSystems::Cleanup));
    } else {
        app.add_plugins(DefaultPlugins.set(render).set(WindowPlugin {
            primary_window: Some(Window {
                title: "tiers lab".into(),
                resolution: WindowResolution::new(args.size.x, args.size.y),
                ..default()
            }),
            ..default()
        }));
    }
    app.add_plugins(RoomRenderPlugin);
    if args.live_shaders {
        shaders_from_disk(app);
    }
    if args.no_occlusion {
        app.add_systems(
            PostUpdate,
            |mut commands: Commands, cameras: Query<Entity, Added<OcclusionCulling>>| {
                for camera in &cameras {
                    commands.entity(camera).remove::<OcclusionCulling>();
                }
            },
        );
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .init_resource::<Progress>()
    .add_systems(First, switch_modes)
    .add_systems(Last, advance);
}

/// `--live-shaders`: takes the shaders of the raster and hybrid modes from the source folder, so a
/// change to a shader needs no build.
fn shaders_from_disk(app: &App) {
    let registry = app
        .world()
        .resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>();
    for folder in ["raster", "hybrid"] {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(folder);
        let Ok(files) = std::fs::read_dir(source) else {
            continue;
        };
        for file in files.flatten().map(|f| f.path()) {
            if file.extension().is_some_and(|e| e == "wesl")
                && let (Some(name), Ok(text)) = (file.file_name(), std::fs::read(&file))
            {
                let path = std::path::Path::new("render_rt").join(folder).join(name);
                registry.insert_asset(file.clone(), &path, text);
                // Some have been read already.
                app.world()
                    .resource::<AssetServer>()
                    .reload(format!("embedded://{}", path.display()));
            }
        }
    }
}

fn aim(mut commands: Commands, target: Res<Target>, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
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

/// `--switch "200:off,300:full"`: what the settings menu does, at an exact frame.
fn switch_modes(
    args: Res<Args>,
    progress: Res<Progress>,
    mut settings: ResMut<RenderSettings>,
    capabilities: Res<RenderCapabilities>,
) {
    for (frame, mode) in &args.switches {
        if *frame == progress.frame && settings.rt != *mode {
            settings.rt = *mode;
            info!(
                "frame {frame}: switching to {} (runs as {})",
                mode.label(),
                settings.effective_rt(&capabilities).label()
            );
        }
    }
}

fn advance(
    mut commands: Commands,
    args: Res<Args>,
    (bake, settings, card): (Res<BakeState>, Res<RenderSettings>, Res<RenderCapabilities>),
    telemetry: Res<RenderTelemetry>,
    lods: Res<LodStats>,
    (target, device): (Option<Res<Target>>, Res<RenderDevice>),
    mut progress: ResMut<Progress>,
    mut exit: MessageWriter<AppExit>,
) {
    // Full ray tracing needs no baked light, and none is made for it.
    let needed = settings.effective_rt(&card).uses_room_lighting();
    if needed && *bake != BakeState::Done && progress.waited < LONGEST_WAIT {
        progress.waited += 1;
        progress.last = None;
        return;
    }
    progress.frame += 1;
    let now = Instant::now();
    let took = progress.last.replace(now).map(|last| now - last);
    let frame = progress.frame;
    for (_, path) in args.shots.iter().filter(|(at, _)| *at == frame) {
        if let Some(folder) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let shot = match &target {
            Some(target) => Screenshot::image(target.0.clone()),
            None => Screenshot::primary_window(),
        };
        progress.pending += 1;
        commands
            .spawn(shot)
            .observe(save_to_disk(path.clone()))
            .observe(
                |_: On<ScreenshotCaptured>, mut progress: ResMut<Progress>| {
                    progress.pending -= 1;
                },
            );
    }
    if let (true, Some(took)) = (frame > WARMUP, took) {
        progress.frame_ms.push(took.as_secs_f32() * 1000.0);
    }
    let Some(frames) = args.frames else { return };
    if frame < frames || progress.pending > 0 {
        return;
    }
    let mut sorted = progress.frame_ms.clone();
    sorted.sort_by(f32::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    println!(
        "{} | {} | {}x{} from {}x{} | frame {median:.2} ms | gpu {:.2} ms | cpu {:.2} ms | {} draws, {} of {} instances, {} triangles | {:.0} MB {:?} | levels of detail {:?}",
        telemetry.adapter,
        telemetry.rt.label(),
        telemetry.output_resolution.x,
        telemetry.output_resolution.y,
        telemetry.internal_resolution.x,
        telemetry.internal_resolution.y,
        telemetry.gpu_ms,
        telemetry.cpu_ms,
        telemetry.draw_calls,
        telemetry.instances,
        telemetry.tested_instances,
        telemetry.triangles,
        telemetry.vram_mb,
        telemetry.memory,
        lods.per_level,
    );
    for (name, ms) in &telemetry.passes {
        println!("  {ms:6.3} ms  {name}");
    }
    if args.memory {
        list_memory(&device);
    }
    exit.write(AppExit::Success);
}

/// `--memory`: every allocation on the card, added up by name.
fn list_memory(device: &RenderDevice) {
    let Some(report) = device.wgpu_device().generate_allocator_report() else {
        return;
    };
    let mut names: HashMap<&str, (u32, u64)> = HashMap::new();
    for part in &report.allocations {
        let sum = names.entry(&part.name).or_default();
        sum.0 += 1;
        sum.1 += part.size;
    }
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
    for (name, (count, bytes)) in names.iter().take(60) {
        println!(
            "  {:8.2} MB  {count:5} x  {name}",
            *bytes as f64 / 1048576.0
        );
    }
}
