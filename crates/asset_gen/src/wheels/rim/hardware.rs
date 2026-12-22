//! Nuts, bolts, caps and valves: the small bright things on a wheel. All point along `+X` and stand on
//! `x = 0`, with a root below it.

use super::RimSpec;
use crate::mesh::MeshData;
use crate::wheels::kit::{Profile, finish, revolve};
use bevy::prelude::*;

/// A hex nut with chamfered corners on a washer, the stud coming out of it.
pub fn nut(radius: f32) -> MeshData {
    let r = radius;
    let mut out = revolve(
        &Profile::new()
            .corner(0.0, -r * 0.6)
            .corner(r * 1.28, -r * 0.6)
            .corner(r * 1.28, r * 0.16)
            .corner(r * 1.16, r * 0.26)
            .corner(0.0, r * 0.26)
            .close()
            .0,
        12,
    );
    out.append(&hex(r, r * 0.1, r * 1.15), Transform::IDENTITY);
    out.append(&stud(r * 0.52, r * 0.9, r * 1.62, 6), Transform::IDENTITY);
    out
}

/// A hex bolt head on a small washer.
pub fn bolt(radius: f32) -> MeshData {
    hex(radius, -radius * 0.6, radius * 0.85)
}

/// A six-sided prism along `X` with the corners at the top turned off.
pub fn hex(radius: f32, from: f32, to: f32) -> MeshData {
    let r = radius;
    let prism = Profile::new()
        .corner(0.0, from)
        .corner(r, from)
        .corner(r, to - r * 0.16)
        .corner(r * 0.80, to)
        .corner(0.0, to)
        .close()
        .revolve(6);
    finish(&prism, 20.0)
}

/// A pin with a rounded end.
pub fn stud(radius: f32, from: f32, to: f32, segments: u32) -> MeshData {
    let r = radius;
    Profile::new()
        .corner(0.0, from)
        .corner(r, from)
        .to(r, to - r * 0.45)
        .to(r * 0.72, to - r * 0.1)
        .corner(0.0, to)
        .close()
        .revolve(segments)
}

/// The valve: a rubber-stemmed pin that leans out of the lip.
pub fn valve(spec: &RimSpec) -> MeshData {
    let size = spec.radius * 0.035;
    let stem = Profile::new()
        .corner(0.0, -size * 1.5)
        .corner(size * 0.8, -size * 1.5)
        .to(size * 0.8, size * 1.6)
        .to(size, size * 1.7)
        .to(size, size * 3.0)
        .corner(size * 0.7, size * 3.3)
        .corner(0.0, size * 3.3)
        .close()
        .revolve(10);
    // It leans towards the axle and sits where the dish leaves the lip.
    let at = Transform::from_xyz(
        spec.lip() - spec.metal() * 3.2,
        spec.radius - spec.metal() * 1.1,
        0.0,
    )
    .with_rotation(Quat::from_rotation_z(0.55));
    stem.transformed(at)
        .transformed(Transform::from_rotation(Quat::from_rotation_x(VALVE_ANGLE)))
}

/// Where around the rim the valve is: between two spokes for five and for six of them.
const VALVE_ANGLE: f32 = 0.05;
