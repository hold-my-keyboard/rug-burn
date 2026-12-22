//! Bending flat things: paper, cards, book covers, cardboard flaps.

use crate::mesh::MeshData;
use bevy::prelude::*;

/// Cuts every triangle at parallel planes across `axis`, `step` apart, so that the mesh can be bent smoothly.
/// Vertices on a cut are shared by nobody, but lie at exactly the same place, so nothing opens up.
pub fn slice(mesh: &MeshData, axis: Vec3, step: f32) -> MeshData {
    let mut out = MeshData::default();
    // Corners that almost lie on a cut count as lying on it, for all triangles that share them.
    let along = |v: &(Vec3, Vec3, Vec2)| {
        let at = v.0.dot(axis) / step;
        let near = at.round();
        if (at - near).abs() < 2e-3 { near } else { at }
    };
    for tri in mesh.indices.as_chunks::<3>().0 {
        let corner = |i: u32| {
            let i = i as usize;
            (mesh.positions[i], mesh.normals[i], mesh.uvs[i])
        };
        let mut rest: Vec<(Vec3, Vec3, Vec2)> = tri.iter().map(|i| corner(*i)).collect();
        let low = rest.iter().map(along).fold(f32::MAX, f32::min);
        let high = rest.iter().map(along).fold(f32::MIN, f32::max);
        let mut plane = low.floor() + 1.0;
        while plane < high && rest.len() > 2 {
            let (mut below, mut above) = (Vec::new(), Vec::new());
            for i in 0..rest.len() {
                let (a, b) = (rest[i], rest[(i + 1) % rest.len()]);
                let (da, db) = (along(&a) - plane, along(&b) - plane);
                if da <= 0.0 {
                    below.push(a);
                }
                if da >= 0.0 {
                    above.push(a);
                }
                if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                    // Always from the same end, so that the neighbour gets exactly the same point.
                    let (p, q, t) = if da < 0.0 {
                        (a, b, da / (da - db))
                    } else {
                        (b, a, db / (db - da))
                    };
                    let cut = (p.0.lerp(q.0, t), p.1.lerp(q.1, t), p.2.lerp(q.2, t));
                    below.push(cut);
                    above.push(cut);
                }
            }
            fan(&mut out, &below);
            rest = above;
            plane += 1.0;
        }
        fan(&mut out, &rest);
    }
    out
}

fn fan(out: &mut MeshData, polygon: &[(Vec3, Vec3, Vec2)]) {
    if polygon.len() < 3 {
        return;
    }
    let base = out.positions.len() as u32;
    for (p, n, uv) in polygon {
        out.vertex(*p, n.normalize_or(Vec3::Y), *uv);
    }
    for k in 1..polygon.len() as u32 - 1 {
        out.triangle(base, base + k, base + k + 1);
    }
}

/// Lifts a thing that lies along `Z` by a height profile. `shape` returns the height and its slope at a `z`.
/// The mesh is cut into pieces of `step` first.
pub fn along_z(mesh: &MeshData, step: f32, shape: impl Fn(f32) -> (f32, f32)) -> MeshData {
    let mut out = slice(mesh, Vec3::Z, step);
    for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
        let (height, slope) = shape(p.z);
        p.y += height;
        // A normal under a shear: the slope tips it backwards.
        *n = Vec3::new(n.x, n.y, n.z - n.y * slope).normalize_or(*n);
    }
    out
}

/// Rolls the `XZ` plane up around an axis parallel to `Z`: what lies at `x` goes to the angle `x / radius` on a
/// cylinder of this radius below the plane, keeping its height above it.
pub fn roll_x(mesh: &MeshData, radius: f32, step: f32) -> MeshData {
    let mut out = slice(mesh, Vec3::X, step);
    for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
        let angle = p.x / radius;
        let turn = Quat::from_rotation_z(-angle);
        *p = turn * (Vec3::Y * (radius + p.y)) + Vec3::new(0.0, -radius, p.z);
        *n = turn * *n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::rounded_box;
    use crate::toys::geom::analyze;

    #[test]
    fn slicing_keeps_a_box_closed_and_bending_keeps_its_volume() {
        let mesh = rounded_box(Vec3::new(2.0, 0.3, 5.0), 0.1, 2);
        let before = analyze(&mesh);
        let cut = slice(&mesh, Vec3::Z, 0.7);
        let report = analyze(&cut);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.volume - before.volume).abs() < 0.02);
        let bent = along_z(&mesh, 0.7, |z| (0.1 * z * z, 0.2 * z));
        let report = analyze(&bent);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        let rolled = roll_x(&mesh, 6.0, 0.4);
        let report = analyze(&rolled);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.volume - before.volume).abs() < 0.6, "{report:?}");
    }
}
