//! Dynamic resolution: moves the internal resolution between `min_render_scale` and
//! `render_scale` to hold `dynamic_fps`, measured from the GPU time of the frames before.
//!
//! The controller is quick to give resolution away and slow to take it back, and does nothing
//! while the frame time sits inside a dead band, so the picture never breathes.

use bevy::window::PresentMode;

/// Frames to ignore after a start or a reset: shaders compile, caches fill.
const WARM_UP_FRAMES: u32 = 90;
/// Frames between two looks at the numbers.
const LOOK_INTERVAL: u32 = 6;
/// Frames to wait after a change before the numbers mean anything again. The GPU timings reach us
/// a few frames late and are smoothed.
const SETTLE_FRAMES: u32 = 24;
/// Weight of the newest frame in the smoothed GPU time.
const SMOOTHING: f32 = 0.12;
/// A single frame counts at most this many times the smoothed time, so a hitch (a shader compile,
/// a window being dragged) does not look like a load that needs a lower resolution.
const SPIKE_LIMIT: f32 = 1.5;
/// Share of the frame budget aimed at, so spikes do not break the frame rate.
const BUDGET_SHARE: f32 = 0.92;
/// Over budget by more than this ratio: give resolution away.
const OVER_BUDGET: f32 = 1.0;
/// Under budget by more than this ratio for a while: take resolution back.
const UNDER_BUDGET: f32 = 0.84;
/// Frames the GPU time has to stay low before resolution is taken back.
const CALM_FRAMES: u32 = 90;
/// Largest step down and up per look, as a share of the scale.
const MAX_STEP_DOWN: f32 = 0.08;
const MAX_STEP_UP: f32 = 0.03;
/// Scale is a multiple of this, so tiny changes do not resize every buffer.
const SCALE_STEP: f32 = 1.0 / 64.0;
/// Share of the GPU time that does not shrink with the resolution (geometry, ray tracing set-up,
/// lens effects at output size). Used to predict the effect of a change.
const FIXED_SHARE: f32 = 0.3;
/// No screen is slower than this, in thousandths of a picture per second. Drivers that do not know the
/// rate report 0 or nonsense.
const SLOWEST_SCREEN: u32 = 20_000;

/// Pictures per second the screen shows while the window waits for it, `None` if it does not wait or
/// the rate is unknown. `millihertz` is what the monitor says.
pub(super) fn shown_fps(present: PresentMode, millihertz: Option<u32>) -> Option<f32> {
    let waits = matches!(
        present,
        PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed
    );
    millihertz
        .filter(|rate| waits && *rate >= SLOWEST_SCREEN)
        .map(|rate| rate as f32 / 1000.0)
}

/// Frames per second worth spending resolution on: what the player wants, but no more than the screen
/// shows.
pub(super) fn worth_drawing(wanted: f32, shown: Option<f32>) -> f32 {
    shown.map_or(wanted, |shown| wanted.min(shown))
}

/// What the controller was asked to hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRange {
    pub min: f32,
    pub max: f32,
    /// Frames per second to hold.
    pub fps: f32,
}

/// Decides the internal resolution scale, frame by frame.
#[derive(Clone, Debug)]
pub struct ScaleController {
    scale: f32,
    smoothed_ms: f32,
    age: u32,
    since_change: u32,
    since_look: u32,
    calm: u32,
}

impl ScaleController {
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            smoothed_ms: 0.0,
            age: 0,
            since_change: SETTLE_FRAMES,
            since_look: 0,
            calm: 0,
        }
    }

    /// The scale to render the next frame at.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The smoothed GPU time the decisions are based on, in milliseconds.
    pub fn smoothed_ms(&self) -> f32 {
        self.smoothed_ms
    }

    /// Forget what was measured, for example after a change of settings.
    pub fn reset(&mut self, scale: f32) {
        *self = Self::new(scale);
    }

    /// Feed the GPU time of the latest frame, get the scale for the next one.
    pub fn update(&mut self, gpu_ms: f32, range: ScaleRange) -> f32 {
        let (min, max) = (range.min.min(range.max), range.max);
        self.scale = self.scale.clamp(min, max);
        self.age = self.age.saturating_add(1);
        self.since_change = self.since_change.saturating_add(1);
        self.since_look += 1;
        if !gpu_ms.is_finite() || gpu_ms <= 0.0 {
            return self.scale;
        }
        self.smoothed_ms = if self.smoothed_ms == 0.0 {
            gpu_ms
        } else {
            let sample = gpu_ms.min(self.smoothed_ms * SPIKE_LIMIT);
            self.smoothed_ms + (sample - self.smoothed_ms) * SMOOTHING
        };
        if self.age < WARM_UP_FRAMES || self.since_change < SETTLE_FRAMES {
            return self.scale;
        }
        let target = 1000.0 / range.fps.max(1.0) * BUDGET_SHARE;
        let load = self.smoothed_ms / target;
        self.calm = if load < UNDER_BUDGET {
            self.calm + 1
        } else {
            0
        };
        if self.since_look < LOOK_INTERVAL {
            return self.scale;
        }
        self.since_look = 0;

        let wanted = if load > OVER_BUDGET {
            // Pixels cost time in proportion to their number, which goes with the square.
            let ideal = self.scale * (1.0 / load).sqrt();
            Some(ideal.max(self.scale * (1.0 - MAX_STEP_DOWN)))
        } else if self.calm >= CALM_FRAMES && self.scale < max {
            let ideal = self.scale * (1.0 / load).sqrt();
            Some(ideal.min(self.scale * (1.0 + MAX_STEP_UP)))
        } else {
            None
        };
        if let Some(wanted) = wanted {
            let stepped = (wanted / SCALE_STEP).round() * SCALE_STEP;
            let next = stepped.clamp(min, max);
            if (next - self.scale).abs() >= SCALE_STEP * 0.5 {
                self.change(next);
            }
        }
        self.scale
    }

    fn change(&mut self, next: f32) {
        let ratio = (next / self.scale).powi(2);
        self.smoothed_ms *= FIXED_SHARE + (1.0 - FIXED_SHARE) * ratio;
        self.scale = next;
        self.since_change = 0;
        self.calm = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: ScaleRange = ScaleRange {
        min: 0.5,
        max: 1.0,
        fps: 60.0,
    };

    /// A GPU whose time is a fixed part plus a part that follows the pixel count, with a little
    /// noise and the delay of the real timestamp read-back.
    struct FakeGpu {
        fixed: f32,
        variable: f32,
        history: std::collections::VecDeque<f32>,
        seed: u32,
    }

    impl FakeGpu {
        fn new(fixed: f32, variable: f32) -> Self {
            Self {
                fixed,
                variable,
                history: std::iter::repeat_n(0.0, 4).collect(),
                seed: 12345,
            }
        }

        fn noise(&mut self) -> f32 {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (self.seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        }

        fn measure(&mut self, scale: f32) -> f32 {
            let ms = (self.fixed + self.variable * scale * scale) * (1.0 + 0.06 * self.noise());
            self.history.push_back(ms);
            self.history.pop_front().unwrap_or(ms)
        }
    }

    fn run(gpu: &mut FakeGpu, controller: &mut ScaleController, frames: usize) -> Vec<f32> {
        let mut scales = Vec::new();
        for _ in 0..frames {
            let ms = gpu.measure(controller.scale());
            scales.push(controller.update(ms, RANGE));
        }
        scales
    }

    #[test]
    fn heavy_load_lowers_the_scale_until_the_budget_holds() {
        let mut gpu = FakeGpu::new(5.0, 20.0);
        let mut controller = ScaleController::new(1.0);
        let scales = run(&mut gpu, &mut controller, 600);
        let end = *scales.last().unwrap();
        assert!(end < 0.9, "scale {end}");
        let cost = 5.0 + 20.0 * end * end;
        assert!((12.0..=16.7).contains(&cost), "{cost} ms at scale {end}");
    }

    #[test]
    fn light_load_keeps_the_full_scale() {
        let mut gpu = FakeGpu::new(3.0, 6.0);
        let mut controller = ScaleController::new(1.0);
        let scales = run(&mut gpu, &mut controller, 600);
        assert!(scales.iter().all(|s| (*s - 1.0).abs() < 1e-6));
    }

    #[test]
    fn the_scale_settles_without_oscillating() {
        for (fixed, variable) in [(5.0, 20.0), (4.0, 14.0), (8.0, 30.0), (2.0, 24.0)] {
            let mut gpu = FakeGpu::new(fixed, variable);
            let mut controller = ScaleController::new(1.0);
            let scales = run(&mut gpu, &mut controller, 1500);
            let tail = &scales[600..];
            let changes = tail.windows(2).filter(|w| w[0] != w[1]).count();
            let (lo, hi) = tail
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
            assert!(
                changes <= 3 && hi - lo <= 0.04,
                "fixed {fixed} variable {variable}: {changes} changes, {lo}..{hi}"
            );
        }
    }

    #[test]
    fn never_leaves_the_allowed_range() {
        let mut gpu = FakeGpu::new(30.0, 60.0);
        let mut controller = ScaleController::new(1.0);
        for scale in run(&mut gpu, &mut controller, 800) {
            assert!((RANGE.min..=RANGE.max).contains(&scale), "{scale}");
        }
        assert!((controller.scale() - RANGE.min).abs() < 1e-6);
    }

    #[test]
    fn recovers_resolution_when_the_load_drops() {
        let mut heavy = FakeGpu::new(5.0, 20.0);
        let mut controller = ScaleController::new(1.0);
        run(&mut heavy, &mut controller, 500);
        let low = controller.scale();
        let mut light = FakeGpu::new(3.0, 6.0);
        run(&mut light, &mut controller, 1500);
        assert!(
            controller.scale() > low + 0.1,
            "{low} -> {}",
            controller.scale()
        );
    }

    #[test]
    fn a_single_spike_does_not_move_the_scale() {
        let mut controller = ScaleController::new(1.0);
        for frame in 0..400 {
            let ms = if frame == 250 { 80.0 } else { 9.0 };
            controller.update(ms, RANGE);
        }
        assert_eq!(controller.scale(), 1.0);
    }

    #[test]
    fn frames_no_screen_shows_cost_no_resolution() {
        // 14 ms are enough for 60 pictures per second and too much for 90.
        let scale_for = |fps| {
            let mut controller = ScaleController::new(1.0);
            for _ in 0..600 {
                controller.update(14.0, ScaleRange { fps, ..RANGE });
            }
            controller.scale()
        };
        let slow = shown_fps(PresentMode::AutoVsync, Some(59_940));
        assert_eq!(slow, Some(59.94));
        assert_eq!(scale_for(worth_drawing(90.0, slow)), 1.0);
        assert!(scale_for(90.0) < 1.0);

        let fast = shown_fps(PresentMode::Fifo, Some(144_000));
        assert_eq!(worth_drawing(90.0, fast), 90.0);
        assert_eq!(shown_fps(PresentMode::AutoNoVsync, Some(60_000)), None);
        assert_eq!(shown_fps(PresentMode::AutoVsync, Some(0)), None);
        assert_eq!(worth_drawing(90.0, None), 90.0);
    }

    #[test]
    fn bad_numbers_are_ignored() {
        let mut controller = ScaleController::new(0.8);
        for ms in [f32::NAN, f32::INFINITY, -4.0, 0.0] {
            assert_eq!(controller.update(ms, RANGE), 0.8);
        }
    }

    #[test]
    fn a_new_range_pulls_the_scale_inside() {
        let mut controller = ScaleController::new(1.0);
        let narrow = ScaleRange {
            min: 0.5,
            max: 0.7,
            fps: 60.0,
        };
        assert!((controller.update(8.0, narrow) - 0.7).abs() < 1e-6);
    }
}
