//! Skins over closed rings: seats, shades, housings, anything round that is not a circle.

use crate::mesh::MeshData;
use bevy::prelude::*;

/// A skin over `rings`, each with the same number of points going once around (from `+X` toward `+Z`
/// when the skin's outside is reached from below, like a lathe profile). A ring listed twice makes a
/// hard edge. A ring of radius 0 closes an end. `uv` maps the index of a point on its ring (from 0 to
/// the count, where the last is the first again) and its position to the texture.
pub fn loft(rings: &[Vec<Vec3>], uv: impl Fn(usize, Vec3) -> Vec2) -> MeshData {
    let mut out = MeshData::default();
    let Some(count) = rings.first().map(Vec::len) else {
        return out;
    };
    if count < 3 || rings.iter().any(|r| r.len() != count) {
        return out;
    }
    let last = rings.len() - 1;
    let same = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).all(|(p, q)| p.distance(*q) < 1e-5);
    for (i, ring) in rings.iter().enumerate() {
        let below = &rings[i.saturating_sub(1)];
        let above = &rings[(i + 1).min(last)];
        for k in 0..=count {
            let at = k % count;
            let around = ring[(at + 1) % count] - ring[(at + count - 1) % count];
            let up = above[at] - below[at];
            // At a closed end the ring has no direction of its own: take the neighbour's.
            let around = if around.length() > 1e-5 {
                around
            } else {
                let next = if i == 0 { above } else { below };
                next[(at + 1) % count] - next[(at + count - 1) % count]
            };
            let normal = up.cross(around).normalize_or(Vec3::Y);
            out.vertex(ring[at], normal, uv(k, ring[at]));
        }
    }
    let row = count as u32 + 1;
    for i in 0..last as u32 {
        let (low, high) = (&rings[i as usize], &rings[i as usize + 1]);
        if same(low, high) {
            continue;
        }
        for k in 0..count as u32 {
            let a = i * row + k;
            let (p, q) = (k as usize, (k as usize + 1) % count);
            if low[p].distance(low[q]) > 1e-5 {
                out.triangle(a, a + row, a + 1);
            }
            if high[p].distance(high[q]) > 1e-5 {
                out.triangle(a + 1, a + row, a + row + 1);
            }
        }
    }
    out
}

/// Points once around a rounded rectangle in the XZ plane: `power` 2 is an ellipse, 4 to 8 a box with
/// round corners.
pub fn squircle(half: Vec2, power: f32, count: usize) -> Vec<Vec2> {
    (0..count)
        .map(|k| {
            let (sin, cos) = (k as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
            let r = (cos.abs().powf(power) + sin.abs().powf(power)).powf(-1.0 / power);
            Vec2::new(cos, sin) * r * half
        })
        .collect()
}

/// Length around a closed outline up to each point, with the whole length at the end: the `u` of a skin
/// whose rings follow this outline.
pub fn walked(outline: &[Vec2]) -> Vec<f32> {
    let mut sum = 0.0;
    let mut out = vec![0.0];
    for i in 0..outline.len() {
        sum += outline[i].distance(outline[(i + 1) % outline.len()]);
        out.push(sum);
    }
    out
}
