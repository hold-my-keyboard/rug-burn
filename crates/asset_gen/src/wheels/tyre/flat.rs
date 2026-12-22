//! A popped tyre: limp all around, pressed flat where it stands, torn open, with shreds that the rim
//! drags along.
//!
//! The flat place is always at the bottom, so this shape does not turn with the wheel. What turns is the
//! rim and the shreds; together they read as a tyre flapping itself to pieces.

use super::{TyreSpec, tyre};
use crate::mesh::MeshData;
use crate::wheels::kit::{finish, pattern};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// How far the wheel centre drops, as a share of the height of the side wall.
const DROP: f32 = 0.52;
/// How much the whole tyre shrinks without air, as a share of the height of the side wall.
const LIMP: f32 = 0.08;
/// How far the side walls bulge where they are pressed, same share.
const BULGE: f32 = 0.42;

/// How much lower the wheel sits.
pub fn drop(spec: &TyreSpec) -> f32 {
    (spec.radius - spec.rim) * DROP
}

/// The limp carcass, standing on the ground at `drop` less than its radius below the wheel centre.
pub fn carcass(spec: &TyreSpec) -> MeshData {
    let mut mesh = tyre(spec);
    let wall = spec.radius - spec.rim;
    let ground = spec.radius - drop(spec);
    let limp = spec.radius - wall * LIMP;
    let half = spec.width * 0.5;
    for p in &mut mesh.positions {
        let r = p.yz().length().max(1e-4);
        let (up, back) = (p.y / r, p.z / r);
        let height = ((r - spec.rim) / wall).clamp(-0.1, 1.0);
        // The tread may reach down to the ground and no further; soft where it lifts off.
        let room = if up < -0.05 { ground / -up } else { f32::MAX };
        let edge = wall * 0.10;
        let tread = if room < limp + edge {
            let t = ((limp + edge - room) / (2.0 * edge)).clamp(0.0, 1.0);
            limp.min(room) - edge * 0.25 * (4.0 * t * (1.0 - t))
        } else {
            limp
        };
        let share = (tread - spec.rim) / (spec.radius - spec.rim);
        let squash = 1.0 - (tread - spec.rim) / (limp - spec.rim);
        let r = spec.rim + (r - spec.rim) * share;
        // Rolled out sideways, and the whole foot slips a little off the rim.
        let bulge = squash * wall * BULGE * (4.0 * height * (1.0 - height)).max(0.0);
        let side = (p.x / half).clamp(-1.0, 1.0);
        // A few slack folds keep it from looking like a neat smaller tyre.
        let angle = back.atan2(up);
        let slack = (angle * 5.0).sin() * (1.0 - squash) * height * wall * 0.03;
        p.x += side * bulge + squash * half * 0.10 * height + slack;
        p.y = up * (r + slack);
        p.z = back * (r + slack);
        // Exactly on the floor, whatever the soft edge did.
        p.y = p.y.max(-ground);
    }
    mesh.append(&gash(spec), Transform::IDENTITY);
    finish(&mesh, 36.0)
}

/// Torn petals around a hole in the outer shoulder.
fn gash(spec: &TyreSpec) -> MeshData {
    const PETALS: u32 = 7;
    let mut out = MeshData::default();
    let wall = spec.radius - spec.rim;
    let x = spec.offsets()[0] + spec.single_width() * 0.5;
    // Middle of the hole on the side wall, above and ahead of the axle.
    let angle = -0.75f32;
    let r = spec.rim + wall * 0.56;
    let center = Vec3::new(x, r * angle.cos(), r * angle.sin());
    let around = Vec3::new(0.0, -angle.sin(), angle.cos());
    let outward = Vec3::new(0.0, angle.cos(), angle.sin());
    let size = wall * 0.50;
    for i in 0..PETALS {
        let t = i as f32 / PETALS as f32 * TAU + 0.35;
        let long = 0.75 + 0.35 * ((i * 5 % 7) as f32 / 6.0);
        let away = around * t.cos() * 1.35 + outward * t.sin() * 0.72;
        let along = (around * -t.sin() * 1.35 + outward * t.cos() * 0.72).normalize_or_zero();
        // Root, middle and tip of a petal that curls out of the wall.
        let spine = [
            (away * size * 0.95 - Vec3::X * wall * 0.12, 0.40),
            (away * size * 0.72 + Vec3::X * wall * 0.03, 0.34),
            (away * size * 0.60 + Vec3::X * wall * 0.15 * long, 0.20),
            (away * size * 0.68 + Vec3::X * wall * 0.27 * long, 0.03),
        ];
        strip(
            &mut out,
            &spine.map(|(p, w)| (center + p, along * w * size)),
            wall * 0.055,
        );
    }
    out
}

/// Strips of rubber hanging from the rim, whipping around with it.
pub fn shreds(spec: &TyreSpec) -> MeshData {
    let wall = spec.radius - spec.rim;
    let x = spec.offsets()[0] + spec.bead();
    let mut raw = MeshData::default();
    for (turn, length, lean) in [(0.0, 1.0, 0.10), (0.45, 0.62, 0.20), (0.72, 0.82, 0.02)] {
        let spine: Vec<(Vec3, Vec3)> = (0..6)
            .map(|k| {
                let t = k as f32 / 5.0;
                // Dragged against the direction of rolling, curling outwards.
                let angle = turn * TAU / 2.0 + t * 1.1 * length;
                let r = spec.rim * 1.02 + wall * (0.86 * length) * (t * 2.0 - t * t);
                let out = x + wall * (0.10 + (0.30 + lean) * t * (1.3 - 0.6 * t));
                let half = wall * 0.13 * (1.0 - 0.65 * t);
                (
                    Vec3::new(out, r * angle.cos(), r * angle.sin()),
                    Vec3::new(
                        half * 0.35,
                        -angle.cos() * half * 0.3,
                        half * 0.9 * angle.cos(),
                    )
                    .normalize_or_zero()
                        * half,
                )
            })
            .collect();
        strip(&mut raw, &spine, wall * 0.05);
    }
    finish(&pattern(&raw, 2, 0.0), 50.0)
}

/// A flat strip along a line of (middle, half width vector), closed all around.
fn strip(out: &mut MeshData, spine: &[(Vec3, Vec3)], thick: f32) {
    let base = out.positions.len() as u32;
    let n = spine.len();
    for i in 0..n {
        let (p, w) = spine[i];
        let ahead = spine[(i + 1).min(n - 1)].0 - spine[i.saturating_sub(1)].0;
        let up = w.cross(ahead).normalize_or(Vec3::X) * thick * 0.5;
        for q in [p - w - up, p + w - up, p + w + up, p - w + up] {
            out.vertex(q, Vec3::X, Vec2::new(w.length(), i as f32 * thick));
        }
    }
    let quad = |out: &mut MeshData, a: u32, b: u32, c: u32, d: u32| {
        out.triangle(a, b, c);
        out.triangle(a, c, d);
    };
    for i in 0..n as u32 - 1 {
        let (a, b) = (base + i * 4, base + (i + 1) * 4);
        for k in 0..4 {
            let next = (k + 1) % 4;
            quad(out, a + k, a + next, b + next, b + k);
        }
    }
    let end = base + (n as u32 - 1) * 4;
    quad(out, base + 3, base + 2, base + 1, base);
    quad(out, end, end + 1, end + 2, end + 3);
}
