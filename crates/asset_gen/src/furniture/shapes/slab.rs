//! The rounded board: what most furniture is made of.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;

/// Bits of the `skip` argument of [`slab`]: faces left out because something covers them.
pub const PX: u8 = 1 << 0;
pub const NX: u8 = 1 << 1;
pub const PY: u8 = 1 << 2;
pub const NY: u8 = 1 << 3;
pub const PZ: u8 = 1 << 4;
pub const NZ: u8 = 1 << 5;

/// The axes (0 = X, 1 = Y, 2 = Z) that U and V follow on the faces across `axis`, for wood with its
/// grain along `grain`.
fn texture_axes(axis: usize, grain: usize, half: Vec3) -> (usize, usize) {
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    if axis == grain {
        // A cut end: the lines run across the board, along its shorter side.
        if half[a] >= half[b] { (a, b) } else { (b, a) }
    } else if a == grain {
        (b, a)
    } else {
        (a, b)
    }
}

/// The index of the longest side, where the grain of a board runs.
pub fn longest_axis(half: Vec3) -> usize {
    if half.x >= half.y && half.x >= half.z {
        0
    } else if half.y >= half.z {
        1
    } else {
        2
    }
}

/// A box with rounded edges and corners, centred on the origin. `half` is the full half size
/// including the rounding. `offset` shifts the texture. Faces in `skip` are left out.
pub fn slab(half: Vec3, radius: f32, grain: usize, offset: Vec2, skip: u8) -> MeshData {
    let radius = radius.clamp(0.0, half.min_element() * 0.999);
    let segments: u32 = match radius {
        r if r < 0.005 => 0,
        r if r <= 0.35 => 1,
        r if r <= 0.9 => 2,
        _ => 3,
    };
    let inner = half - Vec3::splat(radius);
    let mut out = MeshData::default();
    for face in 0..6usize {
        if skip & (1 << face) != 0 {
            continue;
        }
        let axis = face / 2;
        let sign = if face % 2 == 0 { 1.0 } else { -1.0 };
        // Grid axes with a x b = the face normal, so triangles wind outwards.
        let (mut a, mut b) = ((axis + 1) % 3, (axis + 2) % 3);
        if sign < 0.0 {
            std::mem::swap(&mut a, &mut b);
        }
        let (u_axis, v_axis) = texture_axes(axis, grain, half);
        // Along one side: where the vertex sits on the inner box and how far its normal leans.
        let line = |t: usize| -> Vec<(f32, f32)> {
            if segments == 0 {
                return vec![(-inner[t], 0.0), (inner[t], 0.0)];
            }
            let step = |k: u32| k as f32 / segments as f32;
            let low = (0..=segments).map(|k| (-inner[t], -(1.0 - step(k)) * FRAC_PI_4));
            let high = (0..=segments).map(|k| (inner[t], step(k) * FRAC_PI_4));
            low.chain(high).collect()
        };
        let (along_a, along_b) = (line(a), line(b));
        let base = out.positions.len() as u32;
        for &(pb, lean_b) in &along_b {
            for &(pa, lean_a) in &along_a {
                let mut normal = Vec3::ZERO;
                normal[axis] = sign;
                normal[a] = lean_a.tan();
                normal[b] = lean_b.tan();
                let normal = normal.normalize();
                let mut at = Vec3::ZERO;
                at[axis] = sign * inner[axis];
                at[a] = pa;
                at[b] = pb;
                let position = at + normal * radius;
                let uv = Vec2::new(position[u_axis], position[v_axis]) + offset;
                out.vertex(position, normal, uv);
            }
        }
        let row = along_a.len() as u32;
        for j in 0..along_b.len() as u32 - 1 {
            for i in 0..row - 1 {
                let c = base + j * row + i;
                out.triangle(c, c + 1, c + row + 1);
                out.triangle(c, c + row + 1, c + row);
            }
        }
    }
    out
}

/// A raised field: a box whose front (toward `-Z`) slopes down to its edges, like a door panel.
/// `half` is the size at the back, `slope` how far the flat front stays from the edges, `rise` how
/// far it stands out. The back is at `z = 0`.
pub fn raised_field(half: Vec2, slope: f32, rise: f32, grain: usize, offset: Vec2) -> MeshData {
    let slope = slope.min(half.min_element() * 0.9);
    let inner = half - Vec2::splat(slope);
    let mut out = MeshData::default();
    let uv = |p: Vec3| {
        offset
            + if grain == 0 {
                Vec2::new(p.y, p.x)
            } else {
                Vec2::new(p.x, p.y)
            }
    };
    let mut quad = |c: [Vec3; 4]| out.quad(c, c.map(uv));
    let corner = |sx: f32, sy: f32, r: Vec2, z: f32| Vec3::new(sx * r.x, sy * r.y, z);
    let ring = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    quad(ring.map(|(x, y)| corner(x, y, inner, -rise)));
    for k in 0..4 {
        let ((x0, y0), (x1, y1)) = (ring[k], ring[(k + 1) % 4]);
        quad([
            corner(x0, y0, half, 0.0),
            corner(x1, y1, half, 0.0),
            corner(x1, y1, inner, -rise),
            corner(x0, y0, inner, -rise),
        ]);
    }
    out
}
