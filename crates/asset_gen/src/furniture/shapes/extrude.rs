//! Boards sawn to any outline: flat faces, softened edges, holes.

use super::polygon::{tidy, triangulate};
use crate::mesh::MeshData;
use bevy::prelude::*;

/// Edges meeting at less than this angle look like one curve.
pub(super) const SOFT_ANGLE: f32 = 40.0;

/// An outline in the XY plane given a thickness along Z, from `-depth / 2` to `depth / 2`. Both faces
/// have an edge rounded by `bevel`. `grain` is 0 for wood running along X, 1 for along Y.
pub fn extrude(outline: &[Vec2], depth: f32, bevel: f32, grain: usize, offset: Vec2) -> MeshData {
    extrude_with_holes(outline, &[], depth, bevel, grain, offset)
}

/// Like [`extrude`], with openings that go right through.
pub fn extrude_with_holes(
    outline: &[Vec2],
    holes: &[Vec<Vec2>],
    depth: f32,
    bevel: f32,
    grain: usize,
    offset: Vec2,
) -> MeshData {
    let mut out = MeshData::default();
    let outer = tidy(outline, false);
    if outer.len() < 3 {
        return out;
    }
    let holes: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|h| tidy(h, true))
        .filter(|h| h.len() > 2)
        .collect();
    let half = depth / 2.0;
    let bevel = bevel.clamp(0.0, half - 0.001);
    let mut inner_outer = Vec::new();
    let mut inner_holes = Vec::new();
    for (index, ring) in std::iter::once(&outer).chain(&holes).enumerate() {
        let inset = rim(&mut out, ring, half, bevel, offset);
        if index == 0 {
            inner_outer = inset;
        } else {
            inner_holes.push(inset);
        }
    }
    let triangles = triangulate(&inner_outer, &inner_holes);
    let cap: Vec<Vec2> = inner_outer
        .into_iter()
        .chain(inner_holes.into_iter().flatten())
        .collect();
    for (z, normal) in [(half, Vec3::Z), (-half, Vec3::NEG_Z)] {
        let base = out.positions.len() as u32;
        for p in &cap {
            let flat = if grain == 0 { p.yx() } else { *p };
            out.vertex(p.extend(z), normal, flat + offset);
        }
        for t in &triangles {
            if z > 0.0 {
                out.triangle(base + t[0], base + t[1], base + t[2]);
            } else {
                out.triangle(base + t[0], base + t[2], base + t[1]);
            }
        }
    }
    out
}

/// The side wall of one ring with its rounded edges. Returns the ring moved into the material by the
/// bevel, where the flat faces start.
fn rim(out: &mut MeshData, ring: &[Vec2], half: f32, bevel: f32, offset: Vec2) -> Vec<Vec2> {
    let n = ring.len();
    let wall = half - bevel;
    let edge_normal = |i: usize| {
        let d = ring[(i + 1) % n] - ring[i];
        Vec2::new(d.y, -d.x).normalize_or_zero()
    };
    let soft = SOFT_ANGLE.to_radians().cos();
    // Per corner: the normal shared by both edges when they meet gently, and the way inwards.
    let corners: Vec<(Option<Vec2>, Vec2)> = (0..n)
        .map(|i| {
            let (before, after) = (edge_normal((i + n - 1) % n), edge_normal(i));
            let miter = (before + after).normalize_or(after);
            let inward = -miter * (bevel / miter.dot(after).max(0.5));
            ((before.dot(after) > soft).then_some(miter), inward)
        })
        .collect();
    let steps: u32 = match bevel {
        b if b <= 0.0 => 0,
        b if b < 0.35 => 1,
        _ => 2,
    };
    // Rows across the edge: (how far in, z, how much the normal has turned toward the face).
    let mut rows: Vec<(f32, f32, f32)> = Vec::new();
    for k in 0..=steps {
        let angle = std::f32::consts::FRAC_PI_2 * (1.0 - k as f32 / steps.max(1) as f32);
        if steps > 0 {
            rows.push((1.0 - angle.cos(), -(wall + bevel * angle.sin()), -angle));
        }
    }
    rows.push((0.0, -wall, 0.0));
    rows.push((0.0, wall, 0.0));
    for k in 0..=steps {
        let angle = std::f32::consts::FRAC_PI_2 * k as f32 / steps.max(1) as f32;
        if steps > 0 {
            rows.push((1.0 - angle.cos(), wall + bevel * angle.sin(), angle));
        }
    }
    rows.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-6);
    let mut along = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let flat = edge_normal(i);
        let length = ring[i].distance(ring[j]);
        let base = out.positions.len() as u32;
        for &(inset, z, tilt) in &rows {
            for (corner, v) in [(i, along), (j, along + length)] {
                let side = corners[corner].0.unwrap_or(flat);
                let normal = side.extend(0.0) * tilt.cos() + Vec3::Z * tilt.sin();
                let at = ring[corner] + corners[corner].1 * inset;
                out.vertex(at.extend(z), normal, Vec2::new(z, v) + offset);
            }
        }
        for row in 0..rows.len() as u32 - 1 {
            let a = base + row * 2;
            out.triangle(a, a + 1, a + 3);
            out.triangle(a, a + 3, a + 2);
        }
        along += length;
    }
    (0..n).map(|i| ring[i] + corners[i].1).collect()
}
