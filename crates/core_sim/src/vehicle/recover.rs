//! Boost, heat, hops, and getting back on the wheels.

use super::handling::Handling;
use super::{DriveInput, Simulated, Vehicle, VehicleState, Wheels};
use crate::combat::Status;
use crate::shells::ShellSpec;
use crate::stats::VehicleStats;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::math::ops;
use bevy::prelude::*;

/// Boost needs this much in the tank to start; once started it runs until released or dry.
const BOOST_START: f32 = 0.08;
/// Heat per second of boosting, and the level at which an overheated car works again.
const BOOST_HEAT: f32 = 0.10;
const COOLED_DOWN: f32 = 0.45;

/// Leaning more than this (cosine to the vertical) is lying on the side.
const LYING: f32 = 0.45;
/// Slower than this, units/s.
const LYING_SPEED: f32 = 16.0;
/// Seconds on the side until the car jumps up by itself, and until the flip key works.
const AUTO_FLIP: f32 = 1.3;
const KEY_FLIP: f32 = 0.2;
/// The flip key also frees a car that is stuck on its wheels, below this speed.
const STUCK_SPEED: f32 = 9.0;
/// The jump of a flip: upward speed, seconds in the air, and how hard it turns, 1/s².
const FLIP_JUMP: f32 = 27.0;
const FLIP_SECONDS: f32 = 0.95;
const FLIP_TURN: f32 = 95.0;
const FLIP_DAMPING: f32 = 15.0;
/// A car that hangs over an edge jumps towards the wheels that still stand: speed per unit between
/// the middle of the car and the middle of those wheels, 1/s. The jump lasts about a second, so it
/// lands a little further in than where they stood.
const FLIP_BACK: f32 = 1.5;
/// Seconds between two flips.
const FLIP_REST: f32 = 0.7;
/// Height the car is set down from when even a flip did not help.
const RESET_LIFT: f32 = 2.0;
/// Turn in rad/s² per second on the side that rolls a car back by itself.
const ROLL_BACK: f32 = 55.0;

/// Seconds between two hops.
const HOP_REST: f32 = 1.1;

pub fn tick_boost_and_heat(
    mut vehicles: Query<(&DriveInput, &VehicleStats, &Status, &mut VehicleState), With<Simulated>>,
) {
    for (input, stats, status, mut state) in &mut vehicles {
        let wants = input.boost && !state.overheated && status.emp <= 0.0;
        let enough = if state.boosting { 0.0 } else { BOOST_START };
        state.boosting = wants && state.boost > enough;
        let tank = if state.boosting {
            state.boost - TICK / stats.boost_seconds
        } else {
            state.boost + TICK / stats.boost_refill
        };
        state.boost = tank.clamp(0.0, 1.0);

        let mut heat = state.heat + stats.engine_heat * input.throttle.abs().min(1.0) * TICK;
        if state.boosting {
            heat += BOOST_HEAT * TICK;
        }
        state.heat = (heat - stats.cooling * TICK).clamp(0.0, 1.0);
        if state.heat >= 1.0 {
            state.overheated = true;
        } else if state.heat < COOLED_DOWN {
            state.overheated = false;
        }
    }
}

/// Light shells jump on the class action.
pub fn hop(
    mut vehicles: Query<
        (&Vehicle, &DriveInput, &Status, &mut VehicleState, Forces),
        With<Simulated>,
    >,
) {
    for (vehicle, input, status, mut state, mut forces) in &mut vehicles {
        state.hop = (state.hop - TICK).max(0.0);
        let jump = Handling::of(vehicle.shell.class()).hop;
        let ready = state.hop <= 0.0 && state.grounded >= 2 && state.flip <= 0.0;
        if jump <= 0.0 || !input.action || !ready || status.glued > 0.0 {
            continue;
        }
        state.hop = HOP_REST;
        let up = (forces.rotation() * Vec3::Y).lerp(Vec3::Y, 0.5);
        *forces.linear_velocity_mut() += up * jump;
    }
}

type Fallen<'a> = (
    &'a Vehicle,
    &'a DriveInput,
    &'a Wheels,
    &'a mut VehicleState,
    &'a mut Position,
    &'a mut Rotation,
    &'a mut LinearVelocity,
    &'a mut AngularVelocity,
);

/// Puts a vehicle that lies on its roof or side back on its wheels: first it is nudged, then it
/// jumps and turns over in the air, and if it is wedged it is set down upright. A car that hangs
/// with some wheels over an edge jumps back to where the others stand.
pub fn self_right(mut vehicles: Query<Fallen, With<Simulated>>) {
    for (vehicle, input, wheels, mut state, mut position, mut rotation, mut velocity, mut spin) in
        &mut vehicles
    {
        let up = rotation.0 * Vec3::Y;
        let speed = velocity.length();
        // Wheels that touch a wall or a table leg do not count: the car is still on its side.
        let lying = up.y < LYING && speed < LYING_SPEED;
        if state.flip > 0.0 {
            state.flip -= TICK;
            if state.flip <= FLIP_REST {
                // The jump is over. Whoever still lies on the roof is wedged in somewhere.
                if state.flip + TICK > FLIP_REST && lying {
                    let forward = rotation.0 * Vec3::NEG_Z;
                    let yaw = ops::atan2(-forward.x, -forward.z);
                    rotation.0 = Quat::from_rotation_y(yaw);
                    position.0.y += RESET_LIFT;
                    velocity.0 = Vec3::ZERO;
                    spin.0 = Vec3::ZERO;
                    state.stuck_time = 0.0;
                }
                state.flip = state.flip.max(0.0);
                continue;
            }
            let turn = upright(rotation.0) * FLIP_TURN - spin.0 * FLIP_DAMPING;
            spin.0 += turn * TICK;
            continue;
        }
        if lying {
            state.stuck_time += TICK;
            let nudge = upright(rotation.0) * ROLL_BACK * state.stuck_time.min(1.0);
            let turn = nudge - spin.0 * 2.0;
            spin.0 += turn * TICK;
        } else {
            state.stuck_time = 0.0;
        }
        let ready = if lying {
            state.stuck_time > KEY_FLIP
        } else {
            speed < STUCK_SPEED
        };
        if (input.flip && ready) || state.stuck_time > AUTO_FLIP {
            state.flip = FLIP_SECONDS + FLIP_REST;
            state.stuck_time = 0.0;
            let back = if lying {
                Vec3::ZERO
            } else {
                rotation.0 * to_firm_ground(vehicle.spec(), wheels) * FLIP_BACK
            };
            velocity.0 = velocity.0 * 0.5 + back.with_y(0.0) + Vec3::Y * FLIP_JUMP;
        }
    }
}

/// From the middle of all wheels to the middle of those that touch the ground, in the space of the
/// car. Zero while all of them stand, and in the air.
fn to_firm_ground(spec: &ShellSpec, wheels: &Wheels) -> Vec3 {
    let middle = |standing: bool| {
        let (sum, count) = spec
            .wheels
            .iter()
            .zip(&wheels.each)
            .filter(|(_, now)| now.contact || !standing)
            .fold((Vec3::ZERO, 0.0f32), |(sum, n), (w, _)| {
                (sum + w.pos, n + 1.0)
            });
        (count > 0.0).then(|| sum / count)
    };
    match (middle(true), middle(false)) {
        (Some(standing), Some(all)) => standing - all,
        _ => Vec3::ZERO,
    }
}

/// Rotation axis times angle that brings the car upright, the short way, keeping its heading.
fn upright(rotation: Quat) -> Vec3 {
    let up = rotation * Vec3::Y;
    let axis = up.cross(Vec3::Y);
    let sine = axis.length();
    let angle = ops::atan2(sine, up.y);
    if sine > 0.05 {
        axis / sine * angle
    } else if up.y < 0.0 {
        rotation * Vec3::NEG_Z * angle
    } else {
        axis
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    #[test]
    fn a_car_that_hangs_over_an_edge_knows_where_its_ground_is() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let mut wheels = Wheels::default();
            assert_eq!(to_firm_ground(spec, &wheels), Vec3::ZERO, "in the air");
            // The right side hangs over the edge.
            for (now, wheel) in wheels.each.iter_mut().zip(spec.wheels) {
                now.contact = wheel.pos.x < 0.0;
            }
            let way = to_firm_ground(spec, &wheels);
            assert!(way.x < -0.8 && way.z.abs() < 1e-4, "{}: {way}", spec.name);
            for now in &mut wheels.each {
                now.contact = true;
            }
            let way = to_firm_ground(spec, &wheels);
            assert!(way.length() < 1e-4, "{}: {way}", spec.name);
        }
    }

    #[test]
    fn the_way_up_is_found_from_any_side() {
        for turn in [
            Quat::from_rotation_z(3.1),
            Quat::from_rotation_z(-1.6),
            Quat::from_rotation_x(2.0),
            Quat::from_rotation_z(std::f32::consts::PI),
        ] {
            let righted = Quat::from_scaled_axis(upright(turn)) * turn;
            assert!((righted * Vec3::Y).y > 0.999, "{turn}");
        }
        assert!(upright(Quat::from_rotation_y(1.0)).length() < 1e-3);
    }
}
