//! Springs and followers that run the same at any frame rate.

use std::f32::consts::{PI, TAU};

/// A damped spring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    /// Moves towards `target` with the given frequency (Hz) and damping ratio (1 = no overshoot).
    /// Split into small steps, so a slow frame cannot blow it up.
    pub fn step(&mut self, target: f32, hz: f32, damping: f32, dt: f32) {
        let omega = TAU * hz;
        let steps = ((dt * omega * 4.0).ceil() as usize).clamp(1, 24);
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.v += (omega * omega * (target - self.x) - 2.0 * damping * omega * self.v) * h;
            self.x += self.v * h;
        }
    }
}

/// Share of the way to the goal that an exponential follower with this speed covers in `dt`.
pub fn follow(speed: f32, dt: f32) -> f32 {
    1.0 - (-speed * dt).exp()
}

/// `to`, moved by whole turns to where it is closest to `from`, so interpolation never takes the
/// long way round.
pub fn nearest_turn(from: f32, to: f32) -> f32 {
    from + (to - from + PI).rem_euclid(TAU) - PI
}

/// What the eye should see of something that turns or runs at `rate` (per second), when it repeats every
/// `period` (five spokes: a fifth of a turn; track: one link).
///
/// Slow motion is shown exactly. Fast motion would alias: at 60 frames a second a wheel seems to
/// stand still or run backwards. So the shown rate levels off at a bit under half a period per frame,
/// where it still looks fast and always turns the right way.
pub fn visible_rate(rate: f32, period: f32, dt: f32) -> f32 {
    let limit = 0.36 * period / dt.max(1.0 / 400.0);
    limit * (rate / limit).tanh()
}

/// Smooth way from 0 at 0 to 1 at 1.
pub fn ramp(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A number between 0 and 1 that jumps around `hz` times a second: flickering lamps, vibration.
pub fn flicker(clock: f32, hz: f32, seed: u32) -> f32 {
    let step = (clock * hz).floor() as i64 as u32;
    let mut h = step.wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65_535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak_and_end(damping: f32, dt: f32) -> (f32, f32) {
        let mut spring = Spring::default();
        let mut peak: f32 = 0.0;
        for _ in 0..(2.0 / dt) as usize {
            spring.step(1.0, 4.0, damping, dt);
            peak = peak.max(spring.x);
        }
        (peak, spring.x)
    }

    #[test]
    fn springs_settle_and_only_overshoot_when_asked_to() {
        for dt in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
            let (peak, end) = peak_and_end(1.0, dt);
            assert!(
                (end - 1.0).abs() < 0.01 && peak < 1.01,
                "{dt}: {peak} {end}"
            );
            let (peak, _) = peak_and_end(0.3, dt);
            assert!(peak > 1.25 && peak < 1.6, "{dt}: {peak}");
        }
    }

    #[test]
    fn a_hanging_frame_does_not_blow_a_spring_up() {
        let mut spring = Spring::default();
        spring.step(1.0, 6.0, 0.2, 0.5);
        assert!(spring.x.abs() < 3.0, "{}", spring.x);
    }

    #[test]
    fn angles_take_the_short_way() {
        assert!((nearest_turn(3.0, -3.0) - (TAU - 3.0)).abs() < 1e-5);
        assert!((nearest_turn(0.2, 0.3) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn fast_wheels_never_seem_to_turn_backwards() {
        let period = TAU / 5.0;
        let dt = 1.0 / 60.0;
        let mut last = 0.0;
        for rate in 1..300 {
            let shown = visible_rate(rate as f32, period, dt);
            assert!(shown >= last && shown * dt < period / 2.0);
            last = shown;
        }
        assert!(
            (visible_rate(3.0, period, dt) - 3.0).abs() < 0.1,
            "slow is exact"
        );
        assert!(visible_rate(-100.0, period, dt) < 0.0);
    }

    #[test]
    fn flicker_covers_its_range() {
        let values: Vec<f32> = (0..200).map(|i| flicker(i as f32 * 0.1, 10.0, 7)).collect();
        assert!(values.iter().any(|v| *v < 0.2) && values.iter().any(|v| *v > 0.8));
        assert!(values.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
