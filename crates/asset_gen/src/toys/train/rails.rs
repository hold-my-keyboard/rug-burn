//! Wooden track with two grooves.

use super::{GAUGE, GROOVE, GROOVE_HALF, v};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::SurfaceKind;
use crate::toys::geom::shapes::extrude;
use crate::toys::geom::{Profile, rounded_corners, sweep_ring};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// Outer width and height of the wooden track.
pub const TRACK_WIDTH: f32 = 4.4;
pub const TRACK_HEIGHT: f32 = 1.2;
/// Length of the key that joins two track pieces.
const KEY: f32 = 1.5;

/// A piece of wooden track lying on the floor. It starts at the origin and runs to `-Z`; `turn` in degrees bends it
/// to the left (negative: right). `length` is measured along its middle.
pub fn train_track(length: f32, turn: f32, detail: Detail) -> Piece {
    let mut piece = Piece::default();
    let angle = turn.to_radians();
    let place = |s: f32| -> Transform {
        if angle.abs() < 1e-3 {
            return Transform::from_xyz(0.0, 0.0, -s);
        }
        let radius = length / angle;
        let a = s / radius;
        Transform::from_xyz(-radius * (1.0 - a.cos()), 0.0, -radius * a.sin())
            .with_rotation(Quat::from_rotation_y(a))
    };
    let steps = ((turn.abs() / 5.0).ceil() as u32).max(1);
    let half = TRACK_WIDTH / 2.0;
    // Solid: boxes with sloped sides, so that a car can climb them.
    for i in 0..steps {
        let ends = [i, i + 1].map(|k| place(length * k as f32 / steps as f32));
        let mut points = Vec::new();
        for end in ends {
            for side in [-1.0, 1.0] {
                points.push(end.transform_point(Vec3::new(side * half, 0.0, 0.0)));
                points.push(end.transform_point(Vec3::new(
                    side * (half - 0.45),
                    TRACK_HEIGHT,
                    0.0,
                )));
            }
        }
        piece.solids.push(Solid {
            shape: SolidShape::Hull { points },
            transform: Transform::IDENTITY,
            ground: GroundSurface::Hardwood,
        });
    }
    if !detail.visuals() {
        return piece;
    }
    // Two outer strips with a groove each, swept, and the land between them, cut out with its key and keyhole.
    let inner = GAUGE - GROOVE_HALF;
    let strip = [
        (v(inner - 0.02, 0.0), 0.0),
        (v(half, 0.0), 0.08),
        (v(half, TRACK_HEIGHT - 0.42), 0.12),
        (v(half - 0.40, TRACK_HEIGHT), 0.12),
        (v(GAUGE + GROOVE_HALF, TRACK_HEIGHT), 0.06),
        (v(GAUGE + GROOVE_HALF, GROOVE), 0.05),
        (v(inner - 0.02, GROOVE), 0.0),
    ];
    let mut wood = MeshData::default();
    for side in [1.0, -1.0] {
        let ring: Vec<(Vec2, f32)> = strip
            .iter()
            .map(|(p, r)| (v(p.x * side, p.y), *r))
            .collect();
        let profile = Profile::ring(&rounded_corners(&ring, true, 3));
        let rows: Vec<f32> = (0..=steps * 2)
            .map(|k| length * k as f32 / (steps * 2) as f32)
            .collect();
        wood.append(
            &bent(&sweep_ring(&profile, &rows), place),
            Transform::IDENTITY,
        );
    }
    let (neck, head) = (0.30, 0.56);
    // Outline of the land in track coordinates: `x` to the right, `y` along the way.
    let mut land = vec![v(-inner, 0.0)];
    land.extend(key(0.0, neck + 0.05, head + 0.06));
    land.push(v(inner, 0.0));
    let along = |s: f32| (1..steps * 2).map(move |k| s * k as f32 / (steps * 2) as f32);
    land.extend(along(length).map(|s| v(inner, s)));
    land.push(v(inner, length));
    land.extend(key(length, neck, head).into_iter().rev());
    land.push(v(-inner, length));
    land.extend(along(length).map(|s| v(-inner, length - s)));
    let plan: Vec<Vec2> = land
        .iter()
        .map(|p| {
            let world = place(p.y).transform_point(Vec3::new(p.x, 0.0, 0.0));
            v(world.x, -world.z)
        })
        .collect();
    let up = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let middle = extrude(&plan, &[], 0.0, TRACK_HEIGHT - 0.005, 0.07, 0.0, 2);
    wood.append(&middle, up);
    piece.add_part("track", wood, SurfaceKind::PineRaw, Transform::IDENTITY);
    piece
}

/// Neck and round head of a key that starts at `s` and points forward, from left to right.
fn key(s: f32, neck: f32, head: f32) -> Vec<Vec2> {
    let center = v(0.0, s + KEY - head);
    let open = (neck / head).asin();
    let mut out = vec![v(-neck, s)];
    out.extend((0..=16).map(|k| {
        let a = -FRAC_PI_2 - open - (PI * 2.0 - 2.0 * open) * k as f32 / 16.0;
        center + Vec2::from_angle(a) * head
    }));
    out.push(v(neck, s));
    out
}

/// Bends a bar that lies along `Z` from 0 to its length onto the way that `place` describes.
fn bent(bar: &MeshData, place: impl Fn(f32) -> Transform) -> MeshData {
    let mut out = bar.clone();
    for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
        let at = place(p.z);
        // The bar runs to `+Z`, the track to `-Z`: mirror both and turn the triangles over.
        *p = at.transform_point(Vec3::new(p.x, p.y, 0.0));
        *n = at.rotation * Vec3::new(n.x, n.y, -n.z);
    }
    for t in out.indices.as_chunks_mut::<3>().0 {
        t.swap(1, 2);
    }
    out
}

/// A closed oval of track around the origin: two straights of `length` joined by half circles of `radius`.
pub fn train_oval(length: f32, radius: f32, detail: Detail) -> Piece {
    let mut out = Piece::default();
    let straight = train_track(length / 2.0, 0.0, detail);
    let arc = PI * radius / 4.0;
    let curve = train_track(arc, 45.0, detail);
    let mut at = Transform::from_xyz(radius, 0.0, length / 2.0);
    for _ in 0..2 {
        for _ in 0..2 {
            out.place(straight.clone(), at);
            at = at * Transform::from_xyz(0.0, 0.0, -length / 2.0);
        }
        for _ in 0..4 {
            out.place(curve.clone(), at);
            let a = 45f32.to_radians();
            at = at
                * Transform::from_xyz(-radius * (1.0 - a.cos()), 0.0, -radius * a.sin())
                    .with_rotation(Quat::from_rotation_y(a));
        }
    }
    out
}

/// The place on that oval `s` from its start, looking the way the train goes: to stand carriages on.
pub fn on_oval(length: f32, radius: f32, s: f32) -> Transform {
    let arc = PI * radius;
    let around = 2.0 * (length + arc);
    let s = s.rem_euclid(around);
    let (half, first) = (length / 2.0, s < length + arc);
    let s = if first { s } else { s - length - arc };
    let (pos, turn) = if s < length {
        (Vec3::new(radius, 0.0, half - s), 0.0)
    } else {
        let a = (s - length) / radius;
        (
            Vec3::new(radius * a.cos(), 0.0, -half - radius * a.sin()),
            a,
        )
    };
    let flip = Quat::from_rotation_y(if first { 0.0 } else { PI });
    Transform::from_translation(flip * pos).with_rotation(flip * Quat::from_rotation_y(turn))
}
