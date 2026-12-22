//! Numbers for the performance overlay, the benchmark and the dynamic resolution.
//!
//! * Frame rates come from the clock of the computer, not from the game's time, which a scripted
//!   run fakes.
//! * [`gpu`] asks the graphics card when it began and finished a frame, and reads back the draw
//!   commands that were left after culling.
//! * [`memory`] adds up what the renderer holds on the card.

mod gpu;
mod memory;

pub use memory::MemoryUse;

use crate::camera::LightingMode;
use crate::settings::RtMode;
use crate::upscale::Upscaler;
use bevy::app::MainScheduleOrder;
use bevy::diagnostic::{Diagnostic, DiagnosticsStore};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// Frames the averages look back.
const FRAMES: usize = 240;
/// Passes are averaged over this many frames. One that did not run in them costs nothing, whatever it
/// took when it last ran: acceleration structures are only built when new meshes arrive.
const PASS_FRAMES: usize = 24;

/// Live renderer statistics, refreshed every frame.
#[derive(Resource, Clone, Debug, Default)]
pub struct RenderTelemetry {
    pub adapter: String,
    /// The mode that is really running, after any fallback.
    pub rt: RtMode,
    /// Average over the last few seconds, like the next three.
    pub fps: f32,
    pub frame_ms: f32,
    /// 99th percentile of the frame times.
    pub worst_ms: f32,
    /// Frames per second of the slowest hundredth of the frames, the "1 % low".
    pub low_fps: f32,
    /// Work of the busier of the two CPU threads, game or renderer, on a frame. Waiting for the
    /// display or for a frame limit does not count.
    pub cpu_ms: f32,
    /// From the first to the last command of a frame on the graphics card, without gaps.
    pub gpu_ms: f32,
    /// GPU time per pass, slowest first. A pass inside another one is part of the outer one.
    pub passes: Vec<(String, f32)>,
    /// Draw commands the graphics card carried out for meshes, in all views of a frame.
    pub draw_calls: u32,
    /// Meshes drawn in all views, after culling.
    pub instances: u32,
    /// Meshes handed to the graphics card, which then left out what is hidden.
    pub tested_instances: u32,
    pub triangles: u64,
    pub internal_resolution: UVec2,
    pub output_resolution: UVec2,
    /// Graphics memory of this program: what the renderer has reserved for textures, buffers,
    /// acceleration structures and render targets. See `memory` for the parts and
    /// `docs/RENDERING.md` for the error against the driver's own count.
    pub vram_mb: f32,
    pub memory: MemoryUse,
}

/// What the render world measured, which may run on its own thread.
#[derive(Resource, Clone, Default)]
struct FromRenderer(Arc<Mutex<Numbers>>);

#[derive(Clone, Copy, Debug, Default)]
struct Numbers {
    cpu_ms: f32,
    gpu_ms: f32,
    draws: gpu::Draws,
}

impl FromRenderer {
    fn change(&self, change: impl FnOnce(&mut Numbers)) {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
    }

    fn read(&self) -> Numbers {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Runs when the game has done its work for a frame, before anything that waits.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct WorkDone;

/// Stopwatch of the game thread.
#[derive(Resource, Default)]
struct GameThread {
    begin: Option<Instant>,
    work_ms: f32,
}

/// Moves an average a little towards a new value.
fn blend(average: &mut f32, value: f32) {
    const WEIGHT: f32 = 0.2;
    *average = if *average == 0.0 {
        value
    } else {
        *average + (value - *average) * WEIGHT
    };
}

/// The times of the last frames.
#[derive(Default)]
struct FrameTimes(VecDeque<f32>);

impl FrameTimes {
    fn push(&mut self, ms: f32) {
        self.0.push_back(ms);
        if self.0.len() > FRAMES {
            self.0.pop_front();
        }
    }

    fn mean(&self) -> f32 {
        self.0.iter().sum::<f32>() / self.0.len().max(1) as f32
    }

    /// The 99th percentile, and the average of everything slower.
    fn slowest(&self) -> (f32, f32) {
        let mut sorted: Vec<f32> = self.0.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let at = (sorted.len() * 99 / 100).min(sorted.len().saturating_sub(1));
        let tail = &sorted[at..];
        let mean = tail.iter().sum::<f32>() / tail.len().max(1) as f32;
        (tail.first().copied().unwrap_or(0.0), mean)
    }
}

/// Keeps the outermost passes: whatever runs inside another pass is counted there.
fn outermost(mut passes: Vec<(String, f32)>) -> Vec<(String, f32)> {
    let names: Vec<String> = passes.iter().map(|(name, _)| name.clone()).collect();
    passes.retain(|(name, _)| {
        !names.iter().any(|other| {
            name.strip_prefix(other.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        })
    });
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    passes
}

/// Milliseconds per frame of every GPU pass, whether it runs always, now and then, or several times
/// in a frame. Spans are named `render/<pass>/elapsed_gpu`.
fn gpu_passes(diagnostics: &DiagnosticsStore) -> Vec<(String, f32)> {
    let spans: Vec<(&str, &Diagnostic)> = diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let path = diagnostic.path().as_str();
            let name = path.strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?;
            Some((name, diagnostic))
        })
        .collect();
    // All spans of a frame arrive with the same time stamp.
    let mut frames: Vec<Instant> = spans
        .iter()
        .flat_map(|(_, span)| {
            let old = span.history_len().saturating_sub(PASS_FRAMES);
            span.measurements().skip(old).map(|m| m.time)
        })
        .collect();
    frames.sort_unstable();
    frames.dedup();
    let frames = &frames[frames.len().saturating_sub(PASS_FRAMES)..];
    let Some(start) = frames.first() else {
        return Vec::new();
    };
    let passes = spans
        .into_iter()
        .filter_map(|(name, span)| {
            let recent = span.measurements().filter(|m| m.time >= *start);
            let sum = recent.map(|m| m.value).sum::<f64>();
            (sum > 0.0).then(|| (name.to_owned(), (sum / frames.len() as f64) as f32))
        })
        .collect();
    outermost(passes)
}

fn measure(
    mut last: Local<Option<Instant>>,
    mut times: Local<FrameTimes>,
    game: Res<GameThread>,
    renderer: Res<FromRenderer>,
    diagnostics: Res<DiagnosticsStore>,
    adapter: Option<Res<RenderAdapterInfo>>,
    cameras: Query<(&Camera, Option<&Upscaler>, &LightingMode)>,
    mut telemetry: ResMut<RenderTelemetry>,
) {
    let now = Instant::now();
    if let Some(before) = last.replace(now) {
        times.push((now - before).as_secs_f32() * 1000.0);
    }
    let fps = |ms: f32| if ms > 0.0 { 1000.0 / ms } else { 0.0 };
    let (worst, slowest) = times.slowest();
    telemetry.frame_ms = times.mean();
    telemetry.fps = fps(telemetry.frame_ms);
    telemetry.worst_ms = worst;
    telemetry.low_fps = fps(slowest);
    if let Some(adapter) = adapter {
        telemetry.adapter.clone_from(&adapter.name);
    }
    if let Some((size, upscaler, mode)) = cameras.iter().find_map(|(camera, upscaler, mode)| {
        Some((camera.physical_viewport_size()?, upscaler, mode))
    }) {
        telemetry.rt = mode.0;
        telemetry.output_resolution = size;
        telemetry.internal_resolution = upscaler.map_or(size, |u| u.internal_size(size));
    }

    telemetry.passes = gpu_passes(&diagnostics);
    let numbers = renderer.read();
    telemetry.cpu_ms = game.work_ms.max(numbers.cpu_ms);
    telemetry.gpu_ms = if numbers.gpu_ms > 0.0 {
        numbers.gpu_ms
    } else {
        telemetry.passes.iter().map(|(_, ms)| ms).sum()
    };
    telemetry.draw_calls = numbers.draws.commands;
    telemetry.instances = numbers.draws.instances;
    telemetry.tested_instances = numbers.draws.tested;
    telemetry.triangles = numbers.draws.triangles;
}

pub(crate) fn plugin(app: &mut App) {
    let renderer = FromRenderer::default();
    app.init_resource::<RenderTelemetry>()
        .init_resource::<GameThread>()
        .insert_resource(renderer.clone())
        .init_schedule(WorkDone)
        .add_systems(First, |mut game: ResMut<GameThread>| {
            game.begin = Some(Instant::now());
        })
        .add_systems(WorkDone, |mut game: ResMut<GameThread>| {
            if let Some(begin) = game.begin.take() {
                blend(&mut game.work_ms, begin.elapsed().as_secs_f32() * 1000.0);
            }
        })
        .add_systems(Last, measure);
    if let Some(mut order) = app.world_mut().get_resource_mut::<MainScheduleOrder>() {
        order.insert_after(PostUpdate, WorkDone);
    }
    memory::plugin(app);
    gpu::plugin(app, renderer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::{DiagnosticMeasurement, DiagnosticPath};
    use std::time::Duration;

    #[test]
    fn passes_inside_passes_are_not_counted_twice() {
        let passes = [
            ("lighting", 3.0),
            ("lighting/shadows", 1.0),
            ("lighting_blur", 0.5),
            ("upscale", 4.0),
        ];
        let passes = outermost(passes.map(|(n, ms)| (n.to_owned(), ms)).to_vec());
        let names: Vec<&str> = passes.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["upscale", "lighting", "lighting_blur"]);
    }

    #[test]
    fn a_pass_costs_what_it_takes_per_frame() {
        let mut store = DiagnosticsStore::default();
        let start = Instant::now();
        let mut measured = |pass: &str, frame: u64, value: f64| {
            let path = DiagnosticPath::new(format!("render/{pass}/elapsed_gpu"));
            if store.get(&path).is_none() {
                store.add(Diagnostic::new(path.clone()));
            }
            let time = start + Duration::from_millis(frame * 16);
            let diagnostic = store.get_mut(&path).unwrap();
            diagnostic.add_measurement(DiagnosticMeasurement { time, value });
        };
        for frame in 0..200 {
            measured("always", frame, 2.0);
            measured("twice", frame, 1.5);
            measured("twice", frame, 0.5);
            if frame % 4 == 0 {
                measured("sometimes", frame, 4.0);
            }
            if frame == 30 {
                measured("once", frame, 50.0);
            }
        }
        let passes: std::collections::HashMap<_, _> = gpu_passes(&store).into_iter().collect();
        assert_eq!(passes["always"], 2.0);
        assert_eq!(passes["twice"], 2.0);
        assert_eq!(passes["sometimes"], 1.0);
        assert!(!passes.contains_key("once"), "{passes:?}");
        assert!(gpu_passes(&DiagnosticsStore::default()).is_empty());
    }

    #[test]
    fn one_hitch_in_a_hundred_frames_sets_the_low_but_not_the_average() {
        let mut times = FrameTimes::default();
        for _ in 0..99 {
            times.push(10.0);
        }
        times.push(50.0);
        assert!((times.mean() - 10.4).abs() < 1e-3);
        assert_eq!(times.slowest(), (50.0, 50.0));
        for _ in 0..FRAMES {
            times.push(8.0);
        }
        assert_eq!(times.mean(), 8.0, "old frames are forgotten");
    }

    #[test]
    fn there_are_numbers_before_the_first_frame() {
        assert_eq!(FrameTimes::default().slowest(), (0.0, 0.0));
        assert_eq!(FrameTimes::default().mean(), 0.0);
    }
}
