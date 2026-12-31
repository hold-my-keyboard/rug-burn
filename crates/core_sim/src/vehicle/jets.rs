//! Jump jets and the rocket: off the ground with a key, one more move in the air, and a boost that
//! carries the car wherever its nose points.
//!
//! * A **tap** jumps, **holding** the key goes on pushing for a moment and jumps higher.
//! * **Pressed again in the air**: another jump, or with the stick to one side a dodge with a roll. Once
//!   until the wheels are on the ground again, and it costs fuel.
//! * **Boosting in the air** after that is a rocket.
//! * **A person steers by looking**: the nose follows the view, the steering rolls the car, the brake flips
//!   it backwards. The handbrake lets go: the car keeps its line and only the gun follows the view. Close
//!   to the ground and without boost the car puts its wheels down by itself.
//! * **Bots** have the stick: up, down, and level on the gas.
//! * The tank refills on the ground only. **Flips** that end on the wheels give some of it back.

use super::handling::{Air, Handling};
use super::{DriveInput, Simulated, Vehicle, VehicleState};
use crate::combat::{FLAT_FROM, Status};
use crate::fx::FxCue;
use crate::schedule::SimRole;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::math::ops;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Seconds between two jumps from the ground.
const HOP_REST: f32 = 0.8;
/// The rest after the move in the air. Longer than what can be left of the other, so that whoever watches
/// [`VehicleState::hop`] sees it go up both times.
const AIR_REST: f32 = 1.2;
/// While the rest is longer than this, the car is on its way up and nothing pulls it back.
pub const HOP_FREE: f32 = 0.35;
/// For this long after a jump the wheels may still touch the ground it came from.
const LEAVING: f32 = 0.12;
/// Ticks for which holding the key goes on pushing.
const HOLD_TICKS: u8 = 14;
/// What the move in the air takes out of the tank.
pub const AIR_COST: f32 = 0.12;
/// The second jump, as a share of the first one's speed.
const SECOND: f32 = 0.9;
/// The dodge: speed sideways, units/s, the least it leaves upwards, how far the stick must be over, and
/// how many ticks the roll takes.
const DODGE: f32 = 26.0;
const DODGE_RISE: f32 = 5.0;
const DODGE_STICK: f32 = 0.3;
const ROLL_TICKS: i8 = 27;
/// In the air for this long, lifting the nose begins a flight without a jump: off a ramp or a table.
const TAKE_OFF: f32 = 0.3;
/// How far the brake or the stick must be pressed to mean the nose.
const NOSE_DEAD: f32 = 0.15;
/// The tank empties this much faster in flight than on the ground.
pub const FLIGHT_BURN: f32 = 1.0;
/// What a whole flip or roll pays into the tank, and the most one jump may pay.
const TRICK_FUEL: f32 = 0.3;
const TRICK_MOST: f32 = 0.75;
/// A turn may lack this many radians, because the car helps with the landing. Only who stands this
/// upright (cosine) has landed it.
const TRICK_SLACK: f32 = 0.9;
const TRICK_UPRIGHT: f32 = 0.7;
/// The steepest climb and dive, radians, and over how many before that the nose slows down.
const STEEPEST: f32 = 1.35;
const STEEP_SOFT: f32 = 0.6;
/// How hard the gas brings the nose back to level, 1/s, and how far a turn banks, radians.
const LEVEL: f32 = 3.0;
const BANK: f32 = 0.55;
const BANK_RATE: f32 = 6.0;
/// How quickly the car reaches the turn it is asked for, 1/s: in flight, and in the roll of a dodge.
const FOLLOW: f32 = 11.0;
const ROLL_FOLLOW: f32 = 18.0;

/// How quickly a boosting car in flight loses the speed that does not go along its nose, 1/s. That is what
/// makes it fly where it points instead of drifting on, and what is easier here than in space.
pub const AIR_GRIP: f32 = 2.6;
/// How hard the nose goes after the view, 1/s.
const TRACK: f32 = 9.0;
/// How far it banks for every radian that it still has to turn, and the most of it.
const TRACK_BANK: [f32; 2] = [1.1, 0.7];
/// How fast the steering rolls the car and the brake flips it, rad/s, and how far the stick must be over.
const SPIN: f32 = 7.0;
const SPIN_DEAD: f32 = 0.3;
/// Below this height, units, a car that falls without boost turns its wheels to the ground.
const LANDING_HEIGHT: f32 = 9.0;

/// Where a car is between a jump and the landing. Goes over the network with the pose, so that a
/// prediction that is run again jumps again in the same tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
pub struct Leap {
    /// The key was down in the last tick.
    pub held: bool,
    /// The move in the air is used up.
    pub spent: bool,
    /// Left the ground on purpose: the boost is a rocket now.
    pub flying: bool,
    /// Ticks for which holding the key still pushes.
    pub lift: u8,
    /// Ticks left of the roll of a dodge. Negative rolls to the left.
    pub roll: i8,
    /// How far the car has turned over since it left the ground, radians: nose up, and to the left.
    pub turned: Vec2,
}

/// Which way the driver wants the nose, -1 down to 1 up.
pub fn nose(input: &DriveInput) -> f32 {
    let brake = (-input.throttle).max(0.0);
    let wish = if input.pitch.abs() > brake {
        input.pitch
    } else {
        brake
    };
    if wish.abs() > NOSE_DEAD {
        wish.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// How many whole turns are in what a car has turned over.
fn flips(turned: Vec2) -> f32 {
    let whole = |angle: f32| ((angle.abs() + TRICK_SLACK) / TAU).floor();
    whole(turned.x) + whole(turned.y)
}

type Jumper<'a> = (
    &'a Vehicle,
    &'a DriveInput,
    &'a Status,
    &'a mut VehicleState,
    Forces,
);

/// Jumps, dodges, and what a landing pays.
pub fn jump(
    role: Res<SimRole>,
    mut vehicles: Query<Jumper, With<Simulated>>,
    mut fx: MessageWriter<FxCue>,
) {
    for (vehicle, input, status, mut state, mut forces) in &mut vehicles {
        let hand = Handling::of(vehicle.shell.class());
        let rotation = forces.rotation();
        let up = rotation * Vec3::Y;
        state.hop = (state.hop - TICK).max(0.0);
        let mut leap = state.leap;
        let pressed = input.jump && !leap.held;
        leap.held = input.jump;
        let works = status.emp <= 0.0 && status.glued <= 0.0 && status.squash < FLAT_FROM;
        let free = state.hop <= 0.0 && state.flip <= 0.0;

        if state.grounded > 0 && state.hop < HOP_REST - LEAVING {
            let turns = flips(leap.turned);
            if turns > 0.0 && up.y > TRICK_UPRIGHT {
                state.boost = (state.boost + (turns * TRICK_FUEL).min(TRICK_MOST)).min(1.0);
                if *role == SimRole::Authority {
                    fx.write(FxCue::Trick {
                        slot: vehicle.slot,
                        turns: turns as u8,
                        point: forces.position(),
                    });
                }
            }
            leap = Leap {
                held: leap.held,
                ..default()
            };
        } else if state.grounded == 0 {
            if leap.roll == 0 {
                let spin = forces.angular_velocity();
                leap.turned +=
                    Vec2::new(spin.dot(rotation * Vec3::X), spin.dot(rotation * Vec3::Z)) * TICK;
            }
            let wants = input.guide || nose(input) > 0.0;
            if state.air_time > TAKE_OFF && wants && state.flip <= 0.0 && works {
                leap.flying = true;
            }
        }

        if pressed && works && free && state.grounded >= 2 {
            state.hop = HOP_REST;
            leap.lift = HOLD_TICKS;
            leap.flying = true;
            *forces.linear_velocity_mut() += up.lerp(Vec3::Y, 0.5) * hand.hop;
        } else if pressed
            && works
            && state.flip <= 0.0
            && state.grounded == 0
            && !leap.spent
            && state.boost >= AIR_COST
        {
            state.hop = AIR_REST;
            leap.spent = true;
            leap.flying = true;
            leap.lift = 0;
            state.boost -= AIR_COST;
            let side = (input.steer + input.strafe).clamp(-1.0, 1.0);
            let velocity = forces.linear_velocity_mut();
            if side.abs() > DODGE_STICK {
                leap.roll = if side > 0.0 { ROLL_TICKS } else { -ROLL_TICKS };
                let right = (rotation * Vec3::X).with_y(0.0).normalize_or_zero();
                *velocity += right * DODGE * side.signum();
                velocity.y = velocity.y.max(DODGE_RISE);
            } else {
                velocity.y = velocity.y.max(0.0) + hand.hop * SECOND;
            }
        }
        if leap.lift > 0 {
            if input.jump && works {
                leap.lift -= 1;
                *forces.linear_velocity_mut() += Vec3::Y * hand.air.lift * TICK;
            } else {
                leap.lift = 0;
            }
        }
        leap.roll -= leap.roll.signum();
        state.leap = leap;
    }
}

/// Whether a car that falls at this height above the ground gets its wheels down by itself.
pub fn lands(height: f32, rise: f32, boosting: bool) -> bool {
    !boosting && rise < 0.0 && height < LANDING_HEIGHT
}

/// Turning acceleration of a car that follows the view, world space. `heading` is a unit vector, `stick`
/// rolls, positive to the right, `brake` flips backwards.
pub fn track(air: &Air, heading: Vec3, stick: f32, brake: f32, rotation: Quat, spin: Vec3) -> Vec3 {
    let [right, up, back] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis);
    if brake > SPIN_DEAD {
        return (right * (SPIN * brake) - spin) * FOLLOW;
    }
    let axis = (-back).cross(heading);
    let angle = ops::atan2(axis.length(), (-back).dot(heading));
    // Straight behind every way is as long: then it turns on the level.
    let axis = axis.try_normalize().unwrap_or(Vec3::Y);
    let turn = axis * (angle * TRACK).min(air.turn);
    let roll = if stick.abs() > SPIN_DEAD {
        -stick * SPIN
    } else {
        let flat = back.xz().length();
        let aside = axis.y * angle.min(1.0);
        let lean = (aside * TRACK_BANK[0]).clamp(-TRACK_BANK[1], TRACK_BANK[1]);
        let bank = ops::atan2(right.y, up.y);
        let off = (lean - bank + PI).rem_euclid(TAU) - PI;
        (off * BANK_RATE).clamp(-SPIN, SPIN) * flat
    };
    (turn + back * roll - spin) * FOLLOW
}

/// Turning acceleration in flight, world space. `nose` is the answer of [`nose`], `level` asks for the
/// horizon, `stick` turns, positive to the right.
pub fn fly(air: &Air, nose: f32, level: bool, stick: f32, rotation: Quat, spin: Vec3) -> Vec3 {
    let [right, up, back] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis);
    let climb = ops::asin((-back.y).clamp(-1.0, 1.0));
    let pitch = if nose != 0.0 {
        let room = (STEEPEST - climb * nose.signum()) / STEEP_SOFT;
        nose * air.turn * room.clamp(-1.0, 1.0)
    } else if level {
        (-climb * LEVEL).clamp(-air.turn, air.turn)
    } else {
        0.0
    };
    // Which way is up does not matter to a car that points at the ceiling.
    let flat = ops::cos(climb);
    let bank = ops::atan2(right.y, up.y);
    let roll = (((-stick * BANK - bank + PI).rem_euclid(TAU) - PI) * BANK_RATE).clamp(-7.0, 7.0);
    let wanted = right * pitch - Vec3::Y * (stick * air.turn * 0.8) + back * (roll * flat);
    (wanted - spin) * FOLLOW
}

/// Turning acceleration during the roll of a dodge.
pub fn roll(ticks: i8, rotation: Quat, spin: Vec3) -> Vec3 {
    let rate = TAU / (f32::from(ROLL_TICKS) * TICK);
    let wanted = rotation * Vec3::NEG_Z * (rate * f32::from(ticks.signum()));
    (wanted - spin) * ROLL_FOLLOW
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::VehicleClass;

    fn air() -> &'static Air {
        &Handling::of(VehicleClass::Buggy).air
    }

    /// Lets a car without mass follow the controls for a while.
    fn flown(nose: f32, level: bool, stick: f32, from: Quat, seconds: f32) -> Quat {
        let (mut rotation, mut spin) = (from, Vec3::ZERO);
        for _ in 0..(seconds / TICK) as u32 {
            spin += fly(air(), nose, level, stick, rotation, spin) * TICK;
            rotation = (Quat::from_scaled_axis(spin * TICK) * rotation).normalize();
        }
        rotation
    }

    fn climb(rotation: Quat) -> f32 {
        (rotation * Vec3::NEG_Z).y.asin()
    }

    #[test]
    fn the_nose_goes_up_stays_there_and_comes_back() {
        let up = flown(1.0, false, 0.0, Quat::IDENTITY, 0.4);
        assert!(climb(up) > 0.6, "{}", climb(up));
        let held = flown(0.0, false, 0.0, up, 1.0);
        assert!(climb(held) > 0.6 && climb(held) < 1.4);
        assert!(climb(flown(0.0, true, 0.0, held, 1.5)).abs() < 0.08);
        // Never over the top, however long the key is held.
        let steep = flown(1.0, false, 0.0, Quat::IDENTITY, 4.0);
        assert!((1.1..1.45).contains(&climb(steep)), "{}", climb(steep));
        assert!((steep * Vec3::Y).y > 0.0);
        assert!(climb(flown(-1.0, false, 0.0, Quat::IDENTITY, 2.0)) < -1.0);
    }

    #[test]
    fn a_turn_banks_to_its_own_side() {
        let right = flown(0.0, true, 1.0, Quat::IDENTITY, 0.5);
        assert!((right * Vec3::NEG_Z).x > 0.5, "the nose goes to the right");
        assert!((right * Vec3::X).y < -0.2, "and the right side down");
        let over = flown(0.0, true, 0.0, Quat::from_rotation_z(3.0), 2.0);
        assert!((over * Vec3::Y).y > 0.98, "it does not stay on its head");
    }

    #[test]
    fn the_nose_goes_where_the_driver_looks() {
        let looks = [
            Vec3::new(0.7, 0.6, -0.4),
            Vec3::new(-1.0, 0.0, 0.1),
            Vec3::new(0.2, -0.7, -0.6),
            Vec3::Z,
        ];
        for class in VehicleClass::ALL {
            let air = &Handling::of(class).air;
            for look in looks.map(Vec3::normalize) {
                let (mut rotation, mut spin) = (Quat::IDENTITY, Vec3::ZERO);
                for _ in 0..(2.0 / TICK) as u32 {
                    spin += track(air, look, 0.0, 0.0, rotation, spin) * TICK;
                    rotation = (Quat::from_scaled_axis(spin * TICK) * rotation).normalize();
                }
                let off = (rotation * Vec3::NEG_Z).angle_between(look);
                assert!(off < 0.04, "{class:?} is {off} off {look}");
                assert!((rotation * Vec3::X).y.abs() < 0.08, "and does not lean");
                assert!((rotation * Vec3::Y).y > 0.0);
            }
        }
    }

    #[test]
    fn steering_rolls_around_the_nose_and_the_brake_flips() {
        let (mut rotation, mut spin, mut rolled, mut flipped) =
            (Quat::IDENTITY, Vec3::ZERO, 0.0, 0.0);
        for _ in 0..60 {
            spin += track(air(), Vec3::NEG_Z, 1.0, 0.0, rotation, spin) * TICK;
            rotation = (Quat::from_scaled_axis(spin * TICK) * rotation).normalize();
            rolled -= spin.dot(rotation * Vec3::Z) * TICK;
        }
        assert!(rolled > 5.5 && (rotation * Vec3::NEG_Z).z < -0.98);
        for _ in 0..60 {
            spin += track(air(), Vec3::NEG_Z, 0.0, 1.0, rotation, spin) * TICK;
            rotation = (Quat::from_scaled_axis(spin * TICK) * rotation).normalize();
            flipped += spin.dot(rotation * Vec3::X) * TICK;
        }
        assert!(flipped > 5.5, "{flipped}");
    }

    #[test]
    fn a_dodge_rolls_once_to_its_side() {
        let (mut rotation, mut spin, mut angle) = (Quat::IDENTITY, Vec3::ZERO, 0.0);
        for _ in 0..ROLL_TICKS {
            spin += roll(ROLL_TICKS, rotation, spin) * TICK;
            rotation = (Quat::from_scaled_axis(spin * TICK) * rotation).normalize();
            angle -= spin.dot(rotation * Vec3::Z) * TICK;
        }
        assert!((4.5..6.4).contains(&angle), "{angle}");
    }

    #[test]
    fn only_whole_turns_count_and_the_brake_means_the_nose() {
        assert_eq!(flips(Vec2::new(4.0, -4.0)), 0.0);
        assert_eq!(flips(Vec2::new(5.8, 0.5)), 1.0);
        assert_eq!(flips(Vec2::new(-TAU * 2.0, 6.0)), 3.0);
        let input = |throttle, pitch| DriveInput {
            throttle,
            pitch,
            ..default()
        };
        assert_eq!(nose(&input(1.0, 0.0)), 0.0);
        assert_eq!(nose(&input(-1.0, 0.0)), 1.0);
        assert_eq!(nose(&input(1.0, -0.8)), -0.8);
        assert_eq!(nose(&input(0.0, 0.1)), 0.0);
    }
}
