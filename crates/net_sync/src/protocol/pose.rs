//! Where a car is, on the wire: 33 bytes, thirty times a second, for every car in the match.

use crate::wire::*;
use avian3d::prelude::{AngularVelocity, LinearVelocity, Position, Rotation};
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::InterpolationSampleContext;

/// How far the predicted car may be from where the server had it before it is put back, in units.
/// Well below what anybody sees, a good deal above what rounding does.
pub const POSITION_TOLERANCE: f32 = 0.25;
/// The same for its attitude, in radians.
pub const ROTATION_TOLERANCE: f32 = 0.03;
/// And for its speed, in units per second.
pub const VELOCITY_TOLERANCE: f32 = 3.0;
/// And for its spin, in radians per second.
pub const SPIN_TOLERANCE: f32 = 0.5;
/// And for its boost tank and its heat, as a share of the whole.
pub const TANK_TOLERANCE: f32 = 0.06;

/// Where a car is, how it moves, where its weapon points, and the two tanks that decide what the
/// driver can do next. Rounded to what the wire can hold. This is what a prediction is checked by.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct NetPose {
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub turret: Turret,
    /// [`VehicleState::boost`].
    pub boost: f32,
    /// [`VehicleState::heat`].
    pub heat: f32,
    pub overheated: bool,
    /// [`VehicleState::hop`].
    pub hop: f32,
    /// [`VehicleState::leap`].
    pub leap: Leap,
}

/// Twelve bits for each turret angle.
const TURRET_STEPS: f32 = 4096.0;
/// Seven bits for the heat; the eighth says whether the car is overheated.
const HEAT_STEPS: f32 = 127.0;
const OVERHEATED: u8 = 0x80;
/// Five bits for the ticks a held jump still pushes, then one each.
const LIFT: u8 = 0x1f;
const HELD: u8 = 0x20;
const SPENT: u8 = 0x40;
const FLYING: u8 = 0x80;
/// How far a car has turned over, in steps of this many radians.
const TURNED_STEP: f32 = 0.2;

impl NetPose {
    pub const BYTES: usize = 33;

    /// The pose of a body as both sides will compare it.
    pub fn of(
        position: &Position,
        rotation: &Rotation,
        velocity: &LinearVelocity,
        spin: &AngularVelocity,
        turret: &Turret,
        state: &VehicleState,
    ) -> Self {
        let exact = Self {
            position: position.0,
            rotation: rotation.0,
            velocity: velocity.0,
            spin: spin.0,
            turret: *turret,
            boost: state.boost,
            heat: state.heat,
            overheated: state.overheated,
            hop: state.hop,
            leap: state.leap,
        };
        let mut bytes = Vec::with_capacity(Self::BYTES);
        exact.encode(&mut Put(&mut bytes));
        Self::decode(&mut Take(&bytes)).unwrap_or(exact)
    }

    pub fn encode(&self, p: &mut Put) {
        p.position3(self.position);
        p.0.extend_from_slice(&pack_rotation_fine(self.rotation));
        p.scaled3(self.velocity, VELOCITY_STEP)
            .scaled3(self.spin, SPIN_STEP);
        let steps = |angle: f32| {
            let turns = if angle.is_finite() { angle } else { 0.0 } / std::f32::consts::TAU;
            (turns.rem_euclid(1.0) * TURRET_STEPS).round() as u32 & 0xfff
        };
        let both = steps(self.turret.yaw) | steps(self.turret.pitch) << 12;
        p.0.extend_from_slice(&both.to_le_bytes()[..3]);
        let heat = (pack_unit(self.heat) as f32 / 255.0 * HEAT_STEPS).round() as u8;
        p.unit(self.boost)
            .u8(heat | if self.overheated { OVERHEATED } else { 0 });
        let leap = &self.leap;
        let flag = |on: bool, bit: u8| if on { bit } else { 0 };
        let turned = |angle: f32| (angle / TURNED_STEP).round() as i8 as u8;
        p.u8(leap.lift.min(LIFT)
            | flag(leap.held, HELD)
            | flag(leap.spent, SPENT)
            | flag(leap.flying, FLYING))
            .u8((self.hop / TICK).round() as u8)
            .u8(leap.roll as u8)
            .u8(turned(leap.turned.x))
            .u8(turned(leap.turned.y));
    }

    pub fn decode(t: &mut Take) -> Result<Self, WireError> {
        let position = t.position3()?;
        let rotation = t.rotation_fine()?;
        let velocity = t.scaled3(VELOCITY_STEP)?;
        let spin = t.scaled3(SPIN_STEP)?;
        let both = u32::from_le_bytes([t.u8()?, t.u8()?, t.u8()?, 0]);
        let boost = t.unit()?;
        let heat = t.u8()?;
        let flags = t.u8()?;
        let hop = f32::from(t.u8()?) * TICK;
        let roll = t.u8()? as i8;
        let mut turned = || Ok(f32::from(t.u8()? as i8) * TURNED_STEP);
        let turned = Vec2::new(turned()?, turned()?);
        let angle = |steps: u32| {
            let a = steps as f32 / TURRET_STEPS * std::f32::consts::TAU;
            if a > std::f32::consts::PI {
                a - std::f32::consts::TAU
            } else {
                a
            }
        };
        Ok(Self {
            position,
            rotation,
            velocity,
            spin,
            turret: Turret {
                yaw: angle(both & 0xfff),
                pitch: angle(both >> 12),
            },
            boost,
            heat: f32::from(heat & !OVERHEATED) / HEAT_STEPS,
            overheated: heat & OVERHEATED != 0,
            hop,
            leap: Leap {
                held: flags & HELD != 0,
                spent: flags & SPENT != 0,
                flying: flags & FLYING != 0,
                lift: flags & LIFT,
                roll,
                turned,
            },
        })
    }

    /// Whether a prediction is off by more than anybody should have to live with.
    pub fn is_wrong(confirmed: &Self, predicted: &Self) -> bool {
        confirmed.position.distance(predicted.position) > POSITION_TOLERANCE
            || confirmed.rotation.angle_between(predicted.rotation) > ROTATION_TOLERANCE
            || confirmed.velocity.distance(predicted.velocity) > VELOCITY_TOLERANCE
            || confirmed.spin.distance(predicted.spin) > SPIN_TOLERANCE
            || (confirmed.boost - predicted.boost).abs() > TANK_TOLERANCE
            || (confirmed.heat - predicted.heat).abs() > TANK_TOLERANCE
            || confirmed.overheated != predicted.overheated
            || confirmed.leap.spent != predicted.leap.spent
    }

    /// A point between two samples on the curve that fits both speeds, so that a car seen thirty
    /// times a second still drives round bends instead of along their chords.
    pub fn blend(a: Self, b: Self, context: InterpolationSampleContext) -> Self {
        let t = context.t;
        // Put somewhere else, not driven there: no journey in between.
        if a.position.distance(b.position) > JUMP {
            return if t < 1.0 { a } else { b };
        }
        let position = match context.sample_delta_secs {
            Some(seconds) => hermite(
                a.position,
                a.velocity * seconds,
                b.position,
                b.velocity * seconds,
                t,
            ),
            None => a.position.lerp(b.position, t),
        };
        Self {
            position,
            rotation: a.rotation.slerp(b.rotation, t),
            velocity: a.velocity.lerp(b.velocity, t),
            spin: a.spin.lerp(b.spin, t),
            turret: blend_turret(a.turret, b.turret, t),
            boost: a.boost + (b.boost - a.boost) * t,
            heat: a.heat + (b.heat - a.heat) * t,
            overheated: a.overheated,
            hop: a.hop,
            leap: a.leap,
        }
    }
}

/// No car gets further than this between two samples by driving.
const JUMP: f32 = 40.0;

pub fn hermite(a: Vec3, va: Vec3, b: Vec3, vb: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0)
        + va * (t3 - 2.0 * t2 + t)
        + b * (3.0 * t2 - 2.0 * t3)
        + vb * (t3 - t2)
}

fn blend_turret(a: Turret, b: Turret, t: f32) -> Turret {
    let turn = |from: f32, to: f32| {
        let delta = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        from + delta * t
    };
    Turret {
        yaw: turn(a.yaw, b.yaw),
        pitch: turn(a.pitch, b.pitch),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose() -> NetPose {
        NetPose {
            position: Vec3::new(12.3, 4.5, -167.8),
            rotation: Quat::from_euler(EulerRot::YXZ, 2.0, 0.2, -0.1),
            velocity: Vec3::new(120.0, -3.0, 40.0),
            spin: Vec3::new(0.0, 2.0, 0.1),
            turret: Turret {
                yaw: -3.0,
                pitch: 0.25,
            },
            boost: 0.4,
            heat: 0.7,
            overheated: true,
            hop: 0.5,
            leap: Leap {
                held: true,
                spent: false,
                flying: true,
                lift: 9,
                roll: -13,
                turned: Vec2::new(4.2, -6.0),
            },
        }
    }

    fn rounded(p: &NetPose) -> NetPose {
        NetPose::of(
            &Position(p.position),
            &Rotation(p.rotation),
            &LinearVelocity(p.velocity),
            &AngularVelocity(p.spin),
            &p.turret,
            &VehicleState {
                boost: p.boost,
                heat: p.heat,
                overheated: p.overheated,
                ..default()
            },
        )
    }

    #[test]
    fn a_pose_is_small_and_close() {
        let exact = pose();
        let mut bytes = Vec::new();
        exact.encode(&mut Put(&mut bytes));
        assert_eq!(bytes.len(), NetPose::BYTES);
        let back = NetPose::decode(&mut Take(&bytes)).unwrap();
        assert!(back.position.distance(exact.position) < 0.015);
        assert!(back.velocity.distance(exact.velocity) < 0.06);
        assert!(back.spin.distance(exact.spin) < 0.004);
        assert!((back.turret.yaw - exact.turret.yaw).abs() < 0.002);
        assert!((back.turret.pitch - exact.turret.pitch).abs() < 0.002);
        assert!((back.hop - 0.5).abs() < TICK * 0.51);
        assert!(back.leap.turned.distance(pose().leap.turned) < 0.15);
        let turned = back.leap.turned;
        let sent = Leap {
            turned,
            ..pose().leap
        };
        assert_eq!(back.leap, sent);
        assert!((back.boost - 0.4).abs() < 0.01 && (back.heat - 0.7).abs() < 0.01);
        assert!(back.overheated);
        assert!(
            !NetPose::is_wrong(&back, &exact),
            "rounding alone is never an error"
        );
    }

    #[test]
    fn rounding_twice_changes_nothing() {
        // Both sides compare rounded poses, so the rounding must be stable.
        let once = rounded(&pose());
        let twice = rounded(&once);
        assert!(once.position == twice.position && once.velocity == twice.velocity);
        assert!(once.spin == twice.spin && once.turret == twice.turret);
        assert!(once.boost == twice.boost && once.heat == twice.heat);
        assert!(!NetPose::is_wrong(&once, &twice));
    }

    #[test]
    fn a_bend_is_a_bend_between_two_samples() {
        // A quarter of a circle, seen only at its ends.
        let radius = 20.0;
        let speed = 60.0;
        let at = |angle: f32| NetPose {
            position: Vec3::new(angle.sin(), 0.0, angle.cos()) * radius,
            velocity: Vec3::new(angle.cos(), 0.0, -angle.sin()) * speed,
            ..default()
        };
        let angle = 0.35;
        let seconds = angle * radius / speed;
        let context = InterpolationSampleContext::new(0.5, Some(seconds));
        let mid = NetPose::blend(at(0.0), at(angle), context);
        assert!(mid.position.distance(at(angle / 2.0).position) < 0.02);
        let far = NetPose {
            position: Vec3::X * 200.0,
            ..default()
        };
        let jump = NetPose::blend(at(0.0), far, context);
        assert_eq!(
            jump.position,
            at(0.0).position,
            "a respawn is not a journey"
        );
    }

    #[test]
    fn short_messages_are_errors_not_panics() {
        for len in 0..NetPose::BYTES {
            assert!(NetPose::decode(&mut Take(&[0xff; NetPose::BYTES][..len])).is_err());
        }
        assert!(NetPose::decode(&mut Take(&[0xff; NetPose::BYTES])).is_ok());
    }
}
