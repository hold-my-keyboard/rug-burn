//! Turns the main weapon towards the driver's aim.

use super::{DriveInput, Simulated, Turret, Vehicle, VehicleState};
use crate::combat::Status;
use crate::stats::VehicleStats;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::math::ops;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Share of the way to its aim that a turret covers in one tick, up to its speed. It eases into the aim instead of
/// stopping dead, and stays within a hundredth of a radian of a car that crosses in front of it.
const CATCH_UP: f32 = 0.6;
/// A car in flight is above, below and across everybody else. There a gun reaches this far down and up,
/// radians, whatever its shell allows on the ground.
const IN_FLIGHT: [f32; 2] = [1.35, 1.35];

type Gunner<'a> = (
    &'a Vehicle,
    &'a VehicleStats,
    &'a DriveInput,
    &'a Status,
    &'a Rotation,
    &'a VehicleState,
    &'a mut Turret,
);

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// At the speed and within the limits of the shell.
pub fn turn_turrets(mut vehicles: Query<Gunner, With<Simulated>>) {
    for (vehicle, stats, input, status, rotation, state, mut turret) in &mut vehicles {
        if status.emp > 0.0 {
            continue;
        }
        let [swing, mut down, mut up] = vehicle.spec().turret_limits.map(f32::to_radians);
        if state.leap.flying && state.grounded == 0 {
            [down, up] = IN_FLIGHT;
        }
        let local = rotation.0.inverse() * input.aim();
        let yaw = ops::atan2(-local.x, -local.z).clamp(-swing, swing);
        let pitch = ops::asin(local.y.clamp(-1.0, 1.0)).clamp(-down, up);
        let step = |left: f32| {
            let speed = stats.turret_speed * TICK;
            (left * CATCH_UP).clamp(-speed, speed)
        };
        if swing >= PI {
            turret.yaw = wrap(turret.yaw + step(wrap(yaw - turret.yaw)));
        } else {
            turret.yaw += step(yaw - turret.yaw);
        }
        turret.pitch += step(pitch - turret.pitch);
    }
}
