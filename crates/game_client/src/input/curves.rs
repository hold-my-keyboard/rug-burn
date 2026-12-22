//! Dead zones and response curves: what a thumb does, turned into what the driver means.

use crate::camera::math::smooth;
use bevy::prelude::*;

/// Where a stick counts as pushed all the way: worn ones never reach 1.
const STEER_FULL: f32 = 0.96;
/// Share of the steering that is linear; the rest is cubic, for small corrections at speed.
const STEER_LINEAR: f32 = 0.55;

const AIM_FULL: f32 = 0.97;
/// Exponent of the aiming curve: 1 is linear, higher is finer around the middle.
const AIM_CURVE: f32 = 2.1;
/// Turning speed at full lean, radians/s: sideways and up and down.
const AIM_YAW: f32 = 3.3;
const AIM_PITCH: f32 = 1.75;
/// Leaning all the way for this long speeds the turn up by this much, to look behind quickly.
const RUSH_LEAN: f32 = 0.94;
const RUSH_AFTER: f32 = 0.18;
const RUSH_TIME: f32 = 0.35;
const RUSH_GAIN: f32 = 0.75;

/// Removes the dead zone and stretches the rest over 0 to 1.
fn live_share(x: f32, dead: f32, full: f32) -> f32 {
    let dead = dead.clamp(0.0, 0.8 * full);
    ((x.abs() - dead) / (full - dead)).clamp(0.0, 1.0)
}

/// Steering from the left stick, -1 to 1. `dead` is the share of the travel that counts as centred.
pub fn steering(x: f32, dead: f32) -> f32 {
    let lean = live_share(x, dead, STEER_FULL);
    x.signum() * (STEER_LINEAR * lean + (1.0 - STEER_LINEAR) * lean.powi(3))
}

/// Turns the right stick into a turning speed.
#[derive(Clone, Copy, Debug, Default)]
pub struct AimStick {
    /// Seconds the stick has been all the way over.
    pressed: f32,
}

impl AimStick {
    /// Turning speed in radians/s: x to the left, y up. The dead zone is round, so that diagonals
    /// do not snap to an axis.
    pub fn rate(&mut self, stick: Vec2, dead: f32, dt: f32) -> Vec2 {
        let length = stick.length();
        let lean = live_share(length, dead, AIM_FULL);
        if lean <= 0.0 {
            self.pressed = 0.0;
            return Vec2::ZERO;
        }
        // Only a sideways push rushes: nobody needs to look at the ceiling faster.
        if length > RUSH_LEAN && stick.x.abs() > 0.8 * length {
            self.pressed += dt;
        } else {
            self.pressed = 0.0;
        }
        let rush = 1.0 + RUSH_GAIN * smooth(RUSH_AFTER, RUSH_AFTER + RUSH_TIME, self.pressed);
        let push = stick / length * lean.powf(AIM_CURVE);
        Vec2::new(-push.x * AIM_YAW * rush, push.y * AIM_PITCH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEAD: f32 = 0.12;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_resting_stick_does_nothing_and_a_full_one_everything() {
        for x in [-0.11, 0.0, 0.05] {
            assert_eq!(steering(x, DEAD), 0.0);
        }
        assert!((steering(1.0, DEAD) - 1.0).abs() < 1e-6);
        assert!((steering(-1.0, DEAD) + 1.0).abs() < 1e-6);
        assert!(
            (steering(0.96, DEAD) - 1.0).abs() < 1e-3,
            "worn sticks reach full lock"
        );
        // Fine around the middle, and always more with more lean.
        assert!(steering(0.5, DEAD) < 0.4);
        let mut last = 0.0;
        for i in 0..=100 {
            let now = steering(i as f32 / 100.0, DEAD);
            assert!(now >= last);
            last = now;
        }
        // A silly setting still leaves something to steer with.
        assert!(steering(1.0, 1.0) > 0.99);
    }

    #[test]
    fn aiming_is_fine_in_the_middle_fast_at_the_edge_and_round() {
        let mut stick = AimStick::default();
        assert_eq!(stick.rate(Vec2::new(0.08, 0.08), DEAD, DT), Vec2::ZERO);
        let half = stick.rate(Vec2::new(0.5, 0.0), DEAD, DT);
        let full = stick.rate(Vec2::new(1.0, 0.0), DEAD, DT);
        assert!(half.x < 0.0, "right turns the yaw down");
        assert!(half.x.abs() < 0.3 * full.x.abs());
        // The direction of a diagonal is kept, apart from the slower pitch.
        let d = stick.rate(Vec2::splat(0.6), DEAD, DT);
        assert!((d.y / -d.x - AIM_PITCH / AIM_YAW).abs() < 1e-3);
        let up = stick.rate(Vec2::new(0.0, 0.8), DEAD, DT);
        assert!(up.y > 0.0, "up looks up");
    }

    #[test]
    fn a_long_push_turns_faster() {
        let mut stick = AimStick::default();
        let first = stick.rate(Vec2::X, DEAD, DT).x.abs();
        let mut last = first;
        for _ in 0..60 {
            last = stick.rate(Vec2::X, DEAD, DT).x.abs();
        }
        assert!(last > first * 1.6, "{first} {last}");
        stick.rate(Vec2::ZERO, DEAD, DT);
        let again = stick.rate(Vec2::X, DEAD, DT).x.abs();
        assert!((again - first).abs() < 1e-3);
    }
}
