//! Turns the main weapon towards the driver's aim.

use super::{DriveInput, Simulated, Turret, Vehicle};
use crate::combat::Status;
use crate::stats::VehicleStats;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::math::ops;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Turrets slow down over this angle in front of their target instead of stopping dead.
const EASE: f32 = 0.12;

type Gunner<'a> = (
    &'a Vehicle,
    &'a VehicleStats,
    &'a DriveInput,
    &'a Status,
    &'a Rotation,
    &'a mut Turret,
);

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// At the speed and within the limits of the shell.
pub fn turn_turrets(mut vehicles: Query<Gunner, With<Simulated>>) {
    for (vehicle, stats, input, status, rotation, mut turret) in &mut vehicles {
        if status.emp > 0.0 {
            continue;
        }
        let [swing, down, up] = vehicle.spec().turret_limits.map(f32::to_radians);
        let local = rotation.0.inverse() * input.aim();
        let yaw = ops::atan2(-local.x, -local.z).clamp(-swing, swing);
        let pitch = ops::asin(local.y.clamp(-1.0, 1.0)).clamp(-down, up);
        let step = |left: f32| {
            let speed = stats.turret_speed * TICK;
            (left / EASE).clamp(-1.0, 1.0) * speed.min(left.abs())
        };
        if swing >= PI {
            turret.yaw = wrap(turret.yaw + step(wrap(yaw - turret.yaw)));
        } else {
            turret.yaw += step(yaw - turret.yaw);
        }
        turret.pitch += step(pitch - turret.pitch);
    }
}
