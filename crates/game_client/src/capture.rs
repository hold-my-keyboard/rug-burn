//! Rendering without a window, screenshots and benchmarks.
//!
//! Used by automated play tests. A normal game never adds this plugin.

use bevy::app::AppExit;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{PollType, TextureFormat, TextureUsages};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use client_base::cli::Args;
use client_base::state::AppState;
use render_rt::prelude::*;
use std::collections::BTreeMap;
use std::time::Duration;

/// Frames after the last one in which a picture may still arrive from the GPU. A window that nobody
/// can see never gives one, and a script must not wait for ever.
const LATEST: u32 = 900;

/// The image an offscreen game renders into.
#[derive(Resource, Clone)]
pub struct OffscreenTarget(pub Handle<Image>);

#[derive(Resource)]
struct Progress {
    frame: u32,
    shots: Vec<(u32, String)>,
    pending: usize,
    frame_ms: Vec<f32>,
    /// The frame in which the graphics card had the most to do, and what it did.
    hardest: (u32, RenderTelemetry),
    /// Milliseconds of the graphics card in all frames together, and of every pass.
    gpu_ms: f32,
    passes: BTreeMap<String, f32>,
}

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let args = app.world().resource::<Args>().clone();
        app.insert_resource(Progress {
            frame: 0,
            shots: args.shot_list(),
            pending: 0,
            frame_ms: Vec::new(),
            hardest: default(),
            gpu_ms: 0.0,
            passes: default(),
        })
        .add_systems(Last, advance);
        if args.fixed_step {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )));
        }
        if args.offscreen {
            let size = args.output_size();
            let mut target =
                Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
            // The film reads it back.
            target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            let handle = app.world_mut().resource_mut::<Assets<Image>>().add(target);
            app.insert_resource(OffscreenTarget(handle))
                .add_systems(PostUpdate, aim_at_target);
        }
    }

    fn finish(&self, app: &mut App) {
        let offscreen = app.world().resource::<Args>().offscreen;
        if let (true, Some(render_app)) = (offscreen, app.get_sub_app_mut(RenderApp)) {
            render_app.add_systems(Render, hold_back.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Points every camera that would draw to the window at the offscreen image.
fn aim_at_target(
    mut commands: Commands,
    target: Res<OffscreenTarget>,
    cameras: Query<Entity, Added<Camera>>,
) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
    }
}

/// Without a window nothing stops the CPU from queueing frames far ahead of the GPU, which would
/// make timings meaningless. Allow one frame in flight, like a window does.
fn hold_back(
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

/// Counts frames from the moment the game is loaded, so that a script means the same however long
/// loading took.
fn advance(
    mut commands: Commands,
    args: Res<Args>,
    state: Res<State<AppState>>,
    time: Res<Time<Real>>,
    telemetry: Res<RenderTelemetry>,
    target: Option<Res<OffscreenTarget>>,
    mut progress: ResMut<Progress>,
    mut exit: MessageWriter<AppExit>,
) {
    if *state.get() == AppState::Loading {
        return;
    }
    progress.frame += 1;
    let frame = progress.frame;
    let due: Vec<String> = progress
        .shots
        .iter()
        .filter(|(f, _)| *f == frame)
        .map(|(_, p)| p.clone())
        .collect();
    for path in due {
        if let Some(folder) = std::path::Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let shot = match &target {
            Some(target) => Screenshot::image(target.0.clone()),
            None => Screenshot::primary_window(),
        };
        progress.pending += 1;
        commands.spawn(shot).observe(save_to_disk(path)).observe(
            |_: On<ScreenshotCaptured>, mut progress: ResMut<Progress>| {
                progress.pending -= 1;
            },
        );
    }
    if frame > args.warmup {
        progress.frame_ms.push(time.delta_secs() * 1000.0);
        if args.bench.is_some() {
            progress.gpu_ms += telemetry.gpu_ms;
            for (name, ms) in &telemetry.passes {
                *progress.passes.entry(name.clone()).or_default() += ms;
            }
            if telemetry.gpu_ms > progress.hardest.1.gpu_ms {
                progress.hardest = (frame, telemetry.clone());
            }
        }
    }
    let Some(frames) = args.frames else { return };
    if progress.pending > 0 && frame >= frames.saturating_add(LATEST) {
        error!("{} pictures never arrived", progress.pending);
        exit.write(AppExit::error());
        return;
    }
    // Leave a few frames for the last screenshot to arrive from the GPU.
    if frame >= frames && progress.pending == 0 {
        if let Some(path) = &args.bench {
            write_report(path, &args, &progress, &telemetry);
        }
        exit.write(AppExit::Success);
    }
}

fn write_report(path: &str, args: &Args, progress: &Progress, telemetry: &RenderTelemetry) {
    let frame_ms = &progress.frame_ms;
    let (hardest, then) = &progress.hardest;
    let mut sorted = frame_ms.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |share: f32| {
        sorted.get(((sorted.len() as f32 * share) as usize).min(sorted.len().saturating_sub(1)))
    };
    let count = frame_ms.len().max(1) as f32;
    let mean = frame_ms.iter().sum::<f32>() / count;
    let mut passes: Vec<(&String, f32)> = progress
        .passes
        .iter()
        .map(|(name, ms)| (name, ms / count))
        .collect();
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let report = serde_json::json!({
        "gpu": telemetry.adapter,
        "output": args.output_size().to_array(),
        "internal": [telemetry.internal_resolution.x, telemetry.internal_resolution.y],
        "rt": telemetry.rt.label(),
        "frames": frame_ms.len(),
        "fps_mean": 1000.0 / mean.max(0.001),
        "fps_low": telemetry.low_fps,
        "frame_ms": {
            "mean": mean,
            "median": at(0.5),
            "p95": at(0.95),
            "p99": at(0.99),
            "max": at(1.0),
        },
        "cpu_ms": telemetry.cpu_ms,
        "gpu_ms": telemetry.gpu_ms,
        "passes": telemetry.passes,
        "whole_run": { "gpu_ms": progress.gpu_ms / count, "passes": passes },
        "hardest": { "frame": hardest, "gpu_ms": then.gpu_ms, "passes": then.passes },
        "draw_calls": telemetry.draw_calls,
        "instances": { "drawn": telemetry.instances, "tested": telemetry.tested_instances },
        "triangles": telemetry.triangles,
        "vram_mb": {
            "total": telemetry.vram_mb,
            "textures": telemetry.memory.textures,
            "buffers": telemetry.memory.buffers,
            "acceleration": telemetry.memory.acceleration,
            "spare": telemetry.memory.spare,
        },
    });
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    println!("{text}");
    if let Err(error) = std::fs::write(path, text) {
        error!("cannot write {path}: {error}");
    }
}
