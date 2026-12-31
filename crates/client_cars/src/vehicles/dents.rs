//! Crumpled versions of body panels, made from the intact mesh.
//!
//! Real geometry instead of a normal map, because rays, reflections and the outline of the car must
//! all see the same dent. A [`DentField`] moves every point of a part by an amount that depends only
//! on where the point is. So materials, seams and levels of detail stay together: a bolt goes
//! where its panel goes.

use asset_gen::mesh::MeshData;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Deepest dent, as a share of the diagonal of the part.
const DEPTH: f32 = 0.10;
/// No point moves further than this, in units, however many dents meet there.
const DEEPEST: f32 = 0.34;
/// Radius of a dent as a share of the diagonal: smallest and largest.
const RADIUS: [f32; 2] = [0.16, 0.36];
/// Height of the fine crumpling between the dents, in units.
const CRUMPLE: f32 = 0.028;
/// Longest triangle edge that can still show a dent, in units, for levels 0 and 1. Coarser levels are
/// seen from so far away that they keep the vertices they have.
const EDGE: [f32; 2] = [0.17, 0.34];
/// Refining stops when a mesh has grown by this factor.
const GROWTH: usize = 3;

#[derive(Clone, Copy, Debug)]
struct Dent {
    center: Vec3,
    radius: f32,
    push: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Wave {
    direction: Vec3,
    phase: f32,
}

/// Where every point of a crumpled part goes.
#[derive(Clone, Debug)]
pub struct DentField {
    dents: Vec<Dent>,
    waves: Vec<Wave>,
    /// The way "into the car" for fine crumpling.
    inward: Vec3,
}

impl DentField {
    /// Dents for a part with these bounds. The name decides where they are, so every car of a kind
    /// crumples the same way and can share its meshes.
    pub fn new(name: &str, (lo, hi): (Vec3, Vec3)) -> Self {
        let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let size = (hi - lo).max(Vec3::splat(0.01));
        let middle = (lo + hi) / 2.0;
        let diagonal = size.length();
        // A panel gives way along its thinnest direction, towards the car: that is the side where
        // its mounting brackets are, away from the part's own bulge. Bodies give way all round.
        let thin = if size.x <= size.y && size.x <= size.z {
            Vec3::X
        } else if size.y <= size.z {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let flat = size.min_element() < size.max_element() * 0.3;
        let side = match name {
            "Part_FrontBumper" => Vec3::Z,
            "Part_RearBumper" => Vec3::NEG_Z,
            "Part_SideLeft" => Vec3::X,
            "Part_SideRight" => Vec3::NEG_X,
            _ => Vec3::NEG_Y,
        };
        let inward = if flat && thin.dot(side).abs() < 0.5 && !name.starts_with("Part_") {
            -thin
        } else {
            side
        };
        let count = if name.starts_with("Part_") { 4 } else { 14 };
        let dents = (0..count)
            .map(|_| {
                let unit = Vec3::new(
                    rng.random_range(-1.0..1.0),
                    rng.random_range(-1.0..1.0),
                    rng.random_range(-1.0..1.0),
                );
                let (center, push) = if count > 4 {
                    // On the outside of a body, pushing towards its middle.
                    let out = unit.normalize_or(Vec3::Y);
                    let on_box = out / out.abs().max_element().max(0.01) * size / 2.0;
                    (middle + on_box, -out)
                } else {
                    let lean = Vec3::new(unit.y, unit.z, unit.x) * 0.35;
                    let push = (inward + lean).normalize_or(inward);
                    // Start from the outer face of the part.
                    let spread = unit * size * 0.45;
                    let face = -inward * size * 0.5;
                    let flat_spread = spread - inward * spread.dot(inward);
                    (middle + flat_spread + face, push)
                };
                Dent {
                    center,
                    radius: diagonal * rng.random_range(RADIUS[0]..RADIUS[1]),
                    push: push * (diagonal * DEPTH * rng.random_range(0.5..1.0)).min(DEEPEST),
                }
            })
            .collect();
        let waves = (0..4)
            .map(|_| {
                let direction = Vec3::new(
                    rng.random_range(-1.0..1.0),
                    rng.random_range(-1.0..1.0),
                    rng.random_range(-1.0..1.0),
                );
                Wave {
                    direction: direction.normalize_or(Vec3::X) * rng.random_range(4.0..10.0),
                    phase: rng.random_range(0.0..std::f32::consts::TAU),
                }
            })
            .collect();
        Self {
            dents,
            waves,
            inward,
        }
    }

    /// How far the point `p` moves without the fine crumpling: for what stands on this place.
    pub fn sink(&self, p: Vec3) -> Vec3 {
        self.bend(p).0
    }

    /// The push of all dents, and how much the metal has been worked.
    fn bend(&self, p: Vec3) -> (Vec3, f32) {
        let mut moved = Vec3::ZERO;
        let mut worked = 0.15;
        for dent in &self.dents {
            let share = 1.0 - p.distance_squared(dent.center) / (dent.radius * dent.radius);
            if share > 0.0 {
                moved += dent.push * share * share;
                worked += share;
            }
        }
        (moved.clamp_length_max(DEEPEST), worked.min(1.0))
    }

    /// How far the point `p` moves.
    pub fn offset(&self, p: Vec3) -> Vec3 {
        let (moved, worked) = self.bend(p);
        // Sheet metal wrinkles where it has been worked, and stays smooth elsewhere.
        let wrinkle: f32 = self
            .waves
            .iter()
            .map(|w| (p.dot(w.direction) + w.phase).sin())
            .sum();
        moved + self.inward * wrinkle * 0.25 * CRUMPLE * worked
    }

    /// The crumpled version of a mesh at one level of detail.
    pub fn apply(&self, mesh: &MeshData, level: usize) -> MeshData {
        let mut out = match EDGE.get(level) {
            Some(edge) => refine(mesh, *edge),
            None => mesh.clone(),
        };
        const H: f32 = 0.01;
        for (position, normal) in out.positions.iter_mut().zip(&mut out.normals) {
            let p = *position;
            let at = self.offset(p);
            *position = p + at;
            // Normals of a moved surface: the inverse transpose of the local stretch, to first order.
            let slope = Vec3::new(
                (self.offset(p + Vec3::X * H) - at).dot(*normal),
                (self.offset(p + Vec3::Y * H) - at).dot(*normal),
                (self.offset(p + Vec3::Z * H) - at).dot(*normal),
            ) / H;
            *normal = (*normal - slope).normalize_or(*normal);
        }
        out
    }
}

/// Splits long edges until every one is shorter than `edge`. Whether an edge is split depends only
/// on its end points, so triangles on both sides agree and no gaps open.
fn refine(mesh: &MeshData, edge: f32) -> MeshData {
    let mut out = mesh.clone();
    let limit = mesh.triangle_count() * GROWTH + 2_000;
    for _ in 0..6 {
        if out.triangle_count() * 2 > limit {
            break;
        }
        let mut middles: HashMap<(u32, u32), u32> = HashMap::default();
        let mut indices = Vec::with_capacity(out.indices.len() * 2);
        let triangles = std::mem::take(&mut out.indices);
        let mut split_any = false;
        for t in triangles.as_chunks::<3>().0 {
            let mut middle = |a: u32, b: u32| -> Option<u32> {
                let (pa, pb) = (out.positions[a as usize], out.positions[b as usize]);
                if pa.distance_squared(pb) <= edge * edge {
                    return None;
                }
                Some(*middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (a, b) = (a as usize, b as usize);
                    let normal = (out.normals[a] + out.normals[b]).normalize_or(out.normals[a]);
                    let uv = (out.uvs[a] + out.uvs[b]) / 2.0;
                    out.vertex((pa + pb) / 2.0, normal, uv)
                }))
            };
            let [a, b, c] = *t;
            let cut = [middle(a, b), middle(b, c), middle(c, a)];
            split_any |= cut.iter().any(Option::is_some);
            match cut {
                [None, None, None] => indices.extend([a, b, c]),
                [Some(ab), Some(bc), Some(ca)] => {
                    indices.extend([a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
                }
                _ => {
                    // Turn the triangle until the first edge is cut and the last one is not.
                    let corners = [a, b, c];
                    let first = (0..3)
                        .find(|i| cut[*i].is_some() && cut[(i + 2) % 3].is_none())
                        .unwrap_or(0);
                    let corner = |i: usize| corners[(first + i) % 3];
                    let (p, q, r) = (corner(0), corner(1), corner(2));
                    match (cut[first], cut[(first + 1) % 3]) {
                        (Some(pq), Some(qr)) => {
                            indices.extend([pq, q, qr, p, pq, qr, p, qr, r]);
                        }
                        (Some(pq), None) => indices.extend([p, pq, r, pq, q, r]),
                        _ => indices.extend([p, q, r]),
                    }
                }
            }
        }
        out.indices = indices;
        if !split_any {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_gen::mesh::rounded_box;

    fn hood() -> MeshData {
        rounded_box(Vec3::new(1.1, 0.06, 1.3), 0.05, 2)
    }

    /// Edges that belong to only one triangle, by position: the rim of a hole.
    fn open_edges(mesh: &MeshData) -> usize {
        let key = |i: u32| {
            let p = mesh.positions[i as usize] * 1.0e4;
            [p.x.round() as i64, p.y.round() as i64, p.z.round() as i64]
        };
        let mut count: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::default();
        for t in mesh.indices.as_chunks::<3>().0 {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (key(a), key(b));
                if a != b {
                    *count.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
        }
        count.values().filter(|n| **n != 0).count()
    }

    #[test]
    fn refining_shortens_edges_without_opening_gaps() {
        let flat = hood();
        let fine = refine(&flat, 0.17);
        assert!(fine.triangle_count() > flat.triangle_count());
        assert_eq!(open_edges(&flat), 0);
        assert_eq!(open_edges(&fine), 0);
        let longest = |m: &MeshData| {
            m.indices
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
                .map(|(a, b)| m.positions[a as usize].distance(m.positions[b as usize]))
                .fold(0.0, f32::max)
        };
        assert!(longest(&fine) < longest(&flat) / 2.0);
    }

    #[test]
    fn a_dented_panel_moves_but_stays_closed_and_lit_correctly() {
        let mesh = hood();
        let bounds = mesh.bounds().unwrap();
        let field = DentField::new("Part_Hood", bounds);
        let dented = field.apply(&mesh, 0);
        assert_eq!(open_edges(&dented), 0);
        let fine = refine(&mesh, EDGE[0]);
        let moves: Vec<f32> = fine
            .positions
            .iter()
            .zip(&dented.positions)
            .map(|(a, b)| a.distance(*b))
            .collect();
        let deepest = moves.iter().copied().fold(0.0, f32::max);
        assert!(deepest > 0.08 && deepest < 0.7, "deepest dent {deepest}");
        // Shading follows: normals point to the same side as their triangles.
        let mut wrong = 0;
        for t in dented.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| dented.positions[i as usize]);
            let face = (b - a).cross(c - a);
            let normal: Vec3 = t.iter().map(|i| dented.normals[*i as usize]).sum();
            if face.length() > 1e-5 && face.dot(normal) < 0.0 {
                wrong += 1;
            }
        }
        let share = wrong as f32 / dented.triangle_count() as f32;
        assert!(share < 0.02, "{share} of the triangles are lit from behind");
    }

    #[test]
    fn dents_are_the_same_every_time() {
        let bounds = (Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 1.0, 2.0));
        let (a, b) = (
            DentField::new("Body", bounds),
            DentField::new("Body", bounds),
        );
        for i in 0..20 {
            let p = Vec3::new(0.1 * i as f32 - 1.0, 0.5, 0.2 * i as f32 - 2.0);
            assert_eq!(a.offset(p), b.offset(p));
        }
    }
}
