//! Boxes whose sides carry relief: the rounded edges as one mesh, and a frame for each flat side.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// One flat side of a box.
#[derive(Clone, Copy, Debug)]
pub struct Side {
    /// Carries a panel drawn in the `XY` plane, facing `+Z`, to this side. The panel's `z` is the distance
    /// from the middle of the box.
    pub turn: Transform,
    /// Half size of the flat area.
    pub half: Vec2,
    /// Distance of the side from the middle of the box.
    pub z: f32,
}

/// Which side is where in the result of [`sides`].
pub const FRONT: usize = 0;
pub const BACK: usize = 1;
pub const RIGHT: usize = 2;
pub const LEFT: usize = 3;
pub const TOP: usize = 4;
pub const BOTTOM: usize = 5;

/// The sides of a box with rounded edges, centred on the origin: `+Z`, `-Z`, `+X`, `-X`, `+Y`, `-Y`.
pub fn sides(half: Vec3, radius: f32) -> [Side; 6] {
    let flat = half - Vec3::splat(radius);
    let side = |turn: Quat, x: f32, y: f32, z: f32| Side {
        turn: Transform::from_rotation(turn),
        half: Vec2::new(x, y),
        z,
    };
    [
        side(Quat::IDENTITY, flat.x, flat.y, half.z),
        side(Quat::from_rotation_y(PI), flat.x, flat.y, half.z),
        side(Quat::from_rotation_y(FRAC_PI_2), flat.z, flat.y, half.x),
        side(Quat::from_rotation_y(-FRAC_PI_2), flat.z, flat.y, half.x),
        side(Quat::from_rotation_x(-FRAC_PI_2), flat.x, flat.z, half.y),
        side(Quat::from_rotation_x(FRAC_PI_2), flat.x, flat.z, half.y),
    ]
}

/// A rectangle with extra points along its sides, to fit against a [`cage`] with as many `pieces`.
pub fn split_rect(half: Vec2, pieces: u32) -> Vec<Vec2> {
    let corners = [
        Vec2::new(-half.x, -half.y),
        Vec2::new(half.x, -half.y),
        half,
        Vec2::new(-half.x, half.y),
    ];
    (0..4)
        .flat_map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            (0..pieces).map(move |k| a.lerp(b, k as f32 / pieces as f32))
        })
        .collect()
}

/// The rounded edges and corners of a box without its flat sides, centred on the origin. Edges have
/// `pieces` rows along their length, so they can be dented; `rounding` counts the rows of an eighth of a turn.
pub fn cage(half: Vec3, radius: f32, rounding: u32, pieces: u32) -> MeshData {
    let mut out = MeshData::default();
    let inner = half - Vec3::splat(radius);
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    // Rows across a face: the rounded border, steps along the flat part, the other border.
    let line = |inner: f32| {
        let bend = |i: u32| FRAC_PI_4 * i as f32 / rounding as f32;
        let mut rows: Vec<(f32, f32)> = (0..=rounding).rev().map(|i| (-inner, -bend(i))).collect();
        rows.extend((1..pieces).map(|i| (inner * (2.0 * i as f32 / pieces as f32 - 1.0), 0.0)));
        rows.extend((0..=rounding).map(|i| (inner, bend(i))));
        rows
    };
    for (normal, u_axis, v_axis) in faces {
        let (iu, iv, height) = (
            inner.dot(u_axis.abs()),
            inner.dot(v_axis.abs()),
            inner.dot(normal.abs()),
        );
        let (us, vs) = (line(iu), line(iv));
        let base = out.positions.len() as u32;
        for &(v, av) in &vs {
            for &(u, au) in &us {
                let direction = (normal + u_axis * au.tan() + v_axis * av.tan()).normalize();
                let position = u_axis * u + v_axis * v + normal * height + direction * radius;
                let uv = Vec2::new(position.dot(u_axis), position.dot(v_axis));
                out.vertex(position, direction, uv);
            }
        }
        let row = us.len() as u32;
        let border = |i: u32, count: u32| i < rounding || i + rounding >= count - 1;
        for j in 0..vs.len() as u32 - 1 {
            for i in 0..row - 1 {
                if border(i, row) || border(j, vs.len() as u32) {
                    let a = base + j * row + i;
                    out.triangle(a, a + 1, a + row + 1);
                    out.triangle(a, a + row + 1, a + row);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::geom::carve::face;

    #[test]
    fn a_cage_with_plain_sides_is_a_closed_box() {
        let half = Vec3::new(3.0, 1.0, 2.0);
        let mut mesh = cage(half, 0.2, 2, 3);
        for side in sides(half, 0.2) {
            let mut panel = MeshData::default();
            face(&mut panel, &split_rect(side.half, 3), &[], side.z, true);
            mesh.append(&panel, side.turn);
        }
        let report = analyze(&mesh);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.volume - 47.0).abs() < 1.0, "{report:?}");
        assert!((report.size() - half * 2.0).length() < 1e-3);
    }
}
