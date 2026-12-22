//! Plain triangle data, and the one way it becomes a Bevy `Mesh`.

use crate::surface::SurfaceKind;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::shape::Aabb3d;

/// Triangles on the CPU. Every generator and the model loader produce this.
///
/// `uvs` are in centimetres along the surface, so all textures come out at the same scale. `mesh()`
/// divides them by the tile size of the surface.
#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }

    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    /// A flat quad, corners counter-clockwise seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or_zero();
        let base = self.positions.len() as u32;
        for (p, uv) in corners.into_iter().zip(uvs) {
            self.vertex(p, normal, uv);
        }
        self.triangle(base, base + 1, base + 2);
        self.triangle(base, base + 2, base + 3);
    }

    /// Appends another mesh, moved into place.
    pub fn append(&mut self, other: &Self, transform: Transform) {
        let base = self.positions.len() as u32;
        let matrix = transform.to_matrix();
        let normal_matrix = Mat3::from_mat4(matrix).inverse().transpose();
        self.positions
            .extend(other.positions.iter().map(|p| matrix.transform_point3(*p)));
        self.normals.extend(
            other
                .normals
                .iter()
                .map(|n| (normal_matrix * *n).normalize_or_zero()),
        );
        self.uvs.extend_from_slice(&other.uvs);
        if matrix.determinant() < 0.0 {
            self.indices.extend(
                other
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|t| [base + t[0], base + t[2], base + t[1]]),
            );
        } else {
            self.indices.extend(other.indices.iter().map(|i| base + i));
        }
    }

    pub fn transformed(&self, transform: Transform) -> Self {
        let mut out = Self::default();
        out.append(self, transform);
        out
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = *self.positions.first()?;
        Some(
            self.positions
                .iter()
                .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))),
        )
    }

    /// The mesh for rendering **and** ray tracing: positions, normals, UVs and tangents, 32-bit
    /// indices, nothing else. Bevy Solari rejects any other layout, so always go through here.
    pub fn mesh(&self, surface: SurfaceKind) -> Mesh {
        let scale = 1.0 / surface.tile();
        let uvs: Vec<Vec2> = self.uvs.iter().map(|uv| *uv * scale).collect();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(self.indices.clone()));
        if mesh.generate_tangents().is_err() {
            let tangents = vec![[1.0, 0.0, 0.0, 1.0]; self.positions.len()];
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        }
        // Material shaders read the box (seams of moulds, depth of a puddle, where a lamp points).
        // Bevy only hands it to them when it is set here.
        mesh.final_aabb = self.bounds().map(|(lo, hi)| Aabb3d {
            min: lo.into(),
            max: hi.into(),
        });
        mesh
    }
}

/// A box with rounded edges and corners. `half` is the full half size including the rounding.
/// UVs are in centimetres on every face, with V (the direction of wood grain) along the longer side.
pub fn rounded_box(half: Vec3, radius: f32, segments: u32) -> MeshData {
    let radius = radius.min(half.min_element() * 0.999).max(0.0);
    let inner = half - Vec3::splat(radius);
    let n = segments.max(1);
    let mut out = MeshData::default();
    // Each face is a grid whose outer rows are the rounded border.
    let steps: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32).collect();
    let coords = |inner: f32| -> Vec<(f32, f32)> {
        // (position along the axis, direction component of the corner normal)
        let mut line: Vec<(f32, f32)> = steps
            .iter()
            .map(|t| (-inner, -(1.0 - t) * std::f32::consts::FRAC_PI_4))
            .collect();
        line.extend(
            steps
                .iter()
                .map(|t| (inner, t * std::f32::consts::FRAC_PI_4)),
        );
        line
    };
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    for (normal, u_axis, v_axis) in faces {
        let (iu, iv, inn) = (
            inner.dot(u_axis.abs()),
            inner.dot(v_axis.abs()),
            inner.dot(normal.abs()),
        );
        let (us, vs) = (coords(iu), coords(iv));
        let base = out.positions.len() as u32;
        let turn = iu > iv;
        for &(v, av) in &vs {
            for &(u, au) in &us {
                let direction = (normal + u_axis * au.tan() + v_axis * av.tan()).normalize();
                let position = u_axis * u + v_axis * v + normal * inn + direction * radius;
                let flat = Vec2::new(position.dot(u_axis), -position.dot(v_axis));
                let uv = if turn {
                    // A quarter turn, not a swap: that would mirror the picture.
                    Vec2::new(-flat.y, flat.x)
                } else {
                    flat
                };
                out.vertex(position, direction, uv);
            }
        }
        let row = us.len() as u32;
        for j in 0..vs.len() as u32 - 1 {
            for i in 0..row - 1 {
                let a = base + j * row + i;
                out.triangle(a, a + 1, a + row + 1);
                out.triangle(a, a + row + 1, a + row);
            }
        }
    }
    out
}

/// A tube or solid turned around `+Y` from a profile of (radius, height) points, bottom to top.
pub fn lathe(profile: &[Vec2], segments: u32) -> MeshData {
    let mut out = MeshData::default();
    let mut along = 0.0;
    for (i, point) in profile.iter().enumerate() {
        if i > 0 {
            along += point.distance(profile[i - 1]);
        }
        let before = profile[i.saturating_sub(1)];
        let after = profile[(i + 1).min(profile.len() - 1)];
        let slope = (after - before).normalize_or(Vec2::Y);
        for s in 0..=segments {
            let angle = s as f32 / segments as f32 * std::f32::consts::TAU;
            // The last column lies exactly on the first one, or the seam would be an open edge.
            let (sin, cos) = if s == segments {
                (0.0, 1.0)
            } else {
                angle.sin_cos()
            };
            let radial = Vec3::new(cos, 0.0, sin);
            let normal = (radial * slope.y - Vec3::Y * slope.x).normalize_or(Vec3::Y);
            let arc = angle * point.x.max(0.05);
            out.vertex(
                radial * point.x + Vec3::Y * point.y,
                normal,
                Vec2::new(arc, along),
            );
        }
    }
    let row = segments + 1;
    for i in 0..profile.len() as u32 - 1 {
        for s in 0..segments {
            let a = i * row + s;
            out.triangle(a, a + row, a + 1);
            out.triangle(a + 1, a + row, a + row + 1);
        }
    }
    out
}

/// A solid with six flat faces from its eight corners: the bottom four first, then the four above
/// them in the same order. Ramps, wedges and tilted boards are all this. Faces point outwards
/// whatever the order of the corners, and UVs run in centimetres along each face.
pub fn hexahedron(corners: [Vec3; 8]) -> MeshData {
    const FACES: [[usize; 4]; 6] = [
        [4, 5, 6, 7],
        [0, 3, 2, 1],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    let middle = corners.iter().sum::<Vec3>() / 8.0;
    let mut out = MeshData::default();
    for face in FACES {
        let [a, b, c, d] = face.map(|i| corners[i]);
        let mut normal = (b - a).cross(d - a).normalize_or_zero();
        let mut order = [a, b, c, d];
        if normal.dot((a + b + c + d) / 4.0 - middle) < 0.0 {
            normal = -normal;
            order = [a, d, c, b];
        }
        let along = (order[1] - order[0]).normalize_or(Vec3::X);
        let across = normal.cross(along);
        let uv = |p: Vec3| Vec2::new((p - order[0]).dot(along), (p - order[0]).dot(across));
        out.quad(order, order.map(uv));
        // `quad` takes its normal from the winding; make it the one we decided on.
        let last = out.normals.len();
        for n in &mut out.normals[last - 4..] {
            *n = normal;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Triangles must face the way their normals point.
    fn assert_outward(mesh: &MeshData) {
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
            let face = (b - a).cross(c - a);
            if face.length() < 1e-5 {
                continue;
            }
            let normal: Vec3 = t.iter().map(|i| mesh.normals[*i as usize]).sum();
            assert!(face.dot(normal) > 0.0, "inside-out triangle at {a}");
        }
    }

    #[test]
    fn rounded_box_has_the_asked_size_and_faces_outward() {
        let mesh = rounded_box(Vec3::new(3.0, 1.0, 2.0), 0.3, 3);
        let (lo, hi) = mesh.bounds().unwrap();
        assert!((hi - Vec3::new(3.0, 1.0, 2.0)).length() < 1e-3 && (lo + hi).length() < 1e-3);
        assert_outward(&mesh);
    }

    #[test]
    fn hexahedron_faces_outward_with_any_corner_order() {
        let ramp = [
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 4.0),
            Vec3::new(-1.0, 0.0, 4.0),
            Vec3::new(-1.0, 0.5, 0.0),
            Vec3::new(1.0, 0.5, 0.0),
            Vec3::new(1.0, 2.0, 4.0),
            Vec3::new(-1.0, 2.0, 4.0),
        ];
        let mesh = hexahedron(ramp);
        assert_eq!(mesh.triangle_count(), 12);
        assert_outward(&mesh);
    }

    #[test]
    fn grain_runs_along_the_longer_side_of_a_box() {
        for half in [Vec3::new(9.0, 1.0, 2.0), Vec3::new(1.0, 2.0, 9.0)] {
            let mesh = rounded_box(half, 0.1, 2);
            let long = half.max_position();
            let side = (0..3).filter(|a| *a != long).map(|a| half[a]);
            let short = side.fold(0.0, f32::max);
            // V reaches as far as the longest side, U only as far as the others.
            let reach = mesh.uvs.iter().fold(Vec2::ZERO, |m, uv| m.max(uv.abs()));
            assert!(reach.y > half[long] - 0.3, "{reach}");
            assert!(reach.x < short + 0.3, "{reach}");
        }
    }

    #[test]
    fn lathe_faces_outward() {
        assert_outward(&lathe(
            &[
                Vec2::new(1.0, 0.0),
                Vec2::new(1.4, 1.0),
                Vec2::new(0.6, 2.0),
            ],
            24,
        ));
    }

    #[test]
    fn meshes_have_exactly_the_layout_ray_tracing_needs() {
        let mesh = rounded_box(Vec3::ONE, 0.1, 2).mesh(SurfaceKind::ColorPlastic);
        let names: Vec<_> = mesh.attributes().map(|(a, _)| a.name).collect();
        assert_eq!(names.len(), 4, "{names:?}");
        assert!(matches!(mesh.indices(), Some(Indices::U32(_))));
        assert!(mesh.enable_raytracing);
        let bounds = mesh.final_aabb.expect("a box for the shaders");
        assert!((bounds.max - bounds.min).distance(Vec3A::splat(2.0)) < 1e-4);
    }
}
