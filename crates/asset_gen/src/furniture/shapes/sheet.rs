//! Thin curved things described by a formula: seats, shades, fan blades, posters, cloth-like sheets.

use crate::mesh::MeshData;
use bevy::prelude::*;

/// A sheet of the given thickness around the surface `f(u, v)`, with `u` and `v` from 0 to 1.
///
/// The front is the side `du x dv` points to. `size` is the real width and length, used for the
/// texture. The edges are closed.
pub fn sheet(
    columns: u32,
    rows: u32,
    thickness: f32,
    size: Vec2,
    f: impl Fn(f32, f32) -> Vec3,
) -> MeshData {
    let (nu, nv) = (columns.max(1), rows.max(1));
    let mut out = MeshData::default();
    let normal_at = |u: f32, v: f32| {
        let e = 1e-3;
        let (u0, u1) = ((u - e).max(0.0), (u + e).min(1.0));
        let (v0, v1) = ((v - e).max(0.0), (v + e).min(1.0));
        (f(u1, v) - f(u0, v))
            .cross(f(u, v1) - f(u, v0))
            .normalize_or(Vec3::Y)
    };
    let row = nu + 1;
    let half = thickness / 2.0;
    let mut grid = Vec::with_capacity((row * (nv + 1)) as usize);
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            grid.push((f(u, v), normal_at(u, v), Vec2::new(u, v) * size));
        }
    }
    for side in [1.0f32, -1.0] {
        let base = out.positions.len() as u32;
        for (p, n, uv) in &grid {
            out.vertex(*p + *n * half * side, *n * side, *uv);
        }
        for j in 0..nv {
            for i in 0..nu {
                let a = base + j * row + i;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                if side > 0.0 {
                    out.triangle(a, b, c);
                    out.triangle(a, c, d);
                } else {
                    out.triangle(a, c, b);
                    out.triangle(a, d, c);
                }
            }
        }
    }
    // The rim, walked so that the surface is on the left and the outside on the right.
    let index = |i: u32, j: u32| (j * row + i) as usize;
    let mut border: Vec<usize> = (0..nu).map(|i| index(i, 0)).collect();
    border.extend((0..nv).map(|j| index(nu, j)));
    border.extend((0..nu).map(|i| index(nu - i, nv)));
    border.extend((0..nv).map(|j| index(0, nv - j)));
    for k in 0..border.len() {
        let (a, b) = (&grid[border[k]], &grid[border[(k + 1) % border.len()]]);
        let along = (b.0 - a.0).normalize_or_zero();
        if along == Vec3::ZERO {
            continue;
        }
        let outward = along.cross((a.1 + b.1).normalize_or(Vec3::Y));
        let base = out.positions.len() as u32;
        for ((p, n, uv), v) in [(a, -half), (b, -half), (b, half), (a, half)] {
            out.vertex(*p + *n * v, outward, *uv + Vec2::splat(v));
        }
        out.triangle(base, base + 1, base + 2);
        out.triangle(base, base + 2, base + 3);
    }
    out
}
