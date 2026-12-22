//! Two-coloured skins: splits a mesh along the line where a function changes its sign, so that stripes, spots and
//! bellies get edges that are sharp from any distance.

use crate::mesh::MeshData;
use bevy::prelude::*;

/// The triangles where `field` is negative and those where it is positive. Both halves share the corners on the
/// line between them, so no gap opens.
pub fn divide(mesh: &MeshData, field: impl Fn(Vec3) -> f32) -> (MeshData, MeshData) {
    let mut halves = (MeshData::default(), MeshData::default());
    // Corners almost on the line are moved onto it, for all their triangles alike.
    let value = |p: Vec3| {
        let v = field(p);
        if v.abs() < 1e-3 { 0.0 } else { v }
    };
    let values: Vec<f32> = mesh.positions.iter().map(|p| value(*p)).collect();
    type Corner = (Vec3, Vec3, Vec2);
    let add = |out: &mut MeshData, polygon: &[Corner]| {
        let base = out.positions.len() as u32;
        for (p, n, uv) in polygon {
            out.vertex(*p, *n, *uv);
        }
        for k in 1..polygon.len() as u32 - 1 {
            out.triangle(base, base + k, base + k + 1);
        }
    };
    for t in mesh.indices.as_chunks::<3>().0 {
        let corner = |k: usize| -> (Corner, f32) {
            let i = t[k] as usize;
            let c = (mesh.positions[i], mesh.normals[i], mesh.uvs[i]);
            (c, values[i])
        };
        let (mut low, mut high): (Vec<Corner>, Vec<Corner>) = (Vec::new(), Vec::new());
        for k in 0..3 {
            let ((a, va), (b, vb)) = (corner(k), corner((k + 1) % 3));
            if va <= 0.0 {
                low.push(a);
            }
            if va >= 0.0 {
                high.push(a);
            }
            if va * vb < 0.0 {
                // Always from the negative end, so that the neighbour gets exactly the same corner.
                let (p, q, s) = if va < 0.0 {
                    (a, b, va / (va - vb))
                } else {
                    (b, a, vb / (vb - va))
                };
                let n = p.1.lerp(q.1, s).normalize_or(p.1);
                let cut = (p.0.lerp(q.0, s), n, p.2.lerp(q.2, s));
                low.push(cut);
                high.push(cut);
            }
        }
        let any = |sign: f32| (0..3).any(|k| corner(k).1 * sign > 0.0);
        if low.len() > 2 && (any(-1.0) || !any(1.0)) {
            add(&mut halves.0, &low);
        }
        if high.len() > 2 && any(1.0) {
            add(&mut halves.1, &high);
        }
    }
    halves
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::geom::shapes::sphere;

    #[test]
    fn a_striped_ball_stays_closed() {
        let ball = sphere(3.0, 32);
        let (a, b) = divide(&ball, |p| (p.y * 2.0 + p.x).sin() - 0.2);
        assert!(!a.is_empty() && !b.is_empty());
        let mut all = a;
        all.append(&b, Transform::IDENTITY);
        let report = analyze(&all);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.volume - analyze(&ball).volume).abs() < 0.02);
    }
}
