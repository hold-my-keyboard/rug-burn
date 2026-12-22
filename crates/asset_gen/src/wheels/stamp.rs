//! Flat plates with straight sides, stamped from sheet: toothed rings, webs with spokes, flanges.
//!
//! The plate is a ring of equal sectors. One sector is a plain outline: windows lie on the joints
//! between two sectors, so they are bites in the outline and not holes, and the faces stay truly flat
//! with very few triangles.

use super::kit::{finish, pattern, triangulate};
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// A corner of a sector. `cut` says what the edge to the next corner is: a real edge with a wall, or a
/// joint where the next sector goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: Vec2,
    pub cut: bool,
}

/// The outline of one sector, counter-clockwise in the wheel plane (`x` up, `y` towards `+Z`).
///
/// * `outer`: from one joint to the other with growing angle.
/// * `windows`: from the outside in, each the half of a window that lies on the joint with the larger
///   angle, walked from its far end to its near end. The other joint gets the mirror image.
/// * `inner`: radius of the hole in the middle, `inner_steps` edges per sector.
pub fn sector(
    half: f32,
    outer: &[Vec2],
    windows: &[Vec<Vec2>],
    inner: f32,
    inner_steps: u32,
) -> Vec<Corner> {
    let corner = |at: Vec2, cut: bool| Corner { at, cut };
    let mirror = |p: Vec2| Vec2::new(p.x, -p.y);
    let mut out = Vec::new();
    let mut bite = |points: &mut dyn Iterator<Item = Vec2>| {
        let points: Vec<Vec2> = points.collect();
        let last = points.len() - 1;
        for (i, p) in points.into_iter().enumerate() {
            out.push(corner(p, i < last));
        }
    };
    bite(&mut std::iter::once(Vec2::from_angle(-half) * inner));
    for window in windows.iter().rev() {
        bite(&mut window.iter().rev().map(|p| mirror(*p)));
    }
    bite(&mut outer.iter().copied());
    for window in windows {
        bite(&mut window.iter().copied());
    }
    let steps = inner_steps.max(1);
    // The last point of this arc is the first one of the outline.
    for k in 0..steps {
        let angle = half - 2.0 * half * k as f32 / steps as f32;
        out.push(corner(Vec2::from_angle(angle) * inner, true));
    }
    out
}

/// Turns the edges along the innermost and the outermost arc into joints, for a plate that goes on there.
pub fn open_rings(mut outline: Vec<Corner>, inner: f32, outer: f32) -> Vec<Corner> {
    const SAME: f32 = 1e-4;
    let on = |p: Vec2, r: f32| (p.length() - r).abs() < SAME;
    let n = outline.len();
    for i in 0..n {
        let next = outline[(i + 1) % n].at;
        let here = &mut outline[i];
        for ring in [inner, outer] {
            here.cut &= !(on(here.at, ring) && on(next, ring));
        }
    }
    outline
}

/// Half a round window whose middle lies on the joint, at radius `at`.
pub fn half_circle(half: f32, at: f32, radius: f32, steps: u32) -> Vec<Vec2> {
    let out = Vec2::from_angle(half);
    (0..=steps)
        .map(|k| {
            let turn = Vec2::from_angle(-PI * k as f32 / steps as f32);
            out * at + out.rotate(turn) * radius
        })
        .collect()
}

/// Half a window between two straight spokes: from radius `far` to `near`, leaving a spoke of half
/// width `spoke.0` at the far end and `spoke.1` at the near end, with corners of radius `round`.
pub fn half_window(half: f32, far: f32, near: f32, spoke: (f32, f32), round: f32) -> Vec<Vec2> {
    const ARC: u32 = 2;
    const TURN: u32 = 3;
    let mut out = Vec::new();
    let mut arc = |radius: f32, from: f32, to: f32| {
        for k in 0..=ARC {
            out.push(Vec2::from_angle(from + (to - from) * k as f32 / ARC as f32) * radius);
        }
    };
    // Where the spoke's side meets the two arcs, less the rounding.
    let far_end = ((spoke.0 + round) / far).asin();
    let near_end = ((spoke.1 + round) / near).asin().min(half * 0.9);
    arc(far, half, far_end);
    arc(near, near_end, half);
    let near_points = out.split_off(ARC as usize + 1);
    let side_far = Vec2::new((far - round).max(near), spoke.0);
    let side_near = Vec2::new((near + round).min(far), spoke.1);
    let bend = |from: Vec2, corner: Vec2, to: Vec2| {
        (1..TURN).map(move |k| {
            let t = k as f32 / TURN as f32;
            from.lerp(corner, t).lerp(corner.lerp(to, t), t)
        })
    };
    let (a, b) = (out[ARC as usize], near_points[0]);
    out.extend(bend(a, Vec2::new(far, spoke.0), side_far));
    out.push(side_far);
    out.push(side_near);
    out.extend(bend(side_near, Vec2::new(near, spoke.1), b));
    out.extend(near_points);
    out
}

/// The outline with its cut edges moved inwards by `d`. Points on a joint slide along it.
fn pulled_in(outline: &[Corner], d: f32) -> Vec<Vec2> {
    let n = outline.len();
    let left = |v: Vec2| Vec2::new(-v.y, v.x);
    (0..n)
        .map(|i| {
            let (before, here, after) =
                (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            let e1 = (here.at - before.at).normalize_or_zero();
            let e2 = (after.at - here.at).normalize_or_zero();
            match (before.cut, here.cut) {
                (false, false) => here.at,
                (true, true) => {
                    let (n1, n2) = (left(e1), left(e2));
                    let k = 1.0 + n1.dot(n2);
                    if k < 0.25 {
                        here.at + (n1 + n2).normalize_or_zero() * d * 2.0
                    } else {
                        here.at + (n1 + n2) / k * d
                    }
                }
                (true, false) => here.at + e2 * (d / left(e1).dot(e2).max(0.2)),
                (false, true) => here.at - e1 * (d / left(e2).dot(-e1).max(0.2)),
            }
        })
        .collect()
}

/// `count` sectors as one plate along the axle from `x0` to `x1`. All cut edges are rounded by `bevel`
/// in `steps` steps.
pub fn stamp(outline: &[Corner], count: u32, x0: f32, x1: f32, bevel: f32, steps: u32) -> MeshData {
    finish(&pressing(outline, count, x0, x1, bevel, steps), 32.0)
}

/// The same without normals, to be bent or joined with something else before [`finish`].
pub fn pressing(
    outline: &[Corner],
    count: u32,
    x0: f32,
    x1: f32,
    bevel: f32,
    steps: u32,
) -> MeshData {
    let n = outline.len();
    let steps = steps.max(1);
    let b = bevel.min((x1 - x0) * 0.45);
    let mut layers: Vec<(f32, f32)> = Vec::new();
    for k in 0..=steps {
        let t = FRAC_PI_2 * (1.0 - k as f32 / steps as f32);
        layers.push((b * (1.0 - t.cos()), x0 + b - b * t.sin()));
    }
    for k in 0..=steps {
        let t = FRAC_PI_2 * (k as f32 / steps as f32);
        layers.push((b * (1.0 - t.cos()), x1 - b + b * t.sin()));
    }
    let mut raw = MeshData::default();
    let lift = |p: Vec2, x: f32| Vec3::new(x, p.x, p.y);
    let rows: Vec<Vec<Vec2>> = layers.iter().map(|l| pulled_in(outline, l.0)).collect();
    let mut along = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let length = outline[i].at.distance(outline[j].at);
        if outline[i].cut {
            for (k, w) in rows.windows(2).enumerate() {
                let (low, high) = (layers[k].1, layers[k + 1].1);
                let uv = |s: f32, x: f32| Vec2::new(along + s, x);
                raw.quad(
                    [
                        lift(w[0][i], low),
                        lift(w[0][j], low),
                        lift(w[1][j], high),
                        lift(w[1][i], high),
                    ],
                    [
                        uv(0.0, low),
                        uv(length, low),
                        uv(length, high),
                        uv(0.0, high),
                    ],
                );
            }
        }
        along += length;
    }
    let cap = &rows[0];
    let faces = triangulate(cap);
    for (x, up) in [(x0, false), (x1, true)] {
        let base = raw.positions.len() as u32;
        for p in cap {
            raw.vertex(lift(*p, x), Vec3::X, *p);
        }
        for f in &faces {
            let [a, b, c] = f.map(|v| base + v as u32);
            if up {
                raw.triangle(a, b, c);
            } else {
                raw.triangle(a, c, b);
            }
        }
    }
    pattern(&raw, count, 0.0)
}

#[cfg(test)]
mod tests {
    use super::super::kit::{open_edges, signed_volume};
    use super::super::plate::arc;
    use super::*;

    #[test]
    fn a_stamped_wheel_is_closed_and_has_open_windows() {
        for (count, windows) in [
            (
                6,
                vec![half_window(PI / 6.0, 0.85, 0.45, (0.06, 0.09), 0.05)],
            ),
            (9, vec![half_circle(PI / 9.0, 0.7, 0.12, 6)]),
            (5, Vec::new()),
        ] {
            let half = PI / count as f32;
            let outline = sector(half, &arc(1.0, -half, half, 8), &windows, 0.3, 4);
            let mesh = stamp(&outline, count, -0.05, 0.05, 0.02, 2);
            assert_eq!(open_edges(&mesh), 0, "{count}");
            let ring = PI * (1.0 - 0.09) * 0.1;
            let volume = signed_volume(&mesh);
            assert!(volume > ring * 0.3 && volume < ring, "{count}: {volume}");
            assert_eq!(
                volume < ring * 0.9,
                !windows.is_empty(),
                "{count}: {volume}"
            );
            for (p, normal) in mesh.positions.iter().zip(&mesh.normals) {
                if p.x.abs() > 0.0499 && normal.x.abs() > 0.999 {
                    assert!(normal.x * p.x > 0.0);
                }
            }
        }
    }
}
