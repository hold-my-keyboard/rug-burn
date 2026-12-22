//! Simpler versions of a mesh for the distance.
//!
//! [`levels`] turns one mesh into a chain: level 0 is the mesh itself, every next level keeps about
//! [`keep`] of the triangles, but never lets a surface move further than [`max_error`] (as a share of
//! the longest side of the mesh). Meshes whose detail would be lost earlier simply stay bigger.
//!
//! The simplifier (meshoptimizer) works on the mesh as the generator or the Blender export made it:
//! vertices that share a position but not an index are a UV seam or a hard edge, and stay one.
//! Normals and UVs take part in the error, so shading and texture do not swim. The result is
//! cached on disk next to the textures, because simplifying a 100,000 triangle car takes a while.

use crate::mesh::MeshData;
use crate::model::ModelData;
use bevy::prelude::*;
use meshopt::{SimplifyOptions, SimplifyVertex};
use rayon::prelude::*;

mod disk;

/// Share of the triangles level `i` keeps (`docs/ART.md`: 100 %, 40 %, 15 % and 5 %).
const KEEP: [f32; 4] = [1.0, 0.40, 0.15, 0.05];

/// Furthest any surface of level `i` may be from the original, relative to the longest side of the
/// mesh. The renderer picks levels by these numbers, so they are the contract between the two.
const MAX_ERROR: [f32; 4] = [0.0, 0.004, 0.012, 0.03];

/// Levels beyond the table keep this share of the previous one, and may be this much looser.
const BEYOND_KEEP: f32 = 0.4;
const BEYOND_ERROR: f32 = 2.5;

/// Below this many triangles a mesh is left as it is: nothing to gain, shape to lose.
const MIN_TRIANGLES: usize = 12;

/// How much a change of normal counts compared with the same change of position. Both are
/// relative to the size of the mesh, so 1.0 means "as bad as moving the surface by its own size".
const NORMAL_WEIGHT: f32 = 0.6;
/// The same for texture coordinates, which are divided by the size of the mesh first.
const UV_WEIGHT: f32 = 0.8;

/// From this level on, tiny disconnected parts (screws, rivets) may disappear completely.
const PRUNE_FROM_LEVEL: usize = 2;
/// From this level on, edges between texture islands may be crossed: nobody sees the seams.
const PERMISSIVE_FROM_LEVEL: usize = 3;

/// The share of triangles level `level` aims for.
pub fn keep(level: usize) -> f32 {
    KEEP.get(level)
        .copied()
        .unwrap_or_else(|| KEEP[3] * BEYOND_KEEP.powi(level as i32 - 3))
}

/// The most level `level` may deviate from the original, as a share of the longest side of the mesh.
pub fn max_error(level: usize) -> f32 {
    MAX_ERROR
        .get(level)
        .copied()
        .unwrap_or_else(|| MAX_ERROR[3] * BEYOND_ERROR.powi(level as i32 - 3))
}

/// `count` levels of detail of `mesh`, most detailed first. Level 0 is a copy of `mesh`.
///
/// Meshes too small to simplify give copies of themselves, so the result always has `count`
/// entries (at least one) and index `i` is always "level `i`". Never fails: input it cannot
/// handle (broken indices) comes back unchanged.
pub fn levels(mesh: &MeshData, count: usize) -> Vec<MeshData> {
    let count = count.max(1);
    if count == 1 || !simplifiable(mesh) {
        return vec![mesh.clone(); count];
    }
    let chain = disk::cached(mesh, count, || simplified_levels(mesh, count));
    std::iter::once(mesh.clone()).chain(chain).collect()
}

/// Like [`levels`], without looking at or writing the disk cache.
pub fn levels_uncached(mesh: &MeshData, count: usize) -> Vec<MeshData> {
    let count = count.max(1);
    if count == 1 || !simplifiable(mesh) {
        return vec![mesh.clone(); count];
    }
    std::iter::once(mesh.clone())
        .chain(simplified_levels(mesh, count))
        .collect()
}

/// Gives every node of a model that has fewer than `count` levels the missing ones, made from its
/// most detailed level. Levels that the model brings along stay as they are.
pub fn complete_model(model: &mut ModelData, count: usize) {
    for node in &mut model.nodes {
        if node.lods.is_empty() || node.lods.len() >= count {
            continue;
        }
        let have = node.lods.len();
        let chains: Vec<Vec<MeshData>> = node.lods[0]
            .iter()
            .map(|primitive| levels(&primitive.mesh, count))
            .collect();
        for level in have..count {
            let primitives = node.lods[0]
                .iter()
                .zip(&chains)
                .map(|(base, chain)| crate::model::ModelPrimitive {
                    mesh: chain[level].clone(),
                    surface: base.surface,
                })
                .collect();
            node.lods.push(primitives);
        }
    }
}

/// Whether the triangles are well formed and numerous enough to be worth simplifying.
fn simplifiable(mesh: &MeshData) -> bool {
    let vertices = mesh.positions.len();
    let well_formed = mesh.indices.len().is_multiple_of(3)
        && mesh.normals.len() == vertices
        && mesh.uvs.len() == vertices
        && mesh.indices.iter().all(|&i| (i as usize) < vertices);
    if !well_formed && !mesh.is_empty() {
        warn_once_broken();
    }
    well_formed && mesh.triangle_count() > MIN_TRIANGLES
}

fn warn_once_broken() {
    bevy::utils::once!(warn!(
        "a mesh has broken indices or attributes; it is used without levels of detail"
    ));
}

/// Levels 1 and up, each made from the original so errors do not pile up. Levels are independent,
/// so they are made side by side.
fn simplified_levels(mesh: &MeshData, count: usize) -> Vec<MeshData> {
    let extent = mesh
        .bounds()
        .map_or(1.0, |(lo, hi)| (hi - lo).max_element())
        .max(1e-4);
    (1..count)
        .into_par_iter()
        .map(|level| simplify_level(mesh, level, extent))
        .collect()
}

fn simplify_level(mesh: &MeshData, level: usize, extent: f32) -> MeshData {
    let triangles = mesh.triangle_count();
    let target = ((triangles as f32 * keep(level)).round() as usize).max(MIN_TRIANGLES);
    if target >= triangles {
        return mesh.clone();
    }

    let vertices = mesh.positions.len();
    let positions: Vec<[f32; 3]> = mesh.positions.iter().map(|p| p.to_array()).collect();
    let mut attributes = Vec::with_capacity(vertices * 5);
    for (normal, uv) in mesh.normals.iter().zip(&mesh.uvs) {
        attributes.extend_from_slice(&[normal.x, normal.y, normal.z, uv.x / extent, uv.y / extent]);
    }
    let weights = [
        NORMAL_WEIGHT,
        NORMAL_WEIGHT,
        NORMAL_WEIGHT,
        UV_WEIGHT,
        UV_WEIGHT,
    ];
    let mut options = SimplifyOptions::None;
    if level >= PRUNE_FROM_LEVEL {
        options |= SimplifyOptions::Prune;
    }
    if level >= PERMISSIVE_FROM_LEVEL {
        options |= SimplifyOptions::Permissive;
    } else {
        // A thing of several surfaces is several meshes that meet at their open edges. Each is simplified
        // alone, so a border that moves tears a gap between wood and paint.
        options |= SimplifyOptions::LockBorder;
    }

    // Only the triangles change: every vertex that stays is exactly where, and what, it was. That keeps
    // corners and the outline of the mesh where they are and cannot fold a triangle over.
    let mut indices = meshopt::simplify_with_attributes_and_locks_decoder(
        &mesh.indices,
        &positions,
        &attributes,
        &weights,
        attributes_stride(),
        &vec![SimplifyVertex::None; vertices],
        target * 3,
        max_error(level),
        options,
        None,
    );
    // A mesh that is nothing but crumbs (a row of rivets) gets pruned away completely. A mesh without triangles
    // stops the ray tracer, so one of them stays; from that far away it is smaller than a pixel.
    if indices.is_empty() {
        indices.extend_from_slice(&mesh.indices[..3]);
    }
    meshopt::optimize_vertex_cache_in_place(&mut indices, vertices);

    // Keep only the vertices still in use, in the order the triangles first touch them.
    let mut new_index = vec![u32::MAX; vertices];
    let mut out = MeshData::default();
    for index in indices {
        let old = index as usize;
        if new_index[old] == u32::MAX {
            new_index[old] = out.vertex(mesh.positions[old], mesh.normals[old], mesh.uvs[old]);
        }
        out.indices.push(new_index[old]);
    }
    out
}

/// Bytes between the attributes of two vertices: normal and UV, five floats.
const fn attributes_stride() -> usize {
    5 * size_of::<f32>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{lathe, rounded_box};
    use crate::model::{ModelNode, ModelPrimitive};
    use crate::surface::{Surface, SurfaceKind};

    /// A little car: body, cabin and four wheels, all with texture seams and rounded edges.
    fn toy_car() -> MeshData {
        let mut car = rounded_box(Vec3::new(2.6, 0.6, 1.2), 0.3, 10);
        car.append(
            &rounded_box(Vec3::new(1.2, 0.5, 1.0), 0.25, 8),
            Transform::from_xyz(-0.2, 1.0, 0.0),
        );
        let profile = [
            Vec2::new(0.05, -0.3),
            Vec2::new(0.55, -0.3),
            Vec2::new(0.7, -0.2),
            Vec2::new(0.7, 0.2),
            Vec2::new(0.55, 0.3),
            Vec2::new(0.05, 0.3),
        ];
        let wheel = lathe(&profile, 32);
        for (x, z) in [(-1.7, -1.3), (1.7, -1.3), (-1.7, 1.3), (1.7, 1.3)] {
            car.append(
                &wheel,
                Transform::from_xyz(x, 0.0, z)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            );
        }
        car
    }

    /// A cube made of six flat panels with their own vertices: 12 edges that must stay sharp and 8
    /// corners that must stay put.
    fn panel_cube(cells: u32, half: f32) -> MeshData {
        let mut cube = MeshData::default();
        let faces = [
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        ];
        let step = 2.0 * half / cells as f32;
        for (normal, u, v) in faces {
            let base = cube.positions.len() as u32;
            for j in 0..=cells {
                for i in 0..=cells {
                    let (a, b) = (-half + i as f32 * step, -half + j as f32 * step);
                    let position = normal * half + u * a + v * b;
                    cube.vertex(position, normal, Vec2::new(i as f32, j as f32) * step);
                }
            }
            let row = cells + 1;
            for j in 0..cells {
                for i in 0..cells {
                    let at = base + j * row + i;
                    cube.triangle(at, at + 1, at + row + 1);
                    cube.triangle(at, at + row + 1, at + row);
                }
            }
        }
        cube
    }

    fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
        let (ab, ac, ap) = (b - a, c - a, p - a);
        let (d1, d2) = (ab.dot(ap), ac.dot(ap));
        if d1 <= 0.0 && d2 <= 0.0 {
            return a;
        }
        let bp = p - b;
        let (d3, d4) = (ab.dot(bp), ac.dot(bp));
        if d3 >= 0.0 && d4 <= d3 {
            return b;
        }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            return a + ab * (d1 / (d1 - d3));
        }
        let cp = p - c;
        let (d5, d6) = (ab.dot(cp), ac.dot(cp));
        if d6 >= 0.0 && d5 <= d6 {
            return c;
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            return a + ac * (d2 / (d2 - d6));
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
        }
        let denominator = 1.0 / (va + vb + vc);
        a + ab * (vb * denominator) + ac * (vc * denominator)
    }

    fn distance_to_surface(p: Vec3, mesh: &MeshData) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                p.distance(closest_on_triangle(p, a, b, c))
            })
            .fold(f32::MAX, f32::min)
    }

    /// Largest distance from a vertex of `from` to the surface of `to`.
    fn one_sided(from: &MeshData, to: &MeshData) -> f32 {
        from.positions
            .iter()
            .map(|p| distance_to_surface(*p, to))
            .fold(0.0, f32::max)
    }

    fn extent(mesh: &MeshData) -> f32 {
        let (lo, hi) = mesh.bounds().unwrap();
        (hi - lo).max_element()
    }

    /// Triangles must face the way their vertex normals point.
    fn flipped_triangles(mesh: &MeshData) -> usize {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                let face = (b - a).cross(c - a);
                let normal: Vec3 = t.iter().map(|i| mesh.normals[*i as usize]).sum();
                face.length() > 1e-6 && face.dot(normal) <= 0.0
            })
            .count()
    }

    #[test]
    fn levels_follow_the_table() {
        let car = toy_car();
        let all = levels_uncached(&car, 4);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].indices, car.indices);
        let total = car.triangle_count() as f32;
        // The wheels are open at both ends of the axle, 32 edges each, and open edges stay.
        let open_ends = 4.0 * 2.0 * 32.0 / total;
        for (level, mesh) in all.iter().enumerate().skip(1) {
            let share = mesh.triangle_count() as f32 / total;
            assert!(
                share <= keep(level) * 1.35 + 0.01 + open_ends,
                "level {level} keeps {share:.3} of the triangles, the table says {}",
                keep(level)
            );
            assert!(share < all[level - 1].triangle_count() as f32 / total);
        }
    }

    #[test]
    fn a_row_of_rivets_never_becomes_an_empty_mesh() {
        let mut rivets = MeshData::default();
        for k in 0..40 {
            rivets.append(
                &rounded_box(Vec3::splat(0.01), 0.004, 2),
                Transform::from_xyz(k as f32 * 0.2, 0.0, 0.0),
            );
        }
        for (level, mesh) in levels_uncached(&rivets, 6).iter().enumerate() {
            assert!(mesh.triangle_count() > 0, "level {level} is empty");
            assert_eq!(mesh.positions.len(), mesh.normals.len());
        }
    }

    #[test]
    fn two_surfaces_that_share_an_edge_stay_together() {
        // The same wavy sheet, cut in two along x = 0 the way a model is cut by its materials.
        fn half(sign: f32) -> MeshData {
            let mut sheet = MeshData::default();
            for j in 0..=40u32 {
                for i in 0..=20u32 {
                    let (x, z) = (sign * i as f32 * 0.05, j as f32 * 0.05);
                    let y = 0.15 * (3.0 * x + 1.0).sin() * (4.0 * z).cos();
                    sheet.vertex(Vec3::new(x, y, z), Vec3::Y, Vec2::new(x, z));
                }
            }
            for j in 0..40u32 {
                for i in 0..20u32 {
                    let at = j * 21 + i;
                    let (a, b) = if sign > 0.0 {
                        (at + 21, at + 1)
                    } else {
                        (at + 1, at + 21)
                    };
                    sheet.triangle(at, a, b);
                    sheet.triangle(at + 22, b, a);
                }
            }
            sheet
        }
        // Height and depth of the points along the cut, exactly.
        fn cut(mesh: &MeshData) -> Vec<[u32; 2]> {
            let on_cut = mesh.positions.iter().filter(|p| p.x == 0.0);
            let mut points: Vec<[u32; 2]> =
                on_cut.map(|p| [p.y.to_bits(), p.z.to_bits()]).collect();
            points.sort_unstable();
            points.dedup();
            points
        }
        let left = levels_uncached(&half(-1.0), 3);
        let right = levels_uncached(&half(1.0), 3);
        for (level, (l, r)) in left.iter().zip(&right).enumerate().skip(1) {
            assert!(l.triangle_count() < left[0].triangle_count() * 6 / 10);
            assert_eq!(cut(l), cut(r), "level {level}");
        }
    }

    #[test]
    fn levels_stay_inside_the_error_budget() {
        let car = toy_car();
        let size = extent(&car);
        for (level, mesh) in levels_uncached(&car, 4).iter().enumerate().skip(1) {
            let error = one_sided(&car, mesh).max(one_sided(mesh, &car)) / size;
            assert!(
                error <= max_error(level) * 1.5,
                "level {level} is {error:.4} of the size away, allowed {}",
                max_error(level)
            );
        }
    }

    #[test]
    fn the_silhouette_survives_to_level_two() {
        let car = toy_car();
        let (lo, hi) = car.bounds().unwrap();
        let size = extent(&car);
        for mesh in &levels_uncached(&car, 3)[1..] {
            let (l, h) = mesh.bounds().unwrap();
            assert!(
                (l - lo).abs().max_element() < 0.012 * size,
                "{l} against {lo}"
            );
            assert!(
                (h - hi).abs().max_element() < 0.012 * size,
                "{h} against {hi}"
            );
        }
    }

    #[test]
    fn triangles_keep_facing_outwards() {
        let car = toy_car();
        for (level, mesh) in levels_uncached(&car, 4).iter().enumerate() {
            assert_eq!(flipped_triangles(mesh), 0, "level {level}");
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| (i as usize) < mesh.positions.len())
            );
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert_eq!(mesh.positions.len(), mesh.uvs.len());
        }
    }

    #[test]
    fn hard_edges_and_corners_stay_sharp() {
        let cube = panel_cube(10, 2.0);
        let all = levels_uncached(&cube, 4);
        for (level, mesh) in all.iter().enumerate().skip(1) {
            assert!(
                mesh.triangle_count() < cube.triangle_count(),
                "level {level} did nothing"
            );
            // Every vertex lies on the cube, so no edge was rounded off ...
            assert!(
                one_sided(mesh, &cube) < 1e-3,
                "level {level} left the surface"
            );
            // ... and all eight corners are still there.
            for sx in [-2.0, 2.0] {
                for sy in [-2.0, 2.0] {
                    for sz in [-2.0, 2.0] {
                        let corner = Vec3::new(sx, sy, sz);
                        let near = mesh
                            .positions
                            .iter()
                            .map(|p| p.distance(corner))
                            .fold(f32::MAX, f32::min);
                        assert!(near < 1e-3, "level {level} lost the corner {corner}");
                    }
                }
            }
            // Normals are still the face normals: nothing was smoothed over an edge.
            assert!(mesh.normals.iter().all(|n| n.abs().max_element() > 0.999));
        }
    }

    #[test]
    fn small_and_broken_meshes_come_back_unchanged() {
        let tiny = panel_cube(1, 1.0);
        for level in levels_uncached(&tiny, 4) {
            assert_eq!(level.indices, tiny.indices);
        }
        let mut broken = toy_car();
        broken.indices[7] = 1_000_000;
        let all = levels_uncached(&broken, 3);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|m| m.indices == broken.indices));
        assert_eq!(levels_uncached(&MeshData::default(), 2).len(), 2);
        assert_eq!(levels_uncached(&toy_car(), 0).len(), 1);
    }

    #[test]
    fn the_cache_gives_what_was_computed() {
        let mesh = rounded_box(Vec3::new(2.0, 1.0, 1.5), 0.3, 6);
        let first = levels(&mesh, 3);
        let second = levels(&mesh, 3);
        assert_eq!(first.len(), 3);
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.indices, b.indices);
            assert_eq!(a.positions, b.positions);
        }
        let fresh = levels_uncached(&mesh, 3);
        assert_eq!(first[2].indices, fresh[2].indices);
    }

    #[test]
    fn models_get_their_missing_levels() {
        let surface = Surface::new(SurfaceKind::ColorPlastic);
        let mut model = ModelData::default();
        model.nodes.push(ModelNode {
            name: "Body".into(),
            parent: None,
            transform: Transform::IDENTITY,
            lods: vec![vec![ModelPrimitive {
                mesh: toy_car(),
                surface,
            }]],
        });
        model.nodes.push(ModelNode {
            name: "Muzzle_0".into(),
            ..default()
        });
        complete_model(&mut model, 4);
        assert_eq!(model.nodes[0].lods.len(), 4);
        assert!(model.nodes[1].lods.is_empty());
        let counts: Vec<usize> = model.nodes[0]
            .lods
            .iter()
            .map(|l| l[0].mesh.triangle_count())
            .collect();
        assert!(counts.windows(2).all(|w| w[1] < w[0]), "{counts:?}");
        assert_eq!(model.nodes[0].lods[3][0].surface, surface);
    }

    #[test]
    fn levels_beyond_the_table_keep_getting_simpler() {
        assert!(keep(4) < keep(3) && keep(5) < keep(4));
        assert!(max_error(4) > max_error(3));
        assert_eq!(keep(0), 1.0);
        assert_eq!(max_error(0), 0.0);
    }
}
