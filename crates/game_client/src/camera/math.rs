//! Springs, angles and curves for the camera. All of it gives the same motion at 30, 60 and 240
//! frames per second.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

/// Anything a spring can move: numbers and vectors.
pub trait Linear:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
}

impl Linear for f32 {}
impl Linear for Vec2 {}
impl Linear for Vec3 {}

/// A critically damped spring: gets there as fast as possible without overshooting.
///
/// The step is the exact solution of the motion, not an approximation, so the frame rate makes no
/// difference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
pub struct Spring<T> {
    pub value: T,
    pub velocity: T,
}

impl<T: Linear> Spring<T> {
    pub fn at(value: T) -> Self {
        Self {
            value,
            velocity: T::default(),
        }
    }

    /// Moves towards a goal that has moved in a straight line from `from` to `to` during this
    /// step. Falls behind while the goal speeds up or slows down, but not while it moves steadily.
    pub fn follow(&mut self, from: T, to: T, rate: f32, dt: f32) {
        self.trail(from, to, rate, 1.0, dt);
    }

    /// Like [`follow`](Self::follow), but knows only a share of the goal's speed (`feed`, 0 to 1)
    /// and so trails a steadily moving goal by `2 (1 - feed) / rate` seconds.
    pub fn trail(&mut self, from: T, to: T, rate: f32, feed: f32, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let goal_speed = (to - from) * (1.0 / dt);
        let lag = goal_speed * (2.0 * (1.0 - feed) / rate);
        let error = from - self.value - lag;
        let closing = goal_speed - self.velocity;
        let c = closing + error * rate;
        let decay = (-rate * dt).exp();
        self.value = to - lag - (error + c * dt) * decay;
        self.velocity = goal_speed - (closing - c * (rate * dt)) * decay;
    }

    /// Moves towards a goal that counts as standing still, and so trails behind a moving one.
    pub fn settle(&mut self, goal: T, rate: f32, dt: f32) {
        self.follow(goal, goal, rate, dt);
    }
}

/// The same angle between -PI and PI.
pub fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Yaw of a direction: 0 looks along `-Z`, positive turns left.
pub fn yaw_of(direction: Vec3) -> f32 {
    (-direction.x).atan2(-direction.z)
}

/// Pitch of a direction, positive looks up.
pub fn pitch_of(direction: Vec3) -> f32 {
    direction.y.atan2(direction.xz().length())
}

/// The direction with this yaw and pitch.
pub fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z
}

/// 0 below `low`, 1 above `high`, a smooth S between them.
pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Share of the way to go in `dt` seconds at this rate, for simple smoothing.
pub fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

/// Passes small values through and never goes past `limit`: a clamp without a corner.
pub fn soft_limit(x: f32, limit: f32) -> f32 {
    limit * (x / limit).tanh()
}

/// [`soft_limit`] for the length of a vector.
pub fn soft_limit_vec(v: Vec3, limit: f32) -> Vec3 {
    let length = v.length();
    if length < 1e-5 {
        return v;
    }
    v * (soft_limit(length, limit) / length)
}

/// Smooth random motion between -1 and 1: value noise over time, one lane per axis.
pub fn wobble(time: f32, lane: u32) -> f32 {
    let step = time.floor();
    let corner = |offset: f32| {
        let seed = (step + offset) as i64 as u32;
        // A small integer hash; the constants are odd primes.
        let mut h = seed
            .wrapping_mul(0x9E37_79B1)
            .wrapping_add(lane.wrapping_mul(0x85EB_CA77));
        h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 13)).wrapping_mul(0x27D4_EB2F);
        ((h ^ (h >> 16)) as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let t = time - step;
    let s = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    corner(0.0) * (1.0 - s) + corner(1.0) * s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car that accelerates, brakes hard and turns, sampled at any time.
    fn path(t: f32) -> Vec3 {
        // Straight pieces of 1/60 s, because that is how the simulation moves.
        let at = |tick: f32| {
            let s = tick / 60.0;
            Vec3::new(
                (s * 1.7).sin() * 40.0,
                (s * 5.0).sin().abs() * 3.0,
                -s * s * 20.0,
            )
        };
        let tick = t * 60.0;
        at(tick.floor()).lerp(at(tick.floor() + 1.0), tick.fract())
    }

    fn chase(fps: f32, seconds: f32) -> Vec3 {
        let mut spring = Spring::at(path(0.0));
        let dt = 1.0 / fps;
        for i in 0..(seconds * fps).round() as usize {
            let t = i as f32 * dt;
            spring.follow(path(t), path(t + dt), 9.0, dt);
        }
        spring.value
    }

    #[test]
    fn springs_move_the_same_at_every_frame_rate() {
        let reference = chase(240.0, 2.0);
        for fps in [60.0, 120.0, 180.0] {
            let there = chase(fps, 2.0);
            assert!(
                there.distance(reference) < 0.02,
                "{fps}: {there} {reference}"
            );
        }
        // Slower than the simulation the goal's path gets coarser, but not by much.
        assert!(chase(30.0, 2.0).distance(reference) < 0.25);
    }

    #[test]
    fn a_steady_goal_is_met_exactly_and_an_accelerating_one_pulls_ahead() {
        let (dt, rate) = (1.0 / 120.0, 9.0);
        let mut spring = Spring::at(0.0);
        for i in 0..600 {
            let t = i as f32 * dt;
            spring.follow(t * 90.0, (t + dt) * 90.0, rate, dt);
        }
        assert!((spring.value - 5.0 * 90.0).abs() < 0.01, "{spring:?}");

        let mut spring = Spring::at(0.0);
        let at = |t: f32| 0.5 * 100.0 * t * t;
        for i in 0..240 {
            let t = i as f32 * dt;
            spring.follow(at(t), at(t + dt), rate, dt);
        }
        let lag = at(2.0) - spring.value;
        assert!((lag - 100.0 / (rate * rate)).abs() < 0.05, "lag {lag}");
    }

    #[test]
    fn trailing_falls_behind_by_the_promised_time() {
        for fps in [30.0, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let mut spring = Spring::at(0.0);
            for i in 0..(4.0 * fps) as usize {
                let t = i as f32 * dt;
                spring.trail(t * 2.0, (t + dt) * 2.0, 7.0, 0.45, dt);
            }
            let lag = 8.0 - spring.value;
            assert!((lag - 2.0 * 2.0 * 0.55 / 7.0).abs() < 0.01, "{fps}: {lag}");
        }
    }

    #[test]
    fn a_standing_goal_is_reached_without_overshoot() {
        let mut spring = Spring::at(0.0);
        let mut last = 0.0;
        for _ in 0..200 {
            spring.settle(10.0, 8.0, 1.0 / 60.0);
            assert!(spring.value >= last && spring.value <= 10.0 + 1e-3);
            last = spring.value;
        }
        assert!((last - 10.0).abs() < 1e-2);
        let before = spring;
        spring.settle(50.0, 8.0, 0.0);
        assert_eq!(spring, before, "a paused game does not move the camera");
    }

    #[test]
    fn angles_go_there_and_back() {
        for (yaw, pitch) in [(0.0, 0.0), (1.0, 0.4), (-2.9, -1.1), (3.1, 0.9)] {
            let d = direction(yaw, pitch);
            assert!((wrap(yaw_of(d) - yaw)).abs() < 1e-4);
            assert!((pitch_of(d) - pitch).abs() < 1e-4);
        }
        assert!((wrap(PI + 0.1) - (0.1 - PI)).abs() < 1e-5);
        assert!((wrap(-7.0 * PI - 0.2) - (PI - 0.2)).abs() < 1e-4);
    }

    #[test]
    fn soft_limits_keep_small_values_and_stop_big_ones() {
        assert!((soft_limit(0.05, 1.0) - 0.05).abs() < 1e-3);
        assert!(soft_limit(50.0, 1.0) <= 1.0 && soft_limit(-50.0, 1.0) >= -1.0);
        let v = soft_limit_vec(Vec3::new(30.0, 0.0, 40.0), 5.0);
        assert!(v.length() <= 5.0 && v.normalize().distance(Vec3::new(0.6, 0.0, 0.8)) < 1e-4);
        assert_eq!(soft_limit_vec(Vec3::ZERO, 5.0), Vec3::ZERO);
    }

    #[test]
    fn wobble_is_smooth_centred_and_different_per_lane() {
        let samples: Vec<f32> = (0..4000).map(|i| wobble(i as f32 * 0.01, 1)).collect();
        assert!(samples.iter().all(|s| s.abs() <= 1.0));
        let jump = samples
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(jump < 0.045, "jumps by {jump}");
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean.abs() < 0.2, "drifts by {mean}");
        assert!((0..50).any(|i| (wobble(i as f32, 1) - wobble(i as f32, 2)).abs() > 0.3));
    }
}
