//! Turns what the driver wants into pushes on the car, once per tick.
//!
//! 1. [`find_ground`] looks where every wheel stands.
//! 2. [`Car`] works out motor, brakes, steering and helpers for one vehicle.
//! 3. [`solve::tick`] runs the car through the tick on its springs and tyres.
//! 4. The result goes to the physics engine, the opposite push to whatever carries the wheels.

use super::assist::{self, Motion};
use super::car::{Car, Pedals};
use super::engine::{self, Revs};
use super::footing::{Footing, Prey, Standing, Support, Surroundings, find_ground, find_walls};
use super::handling::Handling;
use super::solve::{self, Body, Leg, Rolling};
use super::suspension::{self, Probe};
use super::tools::Held;
use super::trample::Underfoot;
use super::{DriveInput, Simulated, Vehicle, VehicleState, WheelState, Wheels, hull};
use crate::combat::{FLAT_FROM, Status};
use crate::fx::FxCue;
use crate::schedule::SimRole;
use crate::shells::{DriveKind, MAX_WHEELS, WheelSpec};
use crate::stats::VehicleStats;
use crate::surface::GroundSurface;
use crate::units::{GRAVITY, TICK};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Seconds to full sideways speed on roller wheels and on air.
const STRAFE_TIME: [f32; 2] = [0.28, 0.55];
/// The wheels follow the stick quickly up to this much steering, which is what corrections need, and at this
/// share of the pace from there to full lock. It makes a key as good as a stick.
const CORRECTION: f32 = 0.5;
const FULL_LOCK: f32 = 0.4;
/// How long tyres skate after they rolled over something that rolls itself, and from which speed on.
const SKATING_TIME: f32 = 0.32;
const SKATING_SPEED: f32 = 14.0;
/// Slower than this, units/s, nobody calls it a slide.
const SLIDING_SPEED: f32 = 5.0;
/// A wheel without ground sinks this fast, units/s.
const SINKING: f32 = 10.0;
/// A jammed wheel goes this much past its travel into the wheel arch.
const JAMMED: f32 = 1.15;
/// Hardest push of a wheel on something loose and on a car, in multiples of its own weight.
const MAX_PRESS_PROP: f32 = 60.0;
const MAX_PRESS_CAR: f32 = 5.0;
/// A landing counts from this time in the air and this downward speed.
const LANDING_AIR: f32 = 0.22;
const LANDING_SPEED: f32 = 9.0;

type Drivable<'a> = (
    Entity,
    &'a Vehicle,
    &'a VehicleStats,
    &'a DriveInput,
    &'a Status,
    &'a mut VehicleState,
    &'a mut Wheels,
    Forces,
);

/// Speeds between which a powerslide becomes possible, units/s.
const SLIDE_SPEED: [f32; 2] = [10.0, 22.0];

fn follow(now: f32, wanted: f32, step: f32) -> f32 {
    now + (wanted - now).clamp(-step, step)
}

/// Moves every simulated vehicle, see the top of this file.
pub fn drive(
    around: Surroundings,
    collisions: Collisions,
    role: Res<SimRole>,
    held: Res<Held>,
    mut bodies: ParamSet<(
        (
            Query<Standing, With<Simulated>>,
            Query<Prey>,
            Query<Support>,
        ),
        Query<Drivable, With<Simulated>>,
        Query<(Forces, &ComputedMass, &RigidBody)>,
    )>,
    mut footings: Local<Vec<Footing>>,
    mut reactions: Local<Vec<Reaction>>,
    mut underfoot: ResMut<Underfoot>,
    mut fx: MessageWriter<FxCue>,
) {
    {
        let (vehicles, everybody, supports) = bodies.p0();
        find_ground(&around, &vehicles, &everybody, &supports, &mut footings);
        find_walls(&collisions, &supports, &mut footings);
    }
    reactions.clear();
    for (entity, vehicle, stats, input, status, mut state, mut wheels, mut forces) in
        &mut bodies.p1()
    {
        let Some(footing) = footings.iter().find(|f| f.entity == entity) else {
            continue;
        };
        let spec = vehicle.spec();
        let hand = Handling::of(spec.class);
        let rotation = forces.rotation();
        let up = rotation * Vec3::Y;
        let forward = rotation * Vec3::NEG_Z;
        let velocity = forces.linear_velocity();
        let spin = forces.angular_velocity();
        // Nothing works after a short circuit or under the tracks of a tank.
        let dead = status.emp > 0.0 || status.squash >= FLAT_FROM;
        let count = spec.wheels.len();
        let grounded = footing.probes.iter().flatten().count() as u8;
        let share = velocity.length() / stats.top_speed;
        let held = held.of(entity);
        let press = if held.is_some() {
            1.0
        } else {
            assist::press(hand, f32::from(grounded) / count as f32, share)
        };
        let gravity = GRAVITY * stats.weight * press;
        state.skate = if footing.rollers && velocity.length() > SKATING_SPEED {
            SKATING_TIME
        } else {
            (state.skate - TICK).max(0.0)
        };
        // Only somebody who is already rolling and stays on the gas can throw the tail out.
        let slide = if stats.drive == DriveKind::Wheeled && !dead && input.throttle > 0.1 {
            let pace = assist::fade(velocity.dot(forward), SLIDE_SPEED);
            input.strafe.clamp(-1.0, 1.0) * pace * f32::from(u8::from(grounded >= 2))
        } else {
            0.0
        };
        let mut car = Car {
            spec,
            hand,
            stats,
            status,
            input,
            footing,
            springs: suspension::springs(spec, stats.mass, gravity, hand.damping),
            rotation,
            middle: forces.position() + rotation * spec.center_of_mass,
            velocity,
            spin,
            up,
            forward,
            motion: Motion {
                speed: velocity.dot(forward),
                side: velocity.dot(rotation * Vec3::X),
                yaw: spin.dot(up),
                hold: 0.0,
            },
            grounded,
            gravity,
            throttle: if dead {
                0.0
            } else {
                input.throttle.clamp(-1.0, 1.0)
            },
            handbrake: input.handbrake && !dead || slide != 0.0,
            slide,
            skating: state.skate > 0.0,
            held,
        };
        car.motion.hold =
            (0..count).map(|i| car.friction(i).y).sum::<f32>() / count as f32 * gravity;

        // Stick and pedals reach the wheels with a little delay.
        let stick = input.steer.clamp(-1.0, 1.0);
        let easing = stick.abs() < state.steer.abs() || stick * state.steer < 0.0;
        let patience = if easing || car.handbrake || state.steer.abs() < CORRECTION {
            1.0
        } else {
            FULL_LOCK
        };
        state.steer = follow(
            state.steer,
            stick,
            hand.steer_rate[usize::from(easing)] * stats.quick * patience * TICK,
        );
        let pedals = car.pedals();
        let asked = if pedals == Pedals::Drive {
            car.throttle
        } else {
            0.0
        };
        let lag = (TICK / stats.throttle_lag.max(TICK)).min(1.0);
        state.drive += (asked - state.drive) * if asked == 0.0 { 1.0 } else { lag };
        let sideways = matches!(stats.drive, DriveKind::Mecanum | DriveKind::Hover) && !dead;
        let strafe = if sideways {
            input.strafe.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let time = STRAFE_TIME[usize::from(stats.drive == DriveKind::Hover)];
        state.strafe = follow(state.strafe, strafe, TICK / time);
        // In a powerslide the front wheels look where the car goes, not where the nose points.
        let turned = if slide != 0.0 {
            0.25 * slide
        } else {
            state.steer
        };
        for (index, wheel) in wheels.each.iter_mut().enumerate().take(count) {
            wheel.steer = car.wheel_angle(turned, index);
        }

        let mut legs = car.legs(&state, &wheels, pedals);
        let outside = car.outside(&state, &mut legs);
        let mut rolling = [Rolling::default(); MAX_WHEELS];
        for (index, roll) in rolling.iter_mut().enumerate().take(count) {
            let wheel = &spec.wheels[index];
            let height = match &footing.probes[index] {
                Some(probe) => probe.compression,
                None => (wheels.each[index].compression - SINKING * TICK).max(-wheel.droop()),
            };
            *roll = Rolling {
                compression: height,
                rim: wheels.each[index].spin_speed * wheel.radius,
                bite: wheels.each[index].bite,
                ..default()
            };
        }
        let inertia = hull::inertia(spec, stats.mass);
        let turn = Mat3::from_quat(rotation);
        let body = Body {
            mass: stats.mass,
            inverse_inertia: turn * Mat3::from_diagonal(inertia.recip()) * turn.transpose(),
            velocity,
            spin,
        };
        let push = solve::tick(&body, &legs[..count], &mut rolling[..count], &outside);
        if !(push.force.is_finite() && push.torque.is_finite()) {
            // Never hand rubbish to the physics engine; the next tick starts from fresh rays.
            *wheels = Wheels::default();
            continue;
        }
        forces.apply_force(push.force);
        forces.apply_torque(push.torque);

        for index in 0..count {
            let probe = footing.probes[index].as_ref();
            write_wheel(
                &mut wheels.each[index],
                &spec.wheels[index],
                &legs[index],
                &rolling[index],
                probe,
                footing.surface[index],
            );
            if let Some(probe) = probe {
                reactions.push(Reaction {
                    by: entity,
                    on: probe.entity,
                    force: -rolling[index].reaction,
                    point: probe.point,
                });
            }
        }
        write_state(&mut state, &car, &legs[..count], &wheels, status);
        if grounded == 0 {
            state.air_time += TICK;
        } else {
            let drop = -velocity.y;
            if state.air_time > LANDING_AIR && drop > LANDING_SPEED && *role == SimRole::Authority {
                fx.write(FxCue::Landed {
                    slot: vehicle.slot,
                    point: forces.position(),
                    speed: drop,
                });
            }
            state.air_time = 0.0;
        }
    }

    let mut grounds = bodies.p2();
    for reaction in reactions.drain(..) {
        let Ok((mut ground, mass, body)) = grounds.get_mut(reaction.on) else {
            continue;
        };
        if !body.is_dynamic() {
            continue;
        }
        let car = around
            .surfaces
            .get(reaction.on)
            .is_ok_and(|(_, _, car)| car.is_some());
        if car {
            let press = -reaction.force.y;
            underfoot.press(reaction.by, reaction.on, press.max(0.0), reaction.point);
        }
        let most = mass.value() * GRAVITY * if car { MAX_PRESS_CAR } else { MAX_PRESS_PROP };
        ground.apply_force_at_point(reaction.force.clamp_length_max(most), reaction.point);
    }
}

/// The push of a wheel on whatever it stands on.
#[derive(Clone, Copy, Debug)]
pub struct Reaction {
    by: Entity,
    on: Entity,
    force: Vec3,
    point: Vec3,
}

fn write_wheel(
    now: &mut WheelState,
    wheel: &WheelSpec,
    leg: &Leg,
    roll: &Rolling,
    probe: Option<&Probe>,
    surface: GroundSurface,
) {
    now.bite = roll.bite;
    now.compression = roll
        .compression
        .clamp(-wheel.droop(), wheel.travel * JAMMED);
    now.contact = probe.is_some();
    now.load = roll.load / leg.spring.preload.max(1e-3);
    if let Some(probe) = probe {
        now.point = probe.point;
        now.normal = probe.normal;
        now.surface = surface;
        // Rolling uses up to a bite of 1; from there on the tyre leaves marks.
        let bite = roll.bite.length();
        now.slip = if roll.load > 0.0 {
            ((bite - 0.9) / 1.4).clamp(0.0, 1.0)
        } else {
            0.0
        };
    } else {
        now.slip = 0.0;
    }
    if wheel.radius > 0.0 {
        now.spin_speed = roll.rim / wheel.radius;
        now.spin = (now.spin + now.spin_speed * TICK).rem_euclid(TAU);
    } else {
        now.spin_speed = 0.0;
    }
}

fn write_state(
    state: &mut VehicleState,
    car: &Car,
    legs: &[Leg],
    wheels: &Wheels,
    status: &Status,
) {
    let count = car.spec.wheels.len();
    let each = &wheels.each[..count];
    state.grounded = car.grounded;
    state.speed = car.motion.speed;
    state.drift = if car.motion.planar() > SLIDING_SPEED && car.grounded > 0 {
        car.motion.slide()
    } else {
        0.0
    };
    let (slid, carried) = each
        .iter()
        .fold((0.0, 0.0), |(s, c), w| (s + w.slip * w.load, c + w.load));
    state.skid = if carried > 0.01 { slid / carried } else { 0.0 };

    // The motor hears its driven wheels, not the car.
    let mut rim = 0.0;
    let mut pushed = 0.0;
    for (wheel, leg) in car
        .spec
        .wheels
        .iter()
        .zip(legs)
        .enumerate()
        .map(|(i, (w, l))| ((w.drive, each[i].spin_speed * w.radius), l))
    {
        rim += wheel.0 * wheel.1;
        pushed += leg.motor.abs();
    }
    if car.spec.drive == DriveKind::Hover {
        rim = car
            .motion
            .planar()
            .max(car.throttle.abs() * car.stats.top_speed * 0.6);
        pushed = car.throttle.abs() * car.stats.drive_force * 0.6;
    }
    let working = (pushed / (car.stats.drive_force * 0.75)).clamp(0.0, 1.0);
    let load = if state.boosting {
        1.0
    } else {
        working.max(state.drive.abs() * 0.35)
    };
    state.load += (load - state.load) * 0.3;
    let last = Revs {
        rpm: state.rpm,
        gear: state.gear,
        shift: state.shift,
    };
    let next = if status.emp > 0.0 {
        Revs {
            rpm: state.rpm * 0.9,
            gear: 1,
            shift: 0.0,
        }
    } else {
        engine::turn_over(
            car.stats,
            car.hand.gearbox,
            rim,
            state.drive,
            state.load,
            last,
        )
    };
    (state.rpm, state.gear, state.shift) = (next.rpm, next.gear, next.shift);
}
