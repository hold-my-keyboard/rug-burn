//! One tick of a car on its springs and tyres.
//!
//! Tyres and bump stops are far too stiff for one step per tick, so this runs the car through the
//! tick in small steps of its own and hands the physics engine the average push. Everything in here
//! is plain numbers: no world, no queries, the same inputs always give the same result.

use super::suspension::Spring;
use super::tyre::{TyreShape, peak_push};
use crate::units::TICK;
use bevy::prelude::*;

/// Small steps per tick.
const STEPS: usize = 8;
const DT: f32 = TICK / STEPS as f32;
/// Damping of a tyre that hardly rolls, in 1/s, and the rolling speed at which it is gone. Without
/// it a car that stops would wobble on its rubber.
const SWAY_DAMPING: f32 = 45.0;
const SWAY_SPEED: f32 = 6.0;
/// How quickly a corner reaches its hoisting speed, 1/s, and the hardest pull as an acceleration of
/// the weight it carries.
const HOIST_GAIN: f32 = 50.0;
const HOIST_LIMIT: f32 = 560.0;

/// The rigid body at the start of the tick.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub mass: f32,
    /// World space.
    pub inverse_inertia: Mat3,
    /// Of the centre of mass.
    pub velocity: Vec3,
    pub spin: Vec3,
}

/// What stays the same about one wheel during the tick. Forces are in mass x units/s².
#[derive(Clone, Copy, Debug, Default)]
pub struct Leg {
    pub contact: bool,
    /// From the centre of mass to where the wheel touches the ground.
    pub arm: Vec3,
    /// Where pushes along and across the wheel act on the body.
    pub drive_arm: Vec3,
    pub corner_arm: Vec3,
    /// Point whose sideways speed the tyre feels. Differs from `arm` for tracks, which would
    /// otherwise scrub against every turn.
    pub slide_arm: Vec3,
    pub up: Vec3,
    pub normal: Vec3,
    pub along: Vec3,
    /// To the right of the wheel.
    pub across: Vec3,
    /// Velocity of whatever the wheel stands on.
    pub ground: Vec3,
    pub spring: Spring,
    /// Anti-roll bar to the wheel `partner`.
    pub bar: f32,
    pub partner: usize,
    /// Friction along (x) and across (y) the wheel, and how it grows with load.
    pub friction: Vec2,
    pub load_exponent: f32,
    pub tyre: TyreShape,
    /// Rolling resistance.
    pub resist: f32,
    /// Wheels with the same number turn together: the rollers of a track, a locked axle.
    pub belt: usize,
    /// Weight of the spinning parts as felt at the rim.
    pub rim_mass: f32,
    pub motor: f32,
    pub brake: f32,
    /// Nothing turns: the shell floats, and only a brake holds it along the way.
    pub floats: bool,
    /// Sideways speed the rollers of a roller wheel ask for.
    pub side_speed: f32,
    /// Upward speed this corner needs to get over a step in front of it, 0 = none, and the wheel
    /// centre from the centre of mass.
    pub hoist: f32,
    pub hub: Vec3,
}

/// What changes about one wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolling {
    pub compression: f32,
    /// Speed of the rim along the wheel, units/s.
    pub rim: f32,
    pub bite: Vec2,
    /// Average push of the ground during the tick: along the contact normal, and in total.
    pub load: f32,
    pub reaction: Vec3,
}

/// Pushes from outside the wheels, constant during the tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Outside {
    pub force: Vec3,
    pub torque: Vec3,
    pub gravity: Vec3,
    /// The way the car goes over the ground, unit length or zero.
    pub path: Vec3,
    /// Share of the speed lost to sideways sliding that is given back. A real car drifts to a halt;
    /// this one keeps its speed as long as the driver stays on the throttle.
    pub glide: f32,
    /// How much of the turning that the tyres cause around this axis is taken out, along it and at most of
    /// length 1. With all of it gone the car turns the way `torque` says and in no other.
    pub steady: Vec3,
}

/// Average force and torque around the centre of mass for this tick, without gravity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub force: Vec3,
    pub torque: Vec3,
}

/// Runs the car through one tick. `wheels` holds the state of each leg and is updated.
pub fn tick(body: &Body, legs: &[Leg], wheels: &mut [Rolling], outside: &Outside) -> Push {
    let mut velocity = body.velocity;
    let mut spin = body.spin;
    let mut total = Push::default();
    let share = 1.0 / STEPS as f32;
    for wheel in wheels.iter_mut() {
        wheel.load = 0.0;
        wheel.reaction = Vec3::ZERO;
    }
    for _ in 0..STEPS {
        let mut step = Push {
            force: outside.force,
            torque: outside.torque,
        };
        // All springs move first, so that a roll bar sees both of its wheels at the same moment.
        let mut rates = [0.0f32; crate::shells::MAX_WHEELS];
        for ((leg, wheel), rate) in legs.iter().zip(wheels.iter_mut()).zip(&mut rates) {
            if leg.contact {
                let speed = velocity + spin.cross(leg.arm) - leg.ground;
                *rate = -speed.dot(leg.normal) / leg.up.dot(leg.normal).max(0.4);
                wheel.compression += *rate * DT;
            }
        }
        // Sum of pushes and resistance to change per belt.
        let mut belts = [(0.0f32, 0.0f32, 0.0f32); crate::shells::MAX_WHEELS];
        for index in 0..legs.len() {
            let leg = &legs[index];
            let partner = wheels[leg.partner].compression;
            let wheel = &mut wheels[index];
            let belt = &mut belts[leg.belt];
            belt.0 += leg.motor;
            belt.1 += leg.brake;
            belt.2 += leg.rim_mass;
            if leg.hoist > 0.0 {
                let rising = (velocity + spin.cross(leg.hub)).dot(leg.up);
                // The weight comes on top, or a car that is pressed down hard would rise too slowly.
                let weight = leg.spring.preload / leg.spring.carried;
                let pull = ((leg.hoist - rising) * HOIST_GAIN + weight).clamp(0.0, HOIST_LIMIT);
                let force = leg.up * pull * leg.spring.carried;
                step.force += force;
                step.torque += leg.hub.cross(force);
            }
            if !leg.contact {
                wheel.bite = Vec2::ZERO;
                continue;
            }
            let speed = velocity + spin.cross(leg.arm) - leg.ground;
            let bar = leg.bar * (wheel.compression - partner);
            let load = leg.spring.push(wheel.compression, rates[index], bar, DT);

            let roll = speed.dot(leg.along);
            let side = (velocity + spin.cross(leg.slide_arm) - leg.ground).dot(leg.across);
            if leg.floats {
                wheel.rim = if leg.brake > 0.0 { 0.0 } else { roll };
            }
            let slide = Vec2::new(wheel.rim - roll, leg.side_speed - side);
            wheel.bite = leg.tyre.drag(wheel.bite, slide, roll, DT);
            let rated = leg.spring.preload;
            let peak = leg.friction * peak_push(1.0, load, rated, leg.load_exponent);
            // Damping of the rubber, only when it hardly rolls.
            let sway = SWAY_DAMPING * leg.spring.carried * (1.0 - roll.abs() / SWAY_SPEED).max(0.0);
            let limit = peak.max(Vec2::splat(1e-3));
            let tyre =
                (leg.tyre.push(wheel.bite) + slide * sway / limit).clamp_length_max(1.0) * peak;

            // The tyre pushes back on the rim. Part of the answer to a faster rim comes within this
            // very step, which keeps light wheels from trembling.
            let answer = 2.0 * peak.x * DT / (leg.tyre.peak_ratio * leg.tyre.relax) + sway;
            belt.0 -= tyre.x;
            belt.2 += DT * answer;

            let resist = leg.resist.min(roll.abs() * leg.spring.carried / DT);
            let along = tyre.x - resist * roll.signum();
            let forces = [
                (leg.normal * load, leg.arm),
                (leg.along * along, leg.drive_arm),
                (leg.across * tyre.y, leg.corner_arm),
            ];
            let mut reaction = Vec3::ZERO;
            for (force, arm) in forces {
                reaction += force;
                step.torque += arm.cross(force);
            }
            let scrub = (leg.across * tyre.y).dot(outside.path).min(0.0);
            step.force += reaction - outside.path * (scrub * outside.glide);
            wheel.load += load * share;
            wheel.reaction += reaction * share;
        }
        let turning = (step.torque - outside.torque).dot(outside.steady);
        step.torque -= outside.steady.normalize_or_zero() * turning;
        for (leg, wheel) in legs.iter().zip(wheels.iter_mut()) {
            let (push, brake, mass) = belts[leg.belt];
            if leg.floats || mass <= 0.0 {
                continue;
            }
            let rim = wheel.rim + DT * push / mass;
            wheel.rim = rim.signum() * (rim.abs() - DT * brake / mass).max(0.0);
        }
        velocity += (step.force / body.mass + outside.gravity) * DT;
        spin += body.inverse_inertia * step.torque * DT;
        total.force += step.force * share;
        total.torque += step.torque * share;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::GRAVITY;

    const MASS: f32 = 40.0;
    const OUTSIDE: Outside = Outside {
        force: Vec3::ZERO,
        torque: Vec3::ZERO,
        gravity: Vec3::new(0.0, -GRAVITY, 0.0),
        path: Vec3::ZERO,
        glide: 0.0,
        steady: Vec3::ZERO,
    };

    /// Four wheels on a plane with this normal, all pointing along `-Z` of the car.
    fn car(turn: Quat) -> (Body, [Leg; 4], [Rolling; 4]) {
        let [right, up, ahead] = [Vec3::X, Vec3::Y, Vec3::NEG_Z].map(|a| turn * a);
        let carried = MASS / 4.0;
        let spring = Spring {
            stiffness: carried * 400.0,
            bump: carried * 16.0,
            rebound: carried * 24.0,
            preload: carried * GRAVITY,
            travel: 0.4,
            carried,
        };
        let legs = std::array::from_fn(|i| {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let end = if i < 2 { 2.0 } else { -2.0 };
            let arm = right * side + ahead * end - up * 0.6;
            Leg {
                contact: true,
                arm,
                drive_arm: arm,
                corner_arm: arm,
                slide_arm: arm,
                up,
                normal: up,
                along: ahead,
                across: right,
                spring,
                partner: i ^ 1,
                bar: spring.stiffness * 0.3,
                friction: Vec2::splat(2.0),
                load_exponent: 0.9,
                tyre: TyreShape {
                    peak_ratio: 0.12,
                    peak_slope: 0.16,
                    slide: 0.85,
                    fall: 1.0,
                    relax: 0.5,
                },
                belt: i,
                rim_mass: carried * 0.1,
                ..default()
            }
        });
        let body = Body {
            mass: MASS,
            inverse_inertia: Mat3::from_diagonal(Vec3::new(60.0, 80.0, 25.0).recip()),
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
        };
        (body, legs, [Rolling::default(); 4])
    }

    /// Runs the car on for some ticks without turning it. Returns how far it went.
    fn drive(body: &mut Body, legs: &[Leg], wheels: &mut [Rolling], ticks: usize) -> Vec3 {
        let mut way = Vec3::ZERO;
        for _ in 0..ticks {
            let push = tick(body, legs, wheels, &OUTSIDE);
            body.velocity += (push.force / MASS + OUTSIDE.gravity) * TICK;
            way += body.velocity * TICK;
        }
        way
    }

    #[test]
    fn a_car_at_rest_is_held_up_and_nothing_else() {
        let (body, legs, mut wheels) = car(Quat::IDENTITY);
        let push = tick(&body, &legs, &mut wheels, &OUTSIDE);
        assert!(
            push.force.abs_diff_eq(Vec3::Y * MASS * GRAVITY, 0.5),
            "{push:?}"
        );
        assert!(push.torque.length() < 0.5, "{push:?}");
        assert!(
            wheels
                .iter()
                .all(|w| w.rim == 0.0 && w.bite.length() < 1e-4)
        );
    }

    #[test]
    fn brakes_hold_a_car_on_a_slope_without_creeping() {
        for axis in [Vec3::X, Vec3::Z] {
            let (mut body, mut legs, mut wheels) = car(Quat::from_axis_angle(axis, 0.3));
            for leg in &mut legs {
                leg.brake = 1e5;
            }
            drive(&mut body, &legs, &mut wheels, 60);
            let crept = drive(&mut body, &legs, &mut wheels, 300);
            assert!(crept.length() < 0.01, "{axis}: {crept}");
        }
    }

    #[test]
    fn the_motor_drives_and_the_friction_circle_limits() {
        let (mut body, mut legs, mut wheels) = car(Quat::IDENTITY);
        for leg in &mut legs {
            leg.motor = 30.0 * leg.spring.carried;
        }
        drive(&mut body, &legs, &mut wheels, 60);
        assert!((body.velocity.z + 28.0).abs() < 2.5, "{}", body.velocity);
        for leg in &mut legs {
            leg.motor = 1000.0 * leg.spring.carried;
        }
        let before = body.velocity.z;
        drive(&mut body, &legs, &mut wheels, 30);
        let gain = (before - body.velocity.z) / 0.5;
        assert!(gain < 2.0 * GRAVITY && gain > 1.6 * GRAVITY, "{gain}");
        assert!(wheels[0].rim > -body.velocity.z * 2.0, "the wheels spin");
    }

    #[test]
    fn wheels_on_one_belt_turn_together() {
        let (mut body, mut legs, mut wheels) = car(Quat::IDENTITY);
        for (index, leg) in legs.iter_mut().enumerate() {
            leg.belt = index % 2;
            leg.motor = if index == 0 { 400.0 } else { 0.0 };
            leg.contact = index != 2;
        }
        drive(&mut body, &legs, &mut wheels, 20);
        assert_eq!(wheels[0].rim, wheels[2].rim);
        assert_ne!(wheels[0].rim, wheels[1].rim);
    }

    #[test]
    fn glide_gives_back_what_a_slide_costs() {
        let slide = |glide| {
            let (mut body, legs, mut wheels) = car(Quat::IDENTITY);
            body.velocity = Vec3::new(30.0, 0.0, -40.0);
            for wheel in &mut wheels {
                wheel.rim = 40.0;
            }
            let outside = Outside {
                path: body.velocity.normalize(),
                glide,
                ..OUTSIDE
            };
            let push = tick(&body, &legs, &mut wheels, &outside);
            push.force.dot(outside.path)
        };
        assert!(slide(0.0) < -500.0);
        assert!(slide(0.8) > slide(0.0) * 0.4);
    }

    #[test]
    fn a_steady_car_is_not_turned_by_its_tyres() {
        let turned = |steady| {
            let (mut body, mut legs, mut wheels) = car(Quat::IDENTITY);
            body.velocity = Vec3::new(20.0, 0.0, -30.0);
            // Hardly any hold at the rear.
            for leg in &mut legs[2..] {
                leg.friction.y *= 0.2;
            }
            let outside = Outside { steady, ..OUTSIDE };
            tick(&body, &legs, &mut wheels, &outside).torque.y
        };
        assert!(turned(Vec3::ZERO).abs() > 100.0);
        assert!(turned(Vec3::Y).abs() < 1.0);
    }

    #[test]
    fn a_hoisted_corner_rises_without_ground() {
        let (body, mut legs, mut wheels) = car(Quat::IDENTITY);
        for leg in &mut legs {
            leg.contact = false;
        }
        legs[0].hoist = 10.0;
        legs[0].hub = Vec3::new(-1.0, 0.0, -2.0);
        let push = tick(&body, &legs, &mut wheels, &OUTSIDE);
        assert!(push.force.y > 0.0 && push.torque.x > 0.0, "{push:?}");
    }
}
