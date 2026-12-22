//! Round things: lathe work, cylinders, balls, rings.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A solid turned on the lathe around `+Y`, from (radius, height) points, bottom to top on the
/// outside. A point listed twice makes a hard edge. The grain runs along the axis.
pub fn turned(profile: &[Vec2], sides: u32) -> MeshData {
    let mut out = MeshData::default();
    let sides = sides.max(3);
    if profile.len() < 2 {
        return out;
    }
    // One radius for the whole texture, so grain lines run straight up and not around the bulges.
    let widest = profile.iter().map(|p| p.x).fold(0.0f32, f32::max);
    let around = widest.max(0.05) * 0.85;
    let mut along = 0.0;
    for (i, point) in profile.iter().enumerate() {
        if i > 0 {
            along += point.distance(profile[i - 1]);
        }
        let before = profile[i.saturating_sub(1)];
        let after = profile[(i + 1).min(profile.len() - 1)];
        let slope = (after - before).normalize_or(Vec2::Y);
        for s in 0..=sides {
            let angle = s as f32 / sides as f32 * TAU;
            let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
            let normal = (radial * slope.y - Vec3::Y * slope.x).normalize_or(Vec3::Y);
            let position = radial * point.x + Vec3::Y * point.y;
            out.vertex(position, normal, Vec2::new(angle * around, along));
        }
    }
    let row = sides + 1;
    for i in 0..profile.len() as u32 - 1 {
        let (low, high) = (profile[i as usize], profile[i as usize + 1]);
        if low.distance(high) < 1e-5 {
            continue;
        }
        for s in 0..sides {
            let a = i * row + s;
            // At the axis one of the two triangles has no area.
            if low.x > 1e-4 {
                out.triangle(a, a + row, a + 1);
            }
            if high.x > 1e-4 {
                out.triangle(a + 1, a + row, a + row + 1);
            }
        }
    }
    out
}

/// A smooth profile through a few points. Points listed twice stay hard edges.
pub fn smooth(points: &[Vec2], per: u32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut run: Vec<Vec3> = Vec::new();
    let mut flush = |run: &mut Vec<Vec3>| {
        out.extend(
            super::sweep::spline(run, per)
                .iter()
                .map(|p| Vec2::new(p.x.max(0.0), p.y)),
        );
        run.clear();
    };
    for (i, p) in points.iter().enumerate() {
        if i > 0 && p.distance(points[i - 1]) < 1e-5 {
            flush(&mut run);
        }
        run.push(p.extend(0.0));
    }
    flush(&mut run);
    out
}

/// A cylinder standing on `y = 0`, with flat ends and edges rounded by `edge`.
pub fn cylinder(radius: f32, height: f32, edge: f32, sides: u32) -> MeshData {
    turned(&cylinder_profile(radius, 0.0, height, edge), sides)
}

/// The lathe profile of a cylinder between two heights, closed at both ends.
pub fn cylinder_profile(radius: f32, low: f32, high: f32, edge: f32) -> Vec<Vec2> {
    let e = edge.clamp(0.0, radius.min((high - low) / 2.0) * 0.98);
    let mut profile = vec![Vec2::new(0.0, low)];
    if e > 0.0 {
        let steps = if e > 0.3 { 3 } else { 2 };
        let corner = |center: Vec2, from: f32| {
            (0..=steps).map(move |k| {
                center + Vec2::from_angle(from + FRAC_PI_2 * k as f32 / steps as f32) * e
            })
        };
        profile.push(Vec2::new(radius - e, low));
        profile.extend(corner(Vec2::new(radius - e, low + e), -FRAC_PI_2));
        profile.push(Vec2::new(radius, low + e));
        profile.push(Vec2::new(radius, high - e));
        profile.extend(corner(Vec2::new(radius - e, high - e), 0.0));
        profile.push(Vec2::new(radius - e, high));
    } else {
        for (r, y) in [(radius, low), (radius, high)] {
            profile.extend([Vec2::new(r, y), Vec2::new(r, y)]);
        }
    }
    profile.push(Vec2::new(0.0, high));
    profile
}

/// A cylinder centred on the origin with its axis along `axis` (0 = X, 1 = Y, 2 = Z).
pub fn cylinder_along(axis: usize, radius: f32, length: f32, edge: f32, sides: u32) -> MeshData {
    let turn = match axis {
        0 => Quat::from_rotation_z(FRAC_PI_2),
        2 => Quat::from_rotation_x(FRAC_PI_2),
        _ => Quat::IDENTITY,
    };
    let down = Transform::from_xyz(0.0, -length / 2.0, 0.0);
    cylinder(radius, length, edge, sides).transformed(Transform::from_rotation(turn) * down)
}

/// A ball around the origin.
pub fn ball(radius: f32, sides: u32, rings: u32) -> MeshData {
    let rings = rings.max(3);
    let profile: Vec<Vec2> = (0..=rings)
        .map(|i| {
            let angle = PI * i as f32 / rings as f32;
            Vec2::new((angle.sin() * radius).max(0.0), -angle.cos() * radius)
        })
        .collect();
    turned(&profile, sides)
}

/// A flat ring standing on `y = 0`, with a hole through it.
pub fn washer(outer: f32, inner: f32, height: f32, edge: f32, sides: u32) -> MeshData {
    let e = edge.clamp(0.001, ((outer - inner) / 2.0).min(height / 2.0) * 0.95);
    let mid = Vec2::new((outer + inner) / 2.0, height / 2.0);
    let half = Vec2::new((outer - inner) / 2.0, height / 2.0);
    let mut ring = super::polygon::rounded_rect(half, e, 2);
    ring.push(ring[0]);
    let profile: Vec<Vec2> = ring.into_iter().map(|p| p + mid).collect();
    turned(&profile, sides)
}

/// A ring with a round cross section around `+Y`.
pub fn torus(major: f32, minor: f32, sides: u32, rings: u32) -> MeshData {
    let path: Vec<Vec3> = (0..=rings)
        .map(|i| {
            let angle = TAU * (i % rings) as f32 / rings as f32;
            Vec3::new(angle.cos() * major, 0.0, angle.sin() * major)
        })
        .collect();
    super::sweep::tube(&path, &[minor], sides, false)
}
