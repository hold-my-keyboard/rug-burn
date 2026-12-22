//! The small geometry kit the running gear is built from: solids of revolution, extruded outlines
//! with rounded edges, and the checks the tests run on them.
//!
//! Everything is plain triangle data in a [`MeshData`]. Solids of revolution carry exact normals.
//! Everything else goes through [`finish`], which welds the corners and works out smooth normals with
//! a crease angle, so rounded edges made of a few steps look round and real edges stay sharp.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

/// One point of a profile that is turned around the X axis: the distance from the axis and the
/// position along it. `hard` keeps a crisp edge instead of smoothing over the point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rp {
    pub r: f32,
    pub a: f32,
    pub hard: bool,
}

/// A cross section, walked counter-clockwise with `r` to the right and `a` up, so the solid is on the
/// left and the outside on the right.
#[derive(Clone, Debug, Default)]
pub struct Profile(pub Vec<Rp>);

impl Profile {
    pub fn new() -> Self {
        Self::default()
    }

    fn push(mut self, r: f32, a: f32, hard: bool) -> Self {
        if let Some(last) = self.0.last_mut()
            && (last.r - r).abs() + (last.a - a).abs() < 1e-5
        {
            last.hard |= hard;
            return self;
        }
        self.0.push(Rp { r, a, hard });
        self
    }

    /// A point on a smooth stretch.
    pub fn to(self, r: f32, a: f32) -> Self {
        self.push(r, a, false)
    }

    /// A point with a crisp edge.
    pub fn corner(self, r: f32, a: f32) -> Self {
        self.push(r, a, true)
    }

    /// An arc around `(cr, ca)`, angles in degrees from the `r` axis towards the `a` axis.
    pub fn arc(mut self, cr: f32, ca: f32, radius: f32, from: f32, to: f32, steps: u32) -> Self {
        let steps = steps.max(1);
        for i in 0..=steps {
            let t = (from + (to - from) * i as f32 / steps as f32).to_radians();
            self = self.push(cr + radius * t.cos(), ca + radius * t.sin(), false);
        }
        self
    }

    /// Closes the loop back to the first point.
    pub fn close(mut self) -> Self {
        if let Some(first) = self.0.first().copied() {
            self = self.push(first.r, first.a, first.hard);
        }
        self
    }

    pub fn revolve(&self, segments: u32) -> MeshData {
        revolve(&self.0, segments)
    }
}

/// Turns a profile around the X axis. Angle zero is straight up, `+Y`.
pub fn revolve(profile: &[Rp], segments: u32) -> MeshData {
    let mut out = MeshData::default();
    let n = profile.len();
    if n < 2 {
        return out;
    }
    let segments = segments.max(3);
    let tolerance = 1e-6;
    // Outward direction of every segment in the (r, a) plane.
    let normals: Vec<Vec2> = profile
        .windows(2)
        .map(|w| {
            Vec2::new(w[1].r - w[0].r, w[1].a - w[0].a)
                .try_normalize()
                .map_or(Vec2::ZERO, |d| Vec2::new(d.y, -d.x))
        })
        .collect();
    let mut along = vec![0.0f32; n];
    for i in 1..n {
        along[i] =
            along[i - 1] + (profile[i].r - profile[i - 1].r).hypot(profile[i].a - profile[i - 1].a);
    }
    let closed = n > 2
        && (profile[0].r - profile[n - 1].r).abs() + (profile[0].a - profile[n - 1].a).abs()
            < tolerance;
    let mut starts = vec![0u32; n];
    let mut ends = vec![0u32; n];
    for i in 0..n {
        let before = if i > 0 {
            Some(normals[i - 1])
        } else if closed {
            Some(normals[n - 2])
        } else {
            None
        };
        let after = if i + 1 < n {
            Some(normals[i])
        } else if closed {
            Some(normals[0])
        } else {
            None
        };
        let (into, outof) = match (before, after) {
            (Some(b), Some(a)) if !profile[i].hard => {
                let middle = (b + a).try_normalize().unwrap_or(a);
                (middle, middle)
            }
            (b, a) => (b.or(a).unwrap_or(Vec2::Y), a.or(b).unwrap_or(Vec2::Y)),
        };
        let first = ring(&mut out, profile[i], outof, along[i], segments);
        starts[i] = first;
        ends[i] = if (into - outof).length_squared() < 1e-10 {
            first
        } else {
            ring(&mut out, profile[i], into, along[i], segments)
        };
    }
    for i in 0..n - 1 {
        if normals[i] == Vec2::ZERO {
            continue;
        }
        for j in 0..segments {
            let (a0, b0) = (starts[i] + j, ends[i + 1] + j);
            if profile[i].r > tolerance {
                out.triangle(a0, a0 + 1, b0);
            }
            if profile[i + 1].r > tolerance {
                out.triangle(a0 + 1, b0 + 1, b0);
            }
        }
    }
    out
}

fn ring(out: &mut MeshData, p: Rp, normal: Vec2, along: f32, segments: u32) -> u32 {
    let first = out.positions.len() as u32;
    for j in 0..=segments {
        let phi = j as f32 / segments as f32 * TAU;
        let (s, c) = phi.sin_cos();
        out.vertex(
            Vec3::new(p.a, p.r * c, p.r * s),
            Vec3::new(normal.y, normal.x * c, normal.x * s),
            Vec2::new(phi * p.r, along),
        );
    }
    first
}

/// A plain cylinder around X from `a0` to `a1`.
pub fn cylinder(radius: f32, a0: f32, a1: f32, segments: u32) -> MeshData {
    revolve(
        &Profile::new()
            .corner(0.0, a0)
            .corner(radius, a0)
            .corner(radius, a1)
            .corner(0.0, a1)
            .close()
            .0,
        segments,
    )
}

/// Walks a closed outline once around: distance of every vertex from the first.
fn perimeter(outline: &[Vec2]) -> Vec<f32> {
    let mut along = vec![0.0; outline.len() + 1];
    for i in 0..outline.len() {
        along[i + 1] = along[i] + outline[i].distance(outline[(i + 1) % outline.len()]);
    }
    along
}

/// The outline moved inwards by `d` (outwards when negative). Sharp corners are clipped to a few
/// times `d` so thin spikes do not shoot off.
pub fn inset(outline: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = outline.len();
    (0..n)
        .map(|i| {
            let (a, b, c) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            let e1 = (b - a).normalize_or_zero();
            let e2 = (c - b).normalize_or_zero();
            // Inward normals of a counter-clockwise outline point left.
            let n1 = Vec2::new(-e1.y, e1.x);
            let n2 = Vec2::new(-e2.y, e2.x);
            let k = 1.0 + n1.dot(n2);
            if k < 0.25 {
                b + (n1 + n2).normalize_or_zero() * d * 2.0
            } else {
                b + (n1 + n2) / k * d
            }
        })
        .collect()
}

/// Splits a simple counter-clockwise polygon into triangles (ear clipping).
pub fn triangulate(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut rest: Vec<usize> = (0..n).collect();
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let mut guard = 0;
    while rest.len() > 3 && guard < n * n {
        guard += 1;
        let m = rest.len();
        let mut clipped = false;
        for k in 0..m {
            let (i, j, l) = (rest[(k + m - 1) % m], rest[k], rest[(k + 1) % m]);
            if cross(poly[i], poly[j], poly[l]) <= 1e-9 {
                continue;
            }
            let inside = rest.iter().any(|&q| {
                q != i && q != j && q != l && {
                    let p = poly[q];
                    cross(poly[i], poly[j], p) >= -1e-9
                        && cross(poly[j], poly[l], p) >= -1e-9
                        && cross(poly[l], poly[i], p) >= -1e-9
                }
            });
            if !inside {
                out.push([i, j, l]);
                rest.remove(k);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // A degenerate sliver: drop the flattest corner so the loop always ends.
            rest.remove(0);
        }
    }
    if rest.len() == 3 {
        out.push([rest[0], rest[1], rest[2]]);
    }
    out
}

/// An outline (counter-clockwise, in the XY plane) standing from `z0` to `z1`, with the edges
/// rounded by `bevel` in `steps` steps. Normals still need [`finish`].
pub fn extrude(outline: &[Vec2], z0: f32, z1: f32, bevel: f32, steps: u32) -> MeshData {
    let mut out = MeshData::default();
    let n = outline.len();
    if n < 3 {
        return out;
    }
    let b = bevel.min((z1 - z0) * 0.5).max(0.0);
    let steps = if b > 1e-5 { steps.max(1) } else { 0 };
    // Layers from the bottom up: how far the outline is pulled in, and the height.
    let mut layers: Vec<(f32, f32)> = Vec::new();
    if steps == 0 {
        layers.extend([(0.0, z0), (0.0, z1)]);
    } else {
        for k in 0..=steps {
            let t = FRAC_PI_2 * (1.0 - k as f32 / steps as f32);
            layers.push((b * (1.0 - t.cos()), z0 + b - b * t.sin()));
        }
        for k in 0..=steps {
            let t = FRAC_PI_2 * (k as f32 / steps as f32);
            layers.push((b * (1.0 - t.cos()), z1 - b + b * t.sin()));
        }
    }
    let along = perimeter(outline);
    let mut rows: Vec<u32> = Vec::new();
    for &(pull, z) in &layers {
        let line = if pull > 0.0 {
            inset(outline, pull)
        } else {
            outline.to_vec()
        };
        rows.push(out.positions.len() as u32);
        for (i, p) in line.iter().enumerate() {
            out.vertex(p.extend(z), Vec3::Z, Vec2::new(along[i], z));
        }
        // The first point again, so the seam has its own UV.
        out.vertex(line[0].extend(z), Vec3::Z, Vec2::new(along[n], z));
    }
    for w in rows.windows(2) {
        for i in 0..n as u32 {
            let (a, b) = (w[0] + i, w[1] + i);
            out.triangle(a, a + 1, b + 1);
            out.triangle(a, b + 1, b);
        }
    }
    let (bottom, top) = (
        inset(outline, if steps > 0 { b } else { 0.0 }),
        inset(outline, if steps > 0 { b } else { 0.0 }),
    );
    for (cap, z, up) in [(bottom, z0, false), (top, z1, true)] {
        let base = out.positions.len() as u32;
        for p in &cap {
            out.vertex(p.extend(z), if up { Vec3::Z } else { Vec3::NEG_Z }, *p);
        }
        for [a, b, c] in triangulate(&cap) {
            let (a, b, c) = (base + a as u32, base + b as u32, base + c as u32);
            if up {
                out.triangle(a, b, c);
            } else {
                out.triangle(a, c, b);
            }
        }
    }
    out
}

/// An outline in the wheel plane (`x` up, `y` towards `+Z`) standing along the axle from `x0` to `x1`.
pub fn slab(outline: &[Vec2], x0: f32, x1: f32, bevel: f32, steps: u32) -> MeshData {
    let mut out = extrude(outline, x0, x1, bevel, steps);
    // A cyclic swap of the axes is a rotation, so the triangles keep facing outwards.
    for p in &mut out.positions {
        *p = Vec3::new(p.z, p.x, p.y);
    }
    out
}

/// A box with its edges cut off flat: 44 triangles. For parts that appear by the hundred.
pub fn chamfer_box(half: Vec3, chamfer: f32) -> MeshData {
    let c = chamfer.min(half.min_element() * 0.9);
    let outline = |x: f32, y: f32| {
        [
            Vec2::new(-x + c, -y),
            Vec2::new(x - c, -y),
            Vec2::new(x, -y + c),
            Vec2::new(x, y - c),
            Vec2::new(x - c, y),
            Vec2::new(-x + c, y),
            Vec2::new(-x, y - c),
            Vec2::new(-x, -y + c),
        ]
    };
    let mut out = MeshData::default();
    let rings = [
        (outline(half.x - c, half.y - c), -half.z),
        (outline(half.x, half.y), -half.z + c),
        (outline(half.x, half.y), half.z - c),
        (outline(half.x - c, half.y - c), half.z),
    ];
    for (ring, z) in &rings {
        for p in ring {
            out.vertex(p.extend(*z), Vec3::Z, Vec2::new(p.x + p.y, *z));
        }
    }
    for ring in 0..3u32 {
        for i in 0..8 {
            let (a, b) = (ring * 8 + i, ring * 8 + (i + 1) % 8);
            out.triangle(a, b, b + 8);
            out.triangle(a, b + 8, a + 8);
        }
    }
    for i in 1..7 {
        out.triangle(0, i + 1, i);
        out.triangle(24, 24 + i, 25 + i);
    }
    out
}

/// A rectangle with rounded corners, counter-clockwise.
pub fn rounded_rect_outline(half: Vec2, round: f32, steps: u32) -> Vec<Vec2> {
    let k = round.min(half.min_element() * 0.999).max(0.0);
    if k < 1e-5 {
        return vec![
            Vec2::new(-half.x, -half.y),
            Vec2::new(half.x, -half.y),
            Vec2::new(half.x, half.y),
            Vec2::new(-half.x, half.y),
        ];
    }
    let steps = steps.max(1);
    let mut out = Vec::new();
    for (corner, from) in [
        (Vec2::new(half.x - k, -half.y + k), -90.0f32),
        (Vec2::new(half.x - k, half.y - k), 0.0),
        (Vec2::new(-half.x + k, half.y - k), 90.0),
        (Vec2::new(-half.x + k, -half.y + k), 180.0),
    ] {
        for i in 0..=steps {
            let t = (from + 90.0 * i as f32 / steps as f32).to_radians();
            out.push(corner + Vec2::new(t.cos(), t.sin()) * k);
        }
    }
    out
}

/// Gives every vertex the number of its place: vertices closer than a hair get the same one. Copies
/// turned around the axle differ in the last digits, so rounding to a grid would miss some.
fn weld(positions: &[Vec3]) -> (Vec<u32>, usize) {
    const HAIR: f32 = 6e-5;
    // Hardly any two different points have the same distance along this odd direction.
    let along = Vec3::new(0.5427, 0.3181, 0.7774);
    let mut order: Vec<(f32, u32)> = positions
        .iter()
        .enumerate()
        .map(|(i, p)| (p.dot(along), i as u32))
        .collect();
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut place = vec![u32::MAX; positions.len()];
    let mut places = 0;
    for k in 0..order.len() {
        let (key, i) = order[k];
        if place[i as usize] == u32::MAX {
            place[i as usize] = places;
            places += 1;
        }
        let here = positions[i as usize];
        for &(other, j) in &order[k + 1..] {
            if other - key > HAIR {
                break;
            }
            if place[j as usize] == u32::MAX && positions[j as usize].distance(here) < HAIR {
                place[j as usize] = place[i as usize];
            }
        }
    }
    (place, places as usize)
}

/// Welds corners that share a place, works out smooth normals (faces closer than `crease` degrees
/// blend, sharper edges stay crisp) and drops triangles with no area.
///
/// Large faces count for more than small ones, so a flat face stays flat right up to its rounded edge
/// and the edge alone takes the whole turn.
pub fn finish(mesh: &MeshData, crease: f32) -> MeshData {
    let cos_crease = crease.to_radians().cos();
    let (place, places) = weld(&mesh.positions);
    let mut kept: Vec<[u32; 3]> = Vec::with_capacity(mesh.triangle_count());
    let mut face: Vec<Vec3> = Vec::with_capacity(mesh.triangle_count());
    let mut around: Vec<Vec<(u32, f32)>> = vec![Vec::new(); places];
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| place[i as usize]);
        if a == b || b == c || a == c {
            continue;
        }
        let p = t.map(|i| mesh.positions[i as usize]);
        let cross = (p[1] - p[0]).cross(p[2] - p[0]);
        let Some(normal) = cross.try_normalize() else {
            continue;
        };
        let index = face.len() as u32;
        face.push(normal);
        kept.push(*t);
        for c in 0..3 {
            let (here, a, b) = (p[c], p[(c + 1) % 3], p[(c + 2) % 3]);
            let angle = (a - here).angle_between(b - here);
            around[place[t[c] as usize] as usize].push((index, angle * cross.length()));
        }
    }
    let mut out = MeshData::default();
    // Corners of the welded mesh, by place, normal and texture position.
    let mut seen: HashMap<(u32, [i16; 3], [i32; 2]), u32> = HashMap::with_capacity(places * 2);
    for (index, t) in kept.iter().enumerate() {
        let corners = t.map(|v| {
            let v = v as usize;
            let mut sum = Vec3::ZERO;
            for &(other, weight) in &around[place[v] as usize] {
                if face[other as usize].dot(face[index]) >= cos_crease {
                    sum += face[other as usize] * weight;
                }
            }
            // The weights of small parts are tiny numbers, too tiny for `try_normalize`.
            let normal = (sum / sum.abs().max_element().max(f32::MIN_POSITIVE))
                .try_normalize()
                .unwrap_or(face[index]);
            let uv = mesh.uvs[v];
            let key = (
                place[v],
                (normal * 120.0).round().to_array().map(|v| v as i16),
                (uv * 200.0).round().to_array().map(|v| v as i32),
            );
            *seen
                .entry(key)
                .or_insert_with(|| out.vertex(mesh.positions[v], normal, uv))
        });
        out.triangle(corners[0], corners[1], corners[2]);
    }
    out
}

/// The volume a closed mesh holds. Positive when the triangles face outwards.
#[cfg(test)]
pub fn signed_volume(mesh: &MeshData) -> f32 {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// Edges that are not shared by exactly one triangle going each way. Zero for a closed surface.
#[cfg(test)]
pub fn open_edges(mesh: &MeshData) -> usize {
    let (place, _) = weld(&mesh.positions);
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let w = t.map(|i| place[i as usize]);
        if w[0] == w[1] || w[1] == w[2] || w[0] == w[2] {
            continue;
        }
        for c in 0..3 {
            *edges.entry((w[c], w[(c + 1) % 3])).or_default() += 1;
        }
    }
    edges
        .iter()
        .filter(|&(&(a, b), &count)| edges.get(&(b, a)) != Some(&count))
        .count()
}

/// The same shape for the other side of the vehicle: mirrored, with the triangles facing outwards.
pub fn mirror_x(mesh: &MeshData) -> MeshData {
    mesh.transformed(Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0)))
}

/// Copies a mesh `count` times around the X axis, the first copy unturned.
pub fn pattern(piece: &MeshData, count: u32, phase: f32) -> MeshData {
    let mut out = MeshData::default();
    for i in 0..count {
        let angle = phase + i as f32 / count as f32 * TAU;
        out.append(
            piece,
            Transform::from_rotation(Quat::from_rotation_x(angle)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revolved_and_extruded_solids_are_closed_and_face_outwards() {
        let tube = Profile::new()
            .corner(0.3, -0.5)
            .corner(1.0, -0.5)
            .to(1.1, 0.0)
            .corner(1.0, 0.5)
            .corner(0.3, 0.5)
            .close()
            .revolve(24);
        assert_eq!(open_edges(&tube), 0);
        assert!(signed_volume(&tube) > 0.0);
        let cylinder = cylinder(0.5, 0.0, 2.0, 16);
        assert_eq!(open_edges(&cylinder), 0);
        assert!(
            (signed_volume(&cylinder) - 0.5f32.powi(2) * std::f32::consts::PI * 2.0).abs() < 0.1
        );
        let star: Vec<Vec2> = (0..10)
            .map(|i| {
                let t = i as f32 / 10.0 * TAU;
                Vec2::new(t.cos(), t.sin()) * if i % 2 == 0 { 1.0 } else { 0.5 }
            })
            .collect();
        let solid = finish(&extrude(&star, -0.2, 0.2, 0.08, 3), 40.0);
        assert_eq!(open_edges(&solid), 0, "extruded star leaks");
        assert!(signed_volume(&solid) > 0.0);
        let mirrored = mirror_x(&solid);
        assert!(signed_volume(&mirrored) > 0.0 && open_edges(&mirrored) == 0);
    }

    #[test]
    fn ear_clipping_covers_a_concave_polygon_exactly() {
        let l_shape = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        let area: f32 = triangulate(&l_shape)
            .iter()
            .map(|t| (l_shape[t[1]] - l_shape[t[0]]).perp_dot(l_shape[t[2]] - l_shape[t[0]]) / 2.0)
            .sum();
        assert!((area - 3.0).abs() < 1e-4, "{area}");
    }
}
