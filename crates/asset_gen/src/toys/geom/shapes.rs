//! Ready-made bodies: turned parts, bars and plates with rounded edges. All stand on `y = 0`
//! with the axis along `+Y` unless said otherwise, and all are closed.

use super::poly::{self, offset_left, triangulate};
use super::profile::{Profile, rounded_corners};
use super::sweep::revolve;
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// A solid cylinder with rounded rims.
pub fn cylinder(radius: f32, height: f32, bevel: f32, segments: u32) -> MeshData {
    let b = bevel.min(radius * 0.9).min(height * 0.45);
    let ring = rounded_corners(
        &[
            (Vec2::new(0.0, 0.0), 0.0),
            (Vec2::new(radius, 0.0), b),
            (Vec2::new(radius, height), b),
            (Vec2::new(0.0, height), 0.0),
        ],
        true,
        2,
    );
    revolve(&Profile::ring(&ring), segments, radius)
}

/// A pipe, open at both ends, with rounded rims.
pub fn tube(outer: f32, inner: f32, height: f32, bevel: f32, segments: u32) -> MeshData {
    let b = bevel.min((outer - inner) * 0.45).min(height * 0.45);
    let ring = rounded_corners(
        &[
            (Vec2::new(inner, 0.0), b),
            (Vec2::new(outer, 0.0), b),
            (Vec2::new(outer, height), b),
            (Vec2::new(inner, height), b),
        ],
        true,
        2,
    );
    revolve(&Profile::ring(&ring), segments, outer)
}

/// A truncated cone: `bottom` radius at `y = 0`, `top` radius at `y = height`.
pub fn cone(bottom: f32, top: f32, height: f32, segments: u32) -> MeshData {
    let ring = [
        Vec2::new(0.0, 0.0),
        Vec2::new(bottom, 0.0),
        Vec2::new(top, height),
        Vec2::new(0.0, height),
    ];
    revolve(&Profile::ring(&ring), segments, bottom.max(top))
}

/// A sphere centred on the origin.
pub fn sphere(radius: f32, segments: u32) -> MeshData {
    let rings = (segments / 2).max(4);
    let points = poly::arc(Vec2::ZERO, radius, -FRAC_PI_2, FRAC_PI_2, rings);
    revolve(&Profile::line(&points), segments, radius)
}

/// A rod with round ends, `length` long in total, lying along `Y` and centred on the origin.
pub fn capsule(radius: f32, length: f32, segments: u32) -> MeshData {
    let half = (length / 2.0 - radius).max(0.0);
    let rings = (segments / 4).max(2);
    let mut points = poly::arc(Vec2::new(0.0, -half), radius, -FRAC_PI_2, 0.0, rings);
    points.extend(poly::arc(
        Vec2::new(0.0, half),
        radius,
        0.0,
        FRAC_PI_2,
        rings,
    ));
    revolve(&Profile::line(&points), segments, radius)
}

/// A ring like a doughnut, lying flat: `major` is the distance of the tube centre from the axis.
pub fn torus(major: f32, minor: f32, major_segments: u32, minor_segments: u32) -> MeshData {
    let ring = poly::circle(Vec2::new(major, 0.0), minor, minor_segments);
    revolve(&Profile::ring(&ring), major_segments, major)
}

/// A sharp box around the origin that hides just below carved sides. Panel and paint are separate meshes; when the
/// renderer simplifies them for the distance their borders part a little, and this keeps the gap from being a hole.
pub fn backing(half: Vec3) -> MeshData {
    let mut out = MeshData::default();
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let normal = Vec3::AXES[axis] * sign;
            let (u, v) = (
                Vec3::AXES[(axis + 1) % 3] * sign,
                Vec3::AXES[(axis + 2) % 3],
            );
            let corner = |a: f32, b: f32| (normal + u * a + v * b) * half;
            let corners =
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| corner(a, b));
            out.quad(corners, corners.map(|p| Vec2::new(p.dot(u), p.dot(v))));
        }
    }
    out
}

/// A flat shape pushed up from `z0` to `z1` with rounded edges: the outline is in the `XY`
/// plane, the top faces `+Z`. `bevel_top` and `bevel_bottom` are the radii of the rims.
/// `outline` goes counter-clockwise and `holes` clockwise; either is fixed if not.
pub fn extrude(
    outline: &[Vec2],
    holes: &[Vec<Vec2>],
    z0: f32,
    z1: f32,
    bevel_top: f32,
    bevel_bottom: f32,
    segments: u32,
) -> MeshData {
    let outer = poly::ccw(outline.to_vec());
    let holes: Vec<Vec<Vec2>> = holes.iter().cloned().map(poly::cw).collect();
    let height = z1 - z0;
    let (mut top, mut bottom) = (bevel_top.max(0.0), bevel_bottom.max(0.0));
    if top + bottom > height * 0.98 {
        let scale = height * 0.98 / (top + bottom);
        (top, bottom) = (top * scale, bottom * scale);
    }
    let mut out = MeshData::default();
    let steps = segments.max(1);
    // Layers from the bottom cap rim up the wall to the top cap rim: inset, height and the
    // sideways and upward parts of the normal.
    let mut layers: Vec<(f32, f32, f32, f32)> = Vec::new();
    if bottom > 0.0 {
        for k in 0..=steps {
            let phi = FRAC_PI_2 * (1.0 - k as f32 / steps as f32);
            layers.push((
                bottom * (1.0 - phi.cos()),
                z0 + bottom - bottom * phi.sin(),
                phi.cos(),
                -phi.sin(),
            ));
        }
    } else {
        layers.push((0.0, z0, 1.0, 0.0));
    }
    if top > 0.0 {
        for k in 0..=steps {
            let phi = FRAC_PI_2 * k as f32 / steps as f32;
            layers.push((
                top * (1.0 - phi.cos()),
                z1 - top + top * phi.sin(),
                phi.cos(),
                phi.sin(),
            ));
        }
    } else {
        layers.push((0.0, z1, 1.0, 0.0));
    }
    for ring in std::iter::once(&outer).chain(&holes) {
        wall(&mut out, ring, &layers);
    }
    // Caps: the rings pulled in by the rims.
    for (z, inset, up) in [(z1, top, true), (z0, bottom, false)] {
        let rings: Vec<Vec<Vec2>> = std::iter::once(&outer)
            .chain(&holes)
            .map(|r| {
                if inset > 0.0 {
                    offset_left(r, inset)
                } else {
                    r.clone()
                }
            })
            .collect();
        let refs: Vec<&[Vec2]> = rings.iter().map(Vec::as_slice).collect();
        let triangles = triangulate(&refs);
        let base = out.positions.len() as u32;
        let normal = if up { Vec3::Z } else { Vec3::NEG_Z };
        for p in rings.iter().flatten() {
            out.vertex(p.extend(z), normal, *p);
        }
        for t in triangles {
            if up {
                out.triangle(base + t[0], base + t[1], base + t[2]);
            } else {
                out.triangle(base + t[0], base + t[2], base + t[1]);
            }
        }
    }
    out
}

/// The side wall of one ring, through the layers of `extrude`.
fn wall(out: &mut MeshData, ring: &[Vec2], layers: &[(f32, f32, f32, f32)]) {
    let n = ring.len();
    if n < 3 || layers.len() < 2 {
        return;
    }
    let edge_normal = |i: usize| {
        let t = (ring[(i + 1) % n] - ring[i]).normalize_or_zero();
        Vec2::new(t.y, -t.x)
    };
    let crease = super::profile::CREASE.cos();
    // Entries run round the ring: (vertex, normal, distance along it).
    let mut entries: Vec<(usize, Vec2, f32)> = Vec::new();
    let mut along = 0.0;
    for i in 0..n {
        if i > 0 {
            along += ring[i].distance(ring[i - 1]);
        }
        let before = edge_normal((i + n - 1) % n);
        let after = edge_normal(i);
        if before.dot(after) < crease {
            entries.push((i, before, along));
            entries.push((i, after, along));
        } else {
            entries.push((i, (before + after).normalize_or(after), along));
        }
    }
    along += ring[0].distance(ring[n - 1]);
    let first = entries[0];
    entries.push((first.0, first.1, along));
    let rows = layers.len() as u32;
    let base = out.positions.len() as u32;
    for &(vertex, normal, u) in &entries {
        for &(inset, z, side, up) in layers {
            let position = offset_one(ring, vertex, inset);
            out.vertex(
                position.extend(z),
                (normal * side).extend(up).normalize_or_zero(),
                Vec2::new(u, z),
            );
        }
    }
    for e in 0..entries.len() - 1 {
        if entries[e].0 == entries[e + 1].0 {
            continue;
        }
        for r in 0..rows - 1 {
            let a = base + e as u32 * rows + r;
            let (b, c, d) = (a + 1, a + rows + 1, a + rows);
            // Counter-clockwise rings with their material on the left: the wall faces right.
            out.triangle(a, d, c);
            out.triangle(a, c, b);
        }
    }
}

fn offset_one(ring: &[Vec2], i: usize, distance: f32) -> Vec2 {
    if distance == 0.0 {
        return ring[i];
    }
    let n = ring.len();
    let prev = ring[(i + n - 1) % n];
    let next = ring[(i + 1) % n];
    let left = |d: Vec2| {
        let d = d.normalize_or_zero();
        Vec2::new(-d.y, d.x)
    };
    let (n0, n1) = (left(ring[i] - prev), left(next - ring[i]));
    ring[i] + (n0 + n1) / (1.0 + n0.dot(n1)).max(0.25) * distance
}

/// A flat plate lying on the floor, thickness up from `y = 0`. The outline reads like a map seen
/// from above: its `x` is world `x`, its `y` is world `-z`.
pub fn plate(outline: &[Vec2], holes: &[Vec<Vec2>], thickness: f32, bevel: f32) -> MeshData {
    let flat = extrude(outline, holes, 0.0, thickness, bevel, bevel * 0.4, 2);
    // `Z` becomes up, `Y` becomes backwards, so the outline reads like a map seen from above.
    flat.transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)))
}

/// A shallow dome (a lens): used for screw heads and pin heads. Base on `y = 0`.
pub fn dome(radius: f32, height: f32, segments: u32) -> MeshData {
    let rings = (segments / 3).max(3);
    let mut points = vec![Vec2::new(0.0, 0.0), Vec2::new(radius, 0.0)];
    // An ellipse quarter from the rim to the top.
    for k in 1..=rings {
        let a = FRAC_PI_2 * k as f32 / rings as f32;
        points.push(Vec2::new(radius * a.cos(), height * a.sin()));
    }
    revolve(&Profile::line_with(&points, 1.0), segments, radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::check::analyze;

    fn assert_solid(mesh: &MeshData, volume: f32, tolerance: f32) {
        let report = analyze(mesh);
        assert!(report.watertight(), "{report:?}");
        assert_eq!(report.flipped, 0, "{report:?}");
        assert!(
            (report.volume - volume).abs() < tolerance,
            "volume {} expected {volume}: {report:?}",
            report.volume
        );
    }

    #[test]
    fn turned_bodies_are_closed() {
        assert_solid(&cylinder(2.0, 3.0, 0.2, 32), 37.0, 2.0);
        assert_solid(&sphere(1.5, 32), 14.1, 0.6);
        assert_solid(&capsule(0.5, 3.0, 24), 0.785 * 2.0 + 4.19 * 0.125, 0.3);
        assert_solid(
            &torus(2.0, 0.5, 32, 12),
            2.0 * std::f32::consts::PI * 2.0 * std::f32::consts::PI * 0.25,
            0.7,
        );
        assert_solid(
            &tube(2.0, 1.5, 1.0, 0.1, 32),
            std::f32::consts::PI * (4.0 - 2.25),
            0.5,
        );
        assert_solid(
            &cone(2.0, 1.0, 2.0, 32),
            std::f32::consts::PI * 2.0 / 3.0 * (4.0 + 2.0 + 1.0),
            0.5,
        );
        assert_solid(&dome(1.0, 0.4, 24), 0.838, 0.1);
    }

    #[test]
    fn extruded_plates_with_holes_are_closed() {
        let outline = poly::rounded_rect(Vec2::new(-3.0, -2.0), Vec2::new(3.0, 2.0), 0.5, 3);
        let hole = poly::circle(Vec2::new(1.0, 0.0), 0.7, 16);
        let mesh = extrude(&outline, &[hole], 0.0, 0.6, 0.15, 0.1, 2);
        let report = analyze(&mesh);
        assert!(report.watertight(), "{report:?}");
        assert_eq!(report.flipped, 0, "{report:?}");
        // Roughly 12 x 4 area minus the hole, times the thickness.
        assert!(
            (report.volume - (23.2 - 1.5) * 0.6).abs() < 1.5,
            "{report:?}"
        );
    }

    #[test]
    fn a_backing_is_a_closed_box() {
        assert_solid(&backing(Vec3::new(1.0, 2.0, 3.0)), 48.0, 0.01);
    }

    #[test]
    fn sharp_cornered_plates_are_closed() {
        let outline = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 3.0),
            Vec2::new(0.0, 3.0),
        ];
        let mesh = extrude(&outline, &[], 0.0, 0.5, 0.0, 0.0, 1);
        assert_solid(&mesh, 3.0 * 4.0 * 0.5 * 0.5 + 3.0 * 0.5 * 0.5 + 0.0, 1.5);
        let flat = plate(&outline, &[], 0.5, 0.1);
        assert!(analyze(&flat).watertight());
    }
}
