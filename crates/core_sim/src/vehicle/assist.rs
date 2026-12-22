//! The invisible hand: steering that fits the speed, slides that hold their angle, jumps that land on
//! the wheels. Without it a toy car this quick would be a spinning top.

use super::handling::Handling;
use crate::units::GRAVITY;
use bevy::math::ops;
use bevy::prelude::*;

/// Slide angles below this are normal cornering and nobody's business.
const FREE_SLIDE: f32 = 0.10;
/// Speeds between which the slide helper fades in, units/s.
const SLIDE_SPEED: [f32; 2] = [10.0, 24.0];
/// The front wheels may point this much further than the best angle at full stick.
const STEER_MARGIN: f32 = 1.25;
/// Strongest turn the slide helper may add, rad/s².
const MAX_CATCH: f32 = 42.0;
/// Damping of the slide helper, as a share of critical.
const CATCH_DAMPING: f32 = 0.85;
/// How quickly a car stops turning by itself when nobody steers, 1/s.
const STRAIGHTEN: f32 = 5.0;
/// How a held slide depends on the stick: neutral, and full stick into or out of the turn.
const DRIFT_NEUTRAL: f32 = 0.55;
const DRIFT_STICK: f32 = 0.55;
/// Damping of the levelling in the air, as a share of critical, and of yaw and stunts in 1/s.
const AIR_DAMPING: f32 = 0.8;
const YAW_DAMPING: f32 = 4.0;
const STUNT_DAMPING: f32 = 2.2;
/// Stunts turn this much harder than the normal air control.
const STUNT: f32 = 2.6;

/// How a car moves over the ground.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Along the nose, units/s.
    pub speed: f32,
    /// Sideways, positive to the right.
    pub side: f32,
    /// Turning, positive to the left, rad/s.
    pub yaw: f32,
    /// Sideways acceleration the tyres can give right now, units/s².
    pub hold: f32,
}

impl Motion {
    /// Angle between the nose and the way it goes. Positive: the nose points to the left of the
    /// path, as in a slide through a left turn.
    pub fn slide(&self) -> f32 {
        ops::atan2(self.side, self.speed.abs())
    }

    pub fn planar(&self) -> f32 {
        ops::hypot(self.speed, self.side)
    }
}

/// 0 up to `from`, 1 beyond `to`, a straight line between.
pub fn fade(x: f32, [from, to]: [f32; 2]) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Angle of the front wheels in radians, positive to the right.
///
/// Full stick asks for the tightest turn the tyres can hold at this speed, and no more, so the car
/// answers the same way at every speed. In a slide the wheels follow the road by themselves.
pub fn front_wheels(
    hand: &Handling,
    lock: f32,
    wheelbase: f32,
    stick: f32,
    motion: &Motion,
) -> f32 {
    let speed = motion.planar();
    let tightest = ops::atan(wheelbase * motion.hold / (speed * speed).max(1.0));
    let best = ops::atan(hand.front.tyre.peak_slope * STEER_MARGIN);
    let reach = lock.min(tightest + best);
    let slide = motion.slide();
    let beyond = slide - slide.clamp(-FREE_SLIDE, FREE_SLIDE);
    let counter = if motion.speed > 0.0 {
        beyond * hand.drift.counter * fade(speed, SLIDE_SPEED)
    } else {
        0.0
    };
    (stick * reach + counter).clamp(-lock, lock)
}

/// Turning acceleration in rad/s² (positive to the left) that catches a slide or holds a drift.
///
/// `power` is how much the driver wants to keep sliding, 0..1: throttle or handbrake.
pub fn slide_helper(
    hand: &Handling,
    stick: f32,
    power: f32,
    handbrake: bool,
    motion: &Motion,
) -> f32 {
    let speed = motion.planar();
    let strength = fade(speed, SLIDE_SPEED);
    if strength <= 0.0 || motion.speed < 0.0 {
        return 0.0;
    }
    let slide = motion.slide();
    let side = slide.signum();
    // Hands off the stick: the car runs straight.
    let mut turn = -motion.yaw * STRAIGHTEN * (1.0 - stick.abs() * 4.0).max(0.0);
    // Stick to the left (negative) turns the nose to the left (positive slide).
    let into = -stick * side;
    let wanted = hand.drift.angle * power * (DRIFT_NEUTRAL + DRIFT_STICK * into).max(0.0);
    let excess = slide.abs() - wanted.max(FREE_SLIDE);
    let sliding = fade(slide.abs(), [FREE_SLIDE, FREE_SLIDE * 2.5]);
    if sliding > 0.0 && hand.drift.hold > 0.0 {
        // A car in a steady slide turns as fast as its path bends.
        let bend = side * 0.8 * motion.hold / speed.max(1.0) * (slide.abs() / 0.35).min(1.0);
        let damping = 2.0 * CATCH_DAMPING * hand.drift.hold.sqrt();
        turn -= sliding * (hand.drift.hold * excess * side + damping * (motion.yaw - bend));
    }
    if handbrake && stick.abs() > 0.1 && -stick * slide < hand.drift.angle {
        turn -= stick * hand.drift.kick;
    }
    turn.clamp(-MAX_CATCH, MAX_CATCH) * strength
}

/// What the driver does with the car in the air.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    pub throttle: f32,
    pub stick: f32,
    /// The handbrake lets go of the helper: the stick rolls the car and the throttle flips it.
    pub stunt: bool,
}

/// Turning acceleration in the air, world space. By itself the car looks for the ground with its
/// wheels. The stick turns it, the brake lifts the nose.
pub fn in_the_air(hand: &Handling, fly: &Flight, rotation: Quat, spin: Vec3, ground: Vec3) -> Vec3 {
    let [right, up, back] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis);
    if fly.stunt {
        let control = hand.air.control * STUNT;
        return right * (-fly.throttle * control) + back * (-fly.stick * control)
            - spin * STUNT_DAMPING;
    }
    let axis = up.cross(ground);
    let sine = axis.length();
    let angle = ops::atan2(sine, up.dot(ground));
    let axis = if sine > 0.05 {
        axis / sine * angle
    } else if up.dot(ground) < 0.0 {
        // Upside down: turn over along the length of the car, that is the quick way.
        back * angle
    } else {
        axis
    };
    let damping = 2.0 * AIR_DAMPING * hand.air.level.sqrt();
    hand.air.level * axis + right * (-fly.throttle).max(0.0) * hand.air.control
        - up * (fly.stick * hand.air.control)
        - (spin - up * spin.dot(up)) * damping
        - up * spin.dot(up) * YAW_DAMPING
}

/// Share of gravity worth of extra push down (or up, in the air).
pub fn weight(hand: &Handling, flying: bool, speed_share: f32) -> f32 {
    if flying {
        hand.air.float * GRAVITY
    } else {
        -hand.downforce * GRAVITY * speed_share.min(1.2).powi(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::VehicleClass;

    fn muscle() -> &'static Handling {
        Handling::of(VehicleClass::Muscle)
    }

    fn going(speed: f32, side: f32) -> Motion {
        Motion {
            speed,
            side,
            yaw: 0.0,
            hold: 110.0,
        }
    }

    #[test]
    fn the_lock_narrows_with_speed() {
        let at = |v| front_wheels(muscle(), 0.6, 4.3, 1.0, &going(v, 0.0));
        assert!((at(5.0) - 0.6).abs() < 1e-4);
        assert!(at(40.0) > at(90.0) && at(90.0) > 0.15);
        assert_eq!(
            front_wheels(muscle(), 0.6, 4.3, 0.0, &going(60.0, 0.0)),
            0.0
        );
    }

    #[test]
    fn the_front_wheels_steer_into_a_slide() {
        // The nose points left of the path, so the road goes off to the right.
        let slide = going(50.0, 30.0);
        assert!(slide.slide() > 0.4);
        assert!(front_wheels(muscle(), 0.6, 4.3, 0.0, &slide) > 0.2);
    }

    #[test]
    fn a_slide_is_caught_and_a_drift_is_held() {
        let slide = going(50.0, 30.0);
        let lift = slide_helper(muscle(), 0.0, 0.0, false, &slide);
        assert!(lift < 0.0, "off the throttle the nose comes back: {lift}");
        let drift = slide_helper(muscle(), -1.0, 1.0, false, &slide);
        assert!(
            drift > lift,
            "on the throttle and into the turn it may stay out"
        );
        let kick = slide_helper(muscle(), -1.0, 0.0, true, &going(50.0, 0.0));
        assert!(
            kick > 5.0,
            "the handbrake swings the nose to the left: {kick}"
        );
    }

    #[test]
    fn the_wheels_turn_to_the_ground() {
        for (tilt, axis) in [(0.5, Vec3::X), (2.6, Vec3::Z), (3.1, Vec3::X)] {
            let rotation = Quat::from_axis_angle(axis, tilt);
            let turn = in_the_air(muscle(), &Flight::default(), rotation, Vec3::ZERO, Vec3::Y);
            let next = Quat::from_scaled_axis(turn * 0.01) * rotation;
            assert!((next * Vec3::Y).y > (rotation * Vec3::Y).y, "{tilt} {axis}");
        }
    }

    #[test]
    fn the_throttle_alone_does_not_dive_the_nose() {
        let fly = |throttle, stunt| Flight {
            throttle,
            stick: 0.0,
            stunt,
        };
        let turn = |f: Flight| in_the_air(muscle(), &f, Quat::IDENTITY, Vec3::ZERO, Vec3::Y);
        assert_eq!(turn(fly(1.0, false)), Vec3::ZERO);
        assert!(turn(fly(-1.0, false)).x > 0.0, "the brake lifts the nose");
        assert!(turn(fly(1.0, true)).x < -10.0, "a front flip");
    }
}
