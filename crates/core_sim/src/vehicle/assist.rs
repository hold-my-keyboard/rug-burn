//! The invisible hand: steering that asks for a turn the tyres can hold, a body that follows it, jumps
//! that land on the wheels. Without it a toy car this quick would be a spinning top.

use super::handling::Handling;
use bevy::math::ops;
use bevy::prelude::*;

/// Slide angles below this are normal cornering and nobody's business.
const FREE_SLIDE: f32 = 0.10;
/// Speeds between which the helpers fade in, units/s.
const HELP_SPEED: [f32; 2] = [2.0, 8.0];
/// Share of what the tyres hold that full stick asks for. The rest is kept for bumps and the throttle.
const TRUST: f32 = 0.82;
/// How much of the twist of the rubber the front wheels are turned further by.
const RUBBER: f32 = 0.35;
/// How hard the body follows the steering, 1/s, and the hardest it may be turned: rad/s² per unit/s² of
/// what the tyres hold. On oil nobody helps.
const FOLLOW: f32 = 10.0;
const FOLLOW_MOST: f32 = 0.24;
/// On the handbrake the tail slows down over the last share of its way out, and then stays at the angle
/// by turning as fast as the path bends: this share of what the tyres hold.
const TAIL_ROOM: f32 = 0.45;
const TAIL_BEND: f32 = 0.80;
/// How hard the body comes round then, 1/s, and the hardest it may be turned, rad/s².
const TIGHT_FOLLOW: f32 = 12.0;
const TIGHT_MOST: f32 = 30.0;
/// The powerslide: the least angle it goes to, radians, how much of it the steering adds or takes away, and
/// how quickly the tail steps out, 1/s.
const SLIDE_LEAST: f32 = 0.45;
const SLIDE_STEER: f32 = 0.5;
const SLIDE_SWING: f32 = 4.5;
/// A car on oil or marbles spins as it likes up to this speed, rad/s. Faster than that nobody could follow.
const SPUN: f32 = 3.4;
/// How much of the class's counter-steering is left in a slide that nobody asked for.
const COUNTER_CAUGHT: f32 = 0.3;
/// Tracks, rollers and hover shells turn this much slower at top speed than standing still.
const PIVOT_CALM: f32 = 0.28;
/// A car that lost the ground for a moment is pulled back to it this hard, in g: fully up to the first
/// height above the ground, not at all from the second one, units. Real jumps leave the ground behind.
const STICK: f32 = 2.2;
const STICK_HEIGHT: [f32; 2] = [1.6, 4.2];
/// Rising faster than this, units/s, the car comes from a ramp at speed and may fly. Bumps and steps give
/// it less.
const STICK_RISE: [f32; 2] = [9.5, 13.0];
/// Falling faster than this it is on its way down anyway.
const STICK_FALL: [f32; 2] = [3.0, 9.0];
/// Damping of the levelling in the air, as a share of critical, and of yaw and stunts in 1/s.
const AIR_DAMPING: f32 = 0.9;
const YAW_DAMPING: f32 = 4.0;
const STUNT_DAMPING: f32 = 2.2;
/// Stunts turn this much harder than the normal air control.
const STUNT: f32 = 4.0;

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

/// How fast a wheeled car turns at full stick, rad/s.
///
/// It is what the class does at this speed (`turn`: rolling slowly and at `top_speed`), as long as the
/// steering lock gets there and the tyres hold it with something to spare. So the same key always means
/// the same kind of turn, and no key asks for a slide. `hold` is the sideways pull of the tyres in
/// units/s².
pub fn turn_rate(
    turn: [f32; 2],
    top_speed: f32,
    lock: f32,
    wheelbase: f32,
    hold: f32,
    speed: f32,
) -> f32 {
    let speed = speed.abs();
    let [slow, fast] = turn;
    let wanted = slow + (fast - slow) * (speed / top_speed.max(1.0)).min(1.0);
    let by_lock = speed * ops::tan(lock) / wheelbase.max(0.5);
    let by_tyres = TRUST * hold / speed.max(1.0);
    wanted.min(by_lock).min(by_tyres)
}

/// The same for whatever turns without steering wheels. `steer` is how fast it turns on the spot.
pub fn pivot_rate(steer: f32, top_speed: f32, speed: f32) -> f32 {
    steer * (1.0 - PIVOT_CALM * (speed.abs() / top_speed.max(1.0)).min(1.0))
}

/// Angle of the front wheels in radians, positive to the right, for a turn at `rate`. In a slide they
/// follow the road by themselves.
pub fn front_wheels(
    hand: &Handling,
    lock: f32,
    wheelbase: f32,
    stick: f32,
    rate: f32,
    handbrake: bool,
    motion: &Motion,
) -> f32 {
    let speed = motion.planar().max(1.0);
    let circle = ops::atan(wheelbase * rate / speed);
    let used = (rate * speed / motion.hold.max(1.0)).clamp(0.0, 1.0);
    let rubber = ops::atan(hand.front.tyre.peak_slope * (1.0 - (1.0 - used).sqrt()));
    let reach = lock.min(circle + rubber * RUBBER);
    let slide = motion.slide();
    let beyond = slide - slide.clamp(-FREE_SLIDE, FREE_SLIDE);
    let counter = if motion.speed > 0.0 {
        let much = if handbrake { 1.0 } else { COUNTER_CAUGHT };
        beyond * hand.drift.counter * much * fade(speed, HELP_SPEED)
    } else {
        0.0
    };
    (stick * reach + counter).clamp(-lock, lock)
}

/// How fast the car should be turning now in rad/s, positive to the left. `rate` is the answer of
/// [`turn_rate`], `tight` how fast the handbrake turns it at full stick.
pub fn wanted_turn(
    hand: &Handling,
    stick: f32,
    rate: f32,
    tight: f32,
    handbrake: bool,
    motion: &Motion,
) -> f32 {
    if motion.speed < 0.0 {
        return stick * rate;
    }
    if !handbrake || hand.drift.angle <= 0.0 {
        return -stick * rate;
    }
    let out = -motion.slide() * stick.signum();
    let room = ((hand.drift.angle - out) / (hand.drift.angle * TAIL_ROOM)).clamp(0.0, 1.0);
    let bend = (TAIL_BEND * motion.hold / motion.planar().max(1.0)).min(tight);
    -stick * (bend + (tight - bend) * room)
}

/// Turning acceleration in rad/s² (positive to the left) that makes the body do what the steering says.
/// It also is what keeps a car straight when nobody steers, and after somebody ran into it.
pub fn follow(wanted: f32, motion: &Motion) -> f32 {
    let most = motion.hold * FOLLOW_MOST;
    ((wanted - motion.yaw) * FOLLOW).clamp(-most, most) * fade(motion.planar(), HELP_SPEED)
}

/// The same with the handbrake on. The tyres have no say in it, or the car would swing round until it goes
/// backwards.
pub fn come_round(wanted: f32, motion: &Motion) -> f32 {
    let turn = (wanted - motion.yaw) * TIGHT_FOLLOW;
    turn.clamp(-TIGHT_MOST, TIGHT_MOST) * fade(motion.planar(), HELP_SPEED)
}

/// How fast a car turns in a powerslide to `side` (positive to the right), rad/s, positive to the left. The
/// tail comes round until the car stands at its angle, and then it only follows the bend of its path.
/// Steering into the slide makes it wider, steering against it narrower. `tight` is the most it turns.
pub fn powerslide(hand: &Handling, side: f32, stick: f32, tight: f32, motion: &Motion) -> f32 {
    let wish = hand.drift.angle.max(SLIDE_LEAST) * (1.0 + SLIDE_STEER * stick * side.signum());
    let out = -motion.slide() * side.signum();
    let bend = TAIL_BEND * motion.hold / motion.planar().max(1.0);
    let turn = (bend + (wish - out) * SLIDE_SWING).clamp(-tight, tight);
    -side * turn
}

/// What keeps a car on oil from turning into a top. `None` as long as it does not spin that fast.
pub fn spun(yaw: f32) -> Option<f32> {
    (yaw.abs() > SPUN).then(|| (yaw.clamp(-SPUN, SPUN) - yaw) * TIGHT_FOLLOW)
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

/// How many times its weight a car sits on the ground with. `standing` is the share of its wheels that
/// touch it, `share` its speed as a share of the top speed.
pub fn press(hand: &Handling, standing: f32, share: f32) -> f32 {
    1.0 + hand.downforce * share.min(1.2).powi(2) * standing * standing
}

/// Extra pull down in g on a car that lost the ground for a moment. `height` is how far its wheels are
/// above it, `rise` how fast it is going up.
pub fn stick(height: f32, rise: f32) -> f32 {
    STICK
        * (1.0 - fade(height, STICK_HEIGHT))
        * (1.0 - fade(rise, STICK_RISE))
        * (1.0 - fade(-rise, STICK_FALL))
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
            hold: 100.0,
        }
    }

    fn rate(speed: f32) -> f32 {
        turn_rate(muscle().turn, 56.0, 0.6, 4.3, 100.0, speed)
    }

    #[test]
    fn a_car_turns_tamely_at_every_speed() {
        // Creeping along the lock decides, then the class, then the tyres.
        assert!(rate(3.0) < 0.6 && rate(0.0) == 0.0);
        assert!(rate(20.0) > 1.8 && rate(20.0) <= muscle().turn[0]);
        assert!(rate(56.0) < rate(30.0) && rate(56.0) > 1.2);
        for speed in [5.0, 15.0, 30.0, 56.0, 80.0] {
            assert!(rate(speed) * speed < 0.83 * 100.0, "slides at {speed}");
        }
        assert!(
            turn_rate([2.0, 1.5], 50.0, 0.6, 4.3, 15.0, 40.0) < 0.4,
            "on oil"
        );
        assert!(pivot_rate(2.0, 30.0, 30.0) < pivot_rate(2.0, 30.0, 0.0));
    }

    #[test]
    fn the_lock_narrows_with_speed() {
        let at = |v| front_wheels(muscle(), 0.6, 4.3, 1.0, rate(v), false, &going(v, 0.0));
        assert!((at(4.0) - 0.6).abs() < 1e-3);
        assert!(at(20.0) > at(50.0) && at(50.0) > 0.1);
        assert_eq!(
            front_wheels(
                muscle(),
                0.6,
                4.3,
                0.0,
                rate(40.0),
                false,
                &going(40.0, 0.0)
            ),
            0.0
        );
    }

    #[test]
    fn the_front_wheels_steer_into_a_slide() {
        // The nose points left of the path, so the road goes off to the right.
        let slide = going(30.0, 20.0);
        assert!(slide.slide() > 0.4);
        let at = |handbrake| front_wheels(muscle(), 0.6, 4.3, 0.0, 1.5, handbrake, &slide);
        assert!(at(true) > 0.2 && at(false) > 0.0 && at(false) < at(true));
    }

    #[test]
    fn the_body_follows_the_steering_and_only_the_handbrake_lets_the_tail_go() {
        let straight = going(40.0, 0.0);
        let turn = |stick, handbrake, motion: &Motion| {
            wanted_turn(muscle(), stick, 1.8, 3.3, handbrake, motion)
        };
        assert_eq!(turn(1.0, false, &straight), -1.8, "right is negative");
        assert_eq!(turn(0.0, true, &straight), 0.0);
        assert!(turn(-1.0, true, &straight) > 3.2, "the tight turn");
        // At its angle the car turns only as fast as its path bends.
        let out = going(30.0, 28.0);
        assert!(out.slide() > muscle().drift.angle);
        assert!(turn(-1.0, true, &out) < 2.2 && turn(-1.0, true, &out) > 1.0);
        // Backwards the nose goes the other way.
        assert_eq!(turn(1.0, false, &going(-10.0, 0.0)), 1.8);
        // Knocked into a spin, it comes to rest.
        let spinning = Motion {
            yaw: 3.0,
            ..straight
        };
        assert!(follow(0.0, &spinning) < -15.0);
        assert_eq!(
            follow(
                0.0,
                &Motion {
                    hold: 0.0,
                    ..spinning
                }
            ),
            0.0
        );
        assert!(come_round(3.0, &spinning).abs() < 1e-3 && come_round(-3.0, &spinning) < -25.0);
        assert!(spun(2.0).is_none() && spun(5.0).is_some_and(|turn| turn < -10.0));
    }

    #[test]
    fn a_bump_is_no_jump() {
        assert!(stick(0.5, 8.0) > 1.5, "thrown up by a bump");
        assert_eq!(stick(0.5, 15.0), 0.0, "off a ramp at speed");
        assert_eq!(stick(8.0, 2.0), 0.0, "over the edge of a table");
        assert_eq!(stick(0.5, -15.0), 0.0, "coming down");
        let hand = Handling::of(VehicleClass::Buggy);
        assert_eq!(press(hand, 1.0, 0.0), 1.0);
        assert!(press(hand, 1.0, 1.0) > 1.5 && press(hand, 0.5, 1.0) < 1.3);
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
