//! Flat things lying on the floor with a soft edge: rugs, mats, puddles.

use crate::mesh::MeshData;
use bevy::prelude::*;

/// How the edge comes up from the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rim {
    /// Leaves the floor flat and arrives flat: cloth, pile.
    Soft,
    /// Stands up from the floor and rounds over: liquids.
    Round,
}

/// Rings between the outline and the flat top.
const RINGS: usize = 8;

/// A flat pad on the ground plane. `outline` runs counter-clockwise as seen from above and must be
/// star-shaped about the origin; the edge rises to `height` within `edge` units of it. UVs are in
/// centimetres. The normals are smooth all over.
pub fn pad(outline: &[Vec2], height: f32, edge: f32, rim: Rim) -> MeshData {
    let mut out = MeshData::default();
    let n = outline.len();
    if n < 3 {
        return out;
    }
    let inward: Vec<Vec2> = (0..n)
        .map(|i| {
            let (a, b) = (outline[(i + n - 1) % n], outline[(i + 1) % n]);
            // Outline is (x, z) seen from above, so inward is to the left in (x, -z).
            let along = (b - a).normalize_or(Vec2::X);
            let left = Vec2::new(along.y, -along.x);
            if left.dot(-outline[i]) >= 0.0 {
                left
            } else {
                -left
            }
        })
        .collect();
    // Height and slope at a share `t` of the way in.
    let profile = |t: f32| match rim {
        Rim::Soft => (t * t * (3.0 - 2.0 * t), 6.0 * t * (1.0 - t)),
        Rim::Round => {
            let h = (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt();
            (h, (1.0 - t) / h.max(0.12))
        }
    };
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let (h, slope) = profile(t);
        for (p, inward) in outline.iter().zip(&inward) {
            let at = *p + *inward * edge * t;
            let lean = slope * height / edge.max(0.01);
            let normal = Vec3::new(-inward.x * lean, 1.0, -inward.y * lean).normalize();
            out.vertex(Vec3::new(at.x, h * height, at.y), normal, at);
        }
    }
    let at = |ring: usize, i: usize| (ring * n + i % n) as u32;
    for ring in 0..RINGS {
        for i in 0..n {
            let (a, b) = (at(ring, i), at(ring, i + 1));
            let (c, d) = (at(ring + 1, i), at(ring + 1, i + 1));
            out.triangle(a, b, d);
            out.triangle(a, d, c);
        }
    }
    let middle = out.vertex(Vec3::Y * height, Vec3::Y, Vec2::ZERO);
    for i in 0..n {
        out.triangle(at(RINGS, i), at(RINGS, i + 1), middle);
    }
    out
}

/// A rectangle with round corners, in the order [`pad`] wants.
pub fn round_rectangle(half: Vec2, radius: f32) -> Vec<Vec2> {
    let r = radius.min(half.min_element());
    let corners = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let mut out = Vec::new();
    for (quarter, (x, z)) in corners.into_iter().enumerate() {
        let middle = (half - Vec2::splat(r)) * Vec2::new(x, z);
        for i in 0..=8 {
            let a = (quarter as f32 + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            out.push(middle + Vec2::new(a.cos(), -a.sin()) * r);
        }
    }
    out
}

/// A blob like spilled liquid: a circle that bulges here and there.
pub fn blob(radius: f32, bulge: f32, seed: u32) -> Vec<Vec2> {
    let phase = |k: u32| (seed.wrapping_mul(2_654_435_761).rotate_left(k * 7) % 6283) as f32 / 1e3;
    (0..72)
        .map(|i| {
            let a = i as f32 / 72.0 * std::f32::consts::TAU;
            let wave = (2.0 * a + phase(1)).sin() * 0.5
                + (3.0 * a + phase(2)).sin() * 0.35
                + (5.0 * a + phase(3)).sin() * 0.15;
            Vec2::new(a.cos(), -a.sin()) * radius * (1.0 + bulge * wave)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_look_up_and_lie_on_the_floor() {
        for (outline, rim) in [
            (round_rectangle(Vec2::new(60.0, 40.0), 9.0), Rim::Soft),
            (blob(13.0, 0.25, 3), Rim::Round),
        ] {
            let mesh = pad(&outline, 1.2, 4.0, rim);
            for t in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                let face = (b - a).cross(c - a);
                assert!(face.y >= -1e-4, "{rim:?}: a face looks down");
            }
            let (lo, hi) = mesh.bounds().unwrap();
            assert!(lo.y.abs() < 1e-6 && (hi.y - 1.2).abs() < 1e-6);
        }
    }
}
