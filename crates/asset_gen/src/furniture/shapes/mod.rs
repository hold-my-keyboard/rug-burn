//! The shapes furniture is made of.
//!
//! Every function returns [`MeshData`] with UVs in centimetres along the surface. Wood has its grain
//! along V, so V follows a board, a moulding or a turned leg, and lies across at cut ends.

mod extrude;
mod loft;
mod polygon;
mod round;
mod sheet;
mod slab;
mod sweep;

pub use extrude::{extrude, extrude_with_holes};
pub use loft::{loft, squircle, walked};
pub use polygon::{arc, circle, rect, rounded_rect, shifted, signed_area};
pub use round::{ball, cylinder, cylinder_along, cylinder_profile, smooth, torus, turned, washer};
pub use sheet::sheet;
pub use slab::{NX, NY, NZ, PX, PY, PZ, longest_axis, raised_field, slab};
pub use sweep::{arc_path, coil, moulding, spline, tube};

use crate::mesh::MeshData;
use bevy::prelude::*;

/// Shifts every UV, so two boards cut from one texture show different grain.
pub fn shift_uv(mesh: &mut MeshData, by: Vec2) {
    for uv in &mut mesh.uvs {
        *uv += by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::check::faces_outward;
    use std::f32::consts::PI;

    #[test]
    fn slab_has_its_size_and_faces_outward() {
        for radius in [0.0, 0.3, 0.8] {
            let mesh = slab(Vec3::new(5.0, 1.0, 2.0), radius, 0, Vec2::ZERO, 0);
            let (lo, hi) = mesh.bounds().unwrap();
            assert!((hi - Vec3::new(5.0, 1.0, 2.0)).length() < 1e-3, "{hi}");
            assert!((lo + hi).length() < 1e-3);
            faces_outward(&mesh).unwrap();
        }
    }

    #[test]
    fn grain_runs_along_the_board() {
        let mesh = slab(Vec3::new(10.0, 1.0, 3.0), 0.0, 0, Vec2::ZERO, 0);
        let corners = mesh.positions.iter().zip(&mesh.normals).zip(&mesh.uvs);
        for ((p, _), uv) in corners.filter(|((_, n), _)| n.y > 0.9) {
            assert!((uv.y - p.x).abs() < 1e-4 && (uv.x - p.z).abs() < 1e-4);
        }
    }

    #[test]
    fn skipped_faces_are_left_out() {
        let all = slab(Vec3::ONE, 0.0, 0, Vec2::ZERO, 0).triangle_count();
        let some = slab(Vec3::ONE, 0.0, 0, Vec2::ZERO, NY | NZ).triangle_count();
        assert_eq!(all - some, 4);
    }

    #[test]
    fn extrusions_are_closed_and_outward() {
        let outline = rounded_rect(Vec2::new(4.0, 2.0), 1.0, 4);
        let hole = circle(Vec2::new(1.0, 0.0), 0.8, 12);
        for bevel in [0.0, 0.2, 0.4] {
            let mesh = extrude_with_holes(
                &outline,
                std::slice::from_ref(&hole),
                1.0,
                bevel,
                0,
                Vec2::ZERO,
            );
            let (lo, hi) = mesh.bounds().unwrap();
            assert!((hi.z - 0.5).abs() < 1e-4 && (lo.z + 0.5).abs() < 1e-4);
            assert!((hi.x - 4.0).abs() < 1e-3, "{hi}");
            faces_outward(&mesh).unwrap();
        }
    }

    #[test]
    fn long_and_round_things_face_outward() {
        let path = arc_path(Vec3::ZERO, 3.0, 0.0, PI, 12);
        let shapes = [
            ("tube", tube(&path, &[0.3], 8, true)),
            ("ball", ball(1.0, 16, 8)),
            ("cylinder", cylinder(1.0, 2.0, 0.2, 16)),
            ("sharp cylinder", cylinder(1.0, 2.0, 0.0, 16)),
            ("torus", torus(2.0, 0.3, 8, 24)),
            ("washer", washer(2.0, 1.0, 0.5, 0.1, 16)),
            ("coil", coil(Vec3::ZERO, Vec3::Y * 4.0, 1.0, 0.1, 6.0, 10)),
            (
                "field",
                raised_field(Vec2::new(3.0, 5.0), 1.0, 0.5, 1, Vec2::ZERO),
            ),
        ];
        for (name, mesh) in shapes {
            faces_outward(&mesh).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn mouldings_turn_corners_cleanly() {
        let profile = rect(Vec2::ZERO, Vec2::new(1.0, 2.0));
        let square = [
            Vec3::new(5.0, 0.0, 5.0),
            Vec3::new(5.0, 0.0, -5.0),
            Vec3::new(-5.0, 0.0, -5.0),
            Vec3::new(-5.0, 0.0, 5.0),
        ];
        let ring = moulding(&profile, &square, Vec3::Y, true, Vec2::ZERO);
        faces_outward(&ring).unwrap();
        // Running counter-clockwise seen from above, the profile points into the square.
        let (lo, hi) = ring.bounds().unwrap();
        assert!((hi - Vec3::new(5.0, 2.0, 5.0)).length() < 1e-3, "{lo} {hi}");
        let open = moulding(&profile, &square, Vec3::Y, false, Vec2::ZERO);
        faces_outward(&open).unwrap();
        assert!(open.triangle_count() < ring.triangle_count());
    }

    #[test]
    fn sheets_are_closed() {
        let mesh = sheet(8, 6, 0.2, Vec2::new(4.0, 3.0), |u, v| {
            Vec3::new(u * 4.0, (u * 3.0).sin() * 0.4, -v * 3.0)
        });
        faces_outward(&mesh).unwrap();
        let (lo, hi) = mesh.bounds().unwrap();
        assert!(hi.x - lo.x > 3.9 && hi.z - lo.z > 2.9);
    }
}
