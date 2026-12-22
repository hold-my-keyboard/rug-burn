//! Turning cross-sections into surfaces: along a path, around an axis, and as flat caps.

use super::poly;
use super::profile::Profile;
use crate::mesh::MeshData;
use bevy::prelude::*;

/// A place along a path: where the section sits and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub pos: Vec3,
    /// The section's `x` axis.
    pub right: Vec3,
    /// The section's `y` axis.
    pub up: Vec3,
    /// Distance along the path in centimetres, for texture coordinates.
    pub s: f32,
}

impl Frame {
    /// The way the path runs: `right` x `up`.
    pub fn forward(&self) -> Vec3 {
        self.right.cross(self.up)
    }

    pub fn point(&self, p: Vec2) -> Vec3 {
        self.pos + self.right * p.x + self.up * p.y
    }

    pub fn direction(&self, d: Vec2) -> Vec3 {
        self.right * d.x + self.up * d.y
    }
}

/// Sweeps one section along the frames. Faces point where the profile's normals point.
pub fn sweep(out: &mut MeshData, profile: &Profile, frames: &[Frame]) {
    let profiles: Vec<&Profile> = frames.iter().map(|_| profile).collect();
    sweep_varying(out, &profiles, frames);
}

/// Like [`sweep`] with a different section at every frame; all must have the same number of points.
pub fn sweep_varying(out: &mut MeshData, profiles: &[&Profile], frames: &[Frame]) {
    if frames.len() < 2 || profiles.len() != frames.len() {
        return;
    }
    let count = profiles[0].points.len();
    if count < 2 || profiles.iter().any(|p| p.points.len() != count) {
        return;
    }
    let base = out.positions.len() as u32;
    for (profile, frame) in profiles.iter().zip(frames) {
        for point in &profile.points {
            out.vertex(
                frame.point(point.p),
                frame.direction(point.n).normalize_or_zero(),
                Vec2::new(point.u, frame.s),
            );
        }
    }
    let row = count as u32;
    for i in 0..frames.len() as u32 - 1 {
        for j in 0..row - 1 {
            // Rows are consecutive frames; (a, b, c, d) go round the quad counter-clockwise seen
            // from outside.
            let a = base + i * row + j;
            let (b, c, d) = (a + 1, a + row + 1, a + row);
            for tri in [[a, b, c], [a, c, d]] {
                let [p, q, r] = tri.map(|k| out.positions[k as usize]);
                if (q - p).cross(r - p).length_squared() > 1e-14 {
                    out.triangle(tri[0], tri[1], tri[2]);
                }
            }
        }
    }
}

/// A flat lid made from the ring of a closed profile, standing at a frame and looking along (or
/// against) the path.
pub fn cap(out: &mut MeshData, ring: &[Vec2], frame: &Frame, facing_forward: bool) {
    let triangles = poly::triangulate(&[ring]);
    let forward = frame.forward();
    let normal = if facing_forward { forward } else { -forward };
    let base = out.positions.len() as u32;
    for p in ring {
        out.vertex(frame.point(*p), normal, *p);
    }
    for t in triangles {
        if facing_forward {
            out.triangle(base + t[0], base + t[1], base + t[2]);
        } else {
            out.triangle(base + t[0], base + t[2], base + t[1]);
        }
    }
}

/// A bar with this section, straight along `Z` from the first row to the last, with both ends closed.
/// Extra rows in between let it be bent afterwards.
pub fn sweep_ring(profile: &Profile, rows: &[f32]) -> MeshData {
    let mut out = MeshData::default();
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return out;
    };
    let frame = |z: f32| Frame {
        pos: Vec3::Z * z,
        right: Vec3::X,
        up: Vec3::Y,
        s: z,
    };
    let frames: Vec<Frame> = rows.iter().map(|z| frame(*z)).collect();
    sweep(&mut out, profile, &frames);
    let outline = profile.outline();
    cap(&mut out, &outline, &frame(*first), false);
    cap(&mut out, &outline, &frame(*last), true);
    out
}

/// Turns the section around the `Y` axis (`x` is the distance from it). `reference_radius` sets
/// how far one turn counts for texture coordinates. Sections that touch the axis must not run
/// along it.
pub fn revolve(profile: &Profile, segments: u32, reference_radius: f32) -> MeshData {
    revolve_arc(
        profile,
        segments,
        0.0,
        std::f32::consts::TAU,
        reference_radius,
    )
}

/// Like [`revolve`], for part of a turn from angle `from` to `to`.
pub fn revolve_arc(
    profile: &Profile,
    segments: u32,
    from: f32,
    to: f32,
    reference_radius: f32,
) -> MeshData {
    let n = segments.max(3);
    let frames: Vec<Frame> = (0..=n)
        .map(|k| {
            let a = from + (to - from) * k as f32 / n as f32;
            Frame {
                pos: Vec3::ZERO,
                right: Vec3::new(a.cos(), 0.0, a.sin()),
                up: Vec3::Y,
                s: a * reference_radius,
            }
        })
        .collect();
    let mut out = MeshData::default();
    sweep(&mut out, profile, &frames);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::check::analyze;
    use crate::toys::geom::poly::rounded_rect;

    #[test]
    fn a_turned_cylinder_is_closed_and_outward() {
        let ring = rounded_rect(Vec2::new(0.0, 0.0), Vec2::new(2.0, 3.0), 0.3, 3);
        let mesh = revolve(&Profile::ring(&ring), 24, 2.0);
        let report = analyze(&mesh);
        assert!(report.watertight(), "{report:?}");
        assert!(report.volume > 0.0, "{report:?}");
        // pi r^2 h, a bit less for the rounded rim.
        assert!((report.volume - 37.7).abs() < 3.0, "{report:?}");
    }

    #[test]
    fn a_swept_bar_with_caps_is_closed() {
        let section = Profile::ring(&rounded_rect(
            Vec2::new(-1.0, -0.5),
            Vec2::new(1.0, 0.5),
            0.2,
            2,
        ));
        let frames: Vec<Frame> = (0..8)
            .map(|i| {
                let a = i as f32 * 0.1;
                Frame {
                    pos: Vec3::new(a.cos() * 10.0, 0.0, a.sin() * 10.0),
                    right: Vec3::new(a.cos(), 0.0, a.sin()),
                    up: Vec3::Y,
                    s: i as f32,
                }
            })
            .collect();
        let mut mesh = MeshData::default();
        sweep(&mut mesh, &section, &frames);
        let outline = section.outline();
        cap(&mut mesh, &outline, &frames[0], false);
        cap(&mut mesh, &outline, &frames[7], true);
        let report = analyze(&mesh);
        assert!(report.watertight(), "{report:?}");
        assert!(report.volume > 0.0, "{report:?}");
    }
}
