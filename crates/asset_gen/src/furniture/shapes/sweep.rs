//! Long things: mouldings with mitred corners, tubes, wires, cords and springs.

use super::extrude::SOFT_ANGLE;
use super::polygon::{tidy, triangulate};
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// A moulding: the closed outline `profile` pulled along `path`, with mitred corners.
///
/// Profile `x` points to the left of the way the path runs (seen with `up` pointing at you) and `y`
/// along `up`. The path must lie in a plane across `up`. Gentle bends come out smooth, sharp ones
/// get a crisp mitre. The grain runs along the moulding. Open ends are closed with a cut face.
pub fn moulding(profile: &[Vec2], path: &[Vec3], up: Vec3, closed: bool, offset: Vec2) -> MeshData {
    let mut out = MeshData::default();
    let profile = tidy(profile, false);
    let (n, count) = (profile.len(), path.len());
    if n < 3 || count < 2 {
        return out;
    }
    let up = up.normalize_or(Vec3::Y);
    let segments = if closed { count } else { count - 1 };
    let direction = |s: usize| (path[(s + 1) % count] - path[s % count]).normalize_or(Vec3::X);
    let left = |s: usize| up.cross(direction(s)).normalize_or(Vec3::X);
    let soft = SOFT_ANGLE.to_radians().cos();
    // At each path point: the mitre that profile x is measured along, and whether the bend is soft.
    let joint = |point: usize| -> (Vec3, bool) {
        let first = point == 0 && !closed;
        let last = point == count - 1 && !closed;
        if first {
            return (left(0), false);
        }
        if last {
            return (left(segments - 1), false);
        }
        let (a, b) = (
            left((point + segments - 1) % segments),
            left(point % segments),
        );
        let cos = a.dot(b);
        ((a + b) / (1.0 + cos).max(0.1), cos > soft)
    };
    let edge = |i: usize| {
        let d = profile[(i + 1) % n] - profile[i];
        Vec2::new(d.y, -d.x).normalize_or_zero()
    };
    let corner_normal = |corner: usize, side: usize| {
        let (before, after) = (edge((corner + n - 1) % n), edge(corner));
        if before.dot(after) > soft {
            (before + after).normalize_or(after)
        } else {
            edge(side)
        }
    };
    let mut start = 0.0;
    for s in 0..segments {
        let (p0, p1) = (path[s], path[(s + 1) % count]);
        let along = direction(s);
        let ends = [(p0, joint(s)), (p1, joint((s + 1) % count))];
        let mut around = 0.0;
        for i in 0..n {
            let j = (i + 1) % n;
            let width = profile[i].distance(profile[j]);
            let base = out.positions.len() as u32;
            for (at, (miter, gentle)) in ends {
                let sideways = if gentle {
                    miter.normalize_or(left(s))
                } else {
                    left(s)
                };
                for (corner, u) in [(i, around), (j, around + width)] {
                    let q = profile[corner];
                    let position = at + miter * q.x + up * q.y;
                    let flat = corner_normal(corner, i);
                    let normal = (sideways * flat.x + up * flat.y).normalize_or(up);
                    let v = start + (position - p0).dot(along);
                    out.vertex(position, normal, Vec2::new(u, v) + offset);
                }
            }
            // Order: (start, i), (start, j), (end, i), (end, j).
            out.triangle(base, base + 1, base + 3);
            out.triangle(base, base + 3, base + 2);
            around += width;
        }
        start += p0.distance(p1);
    }
    if !closed {
        let triangles = triangulate(&profile, &[]);
        for (at, side, normal, front) in [
            (path[0], left(0), -direction(0), false),
            (
                path[count - 1],
                left(segments - 1),
                direction(segments - 1),
                true,
            ),
        ] {
            let base = out.positions.len() as u32;
            for q in &profile {
                out.vertex(at + side * q.x + up * q.y, normal, *q + offset);
            }
            for t in &triangles {
                if front {
                    out.triangle(base + t[0], base + t[1], base + t[2]);
                } else {
                    out.triangle(base + t[0], base + t[2], base + t[1]);
                }
            }
        }
    }
    out
}

/// A round tube along a path. `radii` has one radius per point (the last one repeats). The cross
/// section does not twist. `caps` closes the ends flat.
pub fn tube(path: &[Vec3], radii: &[f32], sides: u32, caps: bool) -> MeshData {
    let mut out = MeshData::default();
    let n = path.len();
    if n < 2 {
        return out;
    }
    let sides = sides.max(3);
    let closed = path[0].distance(path[n - 1]) < 1e-4;
    let tangent = |i: usize| {
        let before = match i {
            0 if closed => path[n - 2],
            0 => path[0],
            _ => path[i - 1],
        };
        let after = match i {
            _ if i + 1 < n => path[i + 1],
            _ if closed => path[1],
            _ => path[i],
        };
        (after - before).normalize_or(Vec3::Y)
    };
    let radius_at = |i: usize| radii.get(i).or(radii.last()).copied().unwrap_or(0.1);
    let mut normal = tangent(0).any_orthonormal_vector();
    let mut along = 0.0;
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let t = tangent(i);
        if i > 0 {
            along += path[i].distance(path[i - 1]);
            normal = (normal - t * normal.dot(t)).normalize_or(t.any_orthonormal_vector());
        }
        frames.push((t, normal, t.cross(normal), along));
    }
    if closed {
        // Carrying the frame around a loop leaves it turned a little: spread that over the loop.
        let (t, first) = (frames[0].0, frames[0].1);
        let last = frames[n - 1].1;
        let error = last.cross(first).dot(t).atan2(last.dot(first));
        for (i, frame) in frames.iter_mut().enumerate() {
            let turn = Quat::from_axis_angle(frame.0, error * i as f32 / (n - 1) as f32);
            frame.1 = turn * frame.1;
            frame.2 = frame.0.cross(frame.1);
        }
    }
    let around = radii.iter().copied().fold(0.0f32, f32::max).max(0.02);
    for (i, &(_, nrm, bin, v)) in frames.iter().enumerate() {
        for s in 0..=sides {
            let angle = s as f32 / sides as f32 * TAU;
            let radial = nrm * angle.cos() + bin * angle.sin();
            out.vertex(
                path[i] + radial * radius_at(i),
                radial,
                Vec2::new(angle * around, v),
            );
        }
    }
    let row = sides + 1;
    for i in 0..n as u32 - 1 {
        for s in 0..sides {
            let a = i * row + s;
            out.triangle(a, a + 1, a + row + 1);
            out.triangle(a, a + row + 1, a + row);
        }
    }
    if caps && !closed {
        for (index, sign) in [(0usize, -1.0f32), (n - 1, 1.0)] {
            let (t, nrm, bin, _) = frames[index];
            let radius = radius_at(index);
            let ring = out.positions.len() as u32;
            for s in 0..sides {
                let angle = s as f32 / sides as f32 * TAU;
                let radial = nrm * angle.cos() + bin * angle.sin();
                let uv = Vec2::from_angle(angle) * radius;
                out.vertex(path[index] + radial * radius, t * sign, uv);
            }
            for s in 1..sides - 1 {
                if sign > 0.0 {
                    out.triangle(ring, ring + s, ring + s + 1);
                } else {
                    out.triangle(ring, ring + s + 1, ring + s);
                }
            }
        }
    }
    out
}

/// A smooth curve through all points, with `per` steps between two of them.
pub fn spline(points: &[Vec3], per: u32) -> Vec<Vec3> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let per = per.max(1);
    let at = |i: isize| points[i.clamp(0, n as isize - 1) as usize];
    let mut out = Vec::with_capacity((n - 1) * per as usize + 1);
    for i in 0..n as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..per {
            let t = k as f32 / per as f32;
            out.push(catmull_rom(a, b, c, d, t));
        }
    }
    out.push(points[n - 1]);
    out
}

/// Between `b` and `c`. Knots are spaced by the root of the distance (centripetal), so the curve does not
/// overshoot where short and long steps meet.
fn catmull_rom(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    let knot = |p: Vec3, q: Vec3| p.distance(q).sqrt().max(1e-4);
    let (before, here, after) = (knot(a, b), knot(b, c), knot(c, d));
    let chord = (c - b) / here;
    let slope = |step: Vec3, span: f32, across: Vec3| {
        if step.length_squared() < 1e-10 {
            chord
        } else {
            step / span - across / (span + here) + chord
        }
    };
    let start = slope(b - a, before, c - a) * here;
    let end = slope(d - c, after, d - b) * here;
    let (t2, t3) = (t * t, t * t * t);
    b * (2.0 * t3 - 3.0 * t2 + 1.0)
        + start * (t3 - 2.0 * t2 + t)
        + c * (3.0 * t2 - 2.0 * t3)
        + end * (t3 - t2)
}

/// Points on an arc around `center` in the XY plane.
pub fn arc_path(center: Vec3, radius: f32, from: f32, to: f32, steps: u32) -> Vec<Vec3> {
    super::polygon::arc(Vec2::ZERO, radius, from, to, steps)
        .into_iter()
        .map(|p| center + p.extend(0.0))
        .collect()
}

/// A coil spring from `from` to `to`, the wire starting and ending on the axis' circle.
pub fn coil(from: Vec3, to: Vec3, radius: f32, wire: f32, turns: f32, per_turn: u32) -> MeshData {
    let axis = to - from;
    let direction = axis.normalize_or(Vec3::Y);
    let side = direction.any_orthonormal_vector();
    let other = direction.cross(side);
    let steps = (turns * per_turn as f32).ceil().max(2.0) as u32;
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let (sin, cos) = (t * turns * TAU).sin_cos();
            from + axis * t + (side * cos + other * sin) * radius
        })
        .collect();
    tube(&path, &[wire], 6, true)
}
