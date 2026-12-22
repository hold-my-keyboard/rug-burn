//! Broken toys: any [`Toy`] cut into chunks along planes, with fresh material on the cut faces. Wood splits along
//! its grain, books fall into slabs of pages, card tears, everything else cracks into chips.

use super::geom::poly::{contains, signed_area, triangulate};
use super::geom::{Places, Rng, analyze, volume_and_center};
use super::toy::Toy;
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use std::collections::HashMap;

/// One piece of a broken toy.
#[derive(Clone, Debug)]
pub struct Chunk {
    /// Meshes around the chunk's centre of mass, with one convex solid.
    pub piece: Piece,
    pub mass: f32,
    /// Where that centre was in the whole toy: multiply it with the toy's transform.
    pub at: Vec3,
}

/// Cut faces count as lying on a plane within this distance.
const FLAT: f32 = 2e-4;
/// Cut faces smaller than this need no lid.
const SPECK: f32 = 1e-5;
/// Ends of an outline that are closer together than this belong together.
const STITCH: f32 = 0.35;
/// Chunks lighter than this part of the toy are dust and left out.
const DUST: f32 = 0.004;

/// What a toy falls into. The same seed gives the same chunks.
pub fn shatter(toy: &Toy, seed: u32) -> Vec<Chunk> {
    let mut rng = Rng::new(seed ^ 0x5CA7);
    let (whole, skins) = Shard::from_piece(&toy.piece);
    let Some((lo, hi)) = whole.bounds() else {
        return Vec::new();
    };
    let habit = Habit::of(toy, hi - lo);
    let mut shards = vec![whole];
    for _ in 0..40 {
        if shards.len() >= habit.count {
            break;
        }
        // The biggest one breaks next.
        shards.sort_by(|a, b| a.size().total_cmp(&b.size()));
        let Some(big) = shards.pop() else { break };
        let (normal, offset) = habit.plane(&big, &mut rng);
        let (below, above) = big.split(normal, offset);
        shards.extend([below, above].into_iter().filter(|s| !s.bodies.is_empty()));
    }
    let total: f32 = shards.iter().map(|s| s.volume().0).sum();
    shards
        .iter()
        .filter_map(|shard| {
            let (volume, center) = shard.volume();
            let share = volume / total.max(1e-6);
            (share > DUST).then(|| shard.chunk(center, share * toy.mass, toy, &skins))
        })
        .collect()
}

/// Chunks for effects that only know what kind of prop broke: those of a typical one.
pub fn remains(kind: PropKind, seed: u32) -> Vec<Chunk> {
    use super::{blocks, books, bricks, cardboard, games, kitchen, spinning, stationery};
    let d = Detail::Full;
    let pick = seed as usize;
    let toy = match kind {
        PropKind::LetterBlock => blocks::letter_block(8.0, seed, d),
        PropKind::Brick => {
            let color = bricks::COLORS[pick % bricks::COLORS.len()];
            bricks::brick(UVec2::new(4, 2), color, d)
        }
        PropKind::Marble => games::marble(2.2, seed, d),
        PropKind::Pencil => stationery::pencil(19.0, seed, d),
        PropKind::Book => books::book(Vec3::new(17.0, 2.6, 24.0), seed, d),
        PropKind::SodaCan => kitchen::soda_can(seed, d),
        PropKind::Domino => games::domino(seed, seed, d),
        PropKind::Cardboard => cardboard::cardboard_sheet(Vec3::new(13.0, 1.0, 16.0), seed, d),
        PropKind::Ball => spinning::play_ball(7.0, seed, d),
    };
    shatter(&toy, seed)
}

/// How a kind of toy likes to break.
struct Habit {
    count: usize,
    /// Splits run along this direction.
    grain: Option<Vec3>,
    /// Layers lie across this direction and come apart.
    layers: Option<Vec3>,
}

impl Habit {
    fn of(toy: &Toy, size: Vec3) -> Self {
        let longest = Vec3::AXES[size.max_position()];
        let thinnest = Vec3::AXES[size.min_position()];
        let kind = |count, grain, layers| Self {
            count,
            grain,
            layers,
        };
        match toy.kind {
            PropKind::LetterBlock => kind(11, Some(Vec3::Y), None),
            PropKind::Pencil => kind(5, None, None),
            PropKind::Book => kind(8, None, Some(thinnest)),
            PropKind::Cardboard => kind(9, Some(thinnest), None),
            PropKind::SodaCan => kind(4, Some(longest), None),
            PropKind::Marble => kind(9, None, None),
            PropKind::Ball => kind(7, None, None),
            PropKind::Brick | PropKind::Domino => kind(7, None, None),
        }
    }

    /// Where a shard breaks: a plane through somewhere near its middle.
    fn plane(&self, shard: &Shard, rng: &mut Rng) -> (Vec3, f32) {
        let (lo, hi) = shard.bounds().unwrap_or((Vec3::ZERO, Vec3::ONE));
        let size = (hi - lo).max(Vec3::splat(1e-3));
        let mut normal = rng.unit_vec3();
        if let Some(grain) = self.grain {
            // Mostly along the grain, now and then a slanted break across it.
            let along = if rng.chance(0.75) { 0.10 } else { 0.75 };
            normal = (normal
                .reject_from_normalized(grain)
                .normalize_or(grain.any_orthonormal_vector())
                + grain * rng.range(-along, along))
            .normalize();
        } else if let Some(layers) = self.layers {
            normal = if rng.chance(0.45) {
                (layers + normal * 0.06).normalize()
            } else {
                normal
                    .reject_from_normalized(layers)
                    .normalize_or(layers.any_orthonormal_vector())
            };
        } else {
            // Long things break across.
            normal = (normal * 0.55 + Vec3::AXES[size.max_position()] * rng.sign()).normalize();
        }
        let at = (lo + hi) / 2.0 + size * Vec3::new(rng.bell(0.22), rng.bell(0.22), rng.bell(0.22));
        (normal, normal.dot(at))
    }
}

/// What shows where something broke.
fn core_of(surface: Surface) -> Surface {
    use SurfaceKind as K;
    match surface.kind {
        K::PaintedWood | K::PineRaw | K::PencilPaint => K::PineRaw.into(),
        K::OakVarnish => K::OakVarnish.into(),
        K::BookCover | K::CardStock | K::Cardboard => K::Cardboard.into(),
        K::PaperSheet | K::PaperEdge => K::PaperEdge.into(),
        K::SodaCan => K::BrushedSteel.into(),
        _ => surface,
    }
}

#[derive(Clone, Copy)]
struct Corner {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
}

impl Corner {
    fn mix(a: Self, b: Self, t: f32) -> Self {
        Self {
            p: a.p.lerp(b.p, t),
            n: a.n.lerp(b.n, t).normalize_or(a.n),
            uv: a.uv.lerp(b.uv, t),
        }
    }
}

struct Face {
    corners: [Corner; 3],
    /// Index into the list of surfaces.
    skin: usize,
}

/// One closed skin of the toy, from one or several of its parts, and whatever was cut from it.
#[derive(Default)]
struct Body {
    faces: Vec<Face>,
    /// Surface of new cut faces.
    core: usize,
}

#[derive(Default)]
struct Shard {
    bodies: Vec<Body>,
}

/// The surfaces of a toy and of its inside.
struct Skins(Vec<(&'static str, Surface)>);

impl Skins {
    fn index(&mut self, name: &'static str, surface: Surface) -> usize {
        let known = self.0.iter().position(|(_, s)| *s == surface);
        known.unwrap_or_else(|| {
            self.0.push((name, surface));
            self.0.len() - 1
        })
    }
}

impl Shard {
    fn from_piece(piece: &Piece) -> (Self, Skins) {
        let mut skins = Skins(Vec::new());
        let mut bodies: Vec<Body> = Vec::new();
        // Parts that are open alone, like carved wood and the paint in its letters, close each other.
        let mut shared: Option<usize> = None;
        let mut places = Places::default();
        for part in &piece.parts {
            let mut mesh = part.mesh.transformed(part.transform);
            // Corners that belong together get exactly the same place, or the cuts would not meet.
            for p in &mut mesh.positions {
                let id = places.id(*p);
                *p = places.at(id);
            }
            let skin = skins.index(part.name, part.surface);
            let core = skins.index("inside", core_of(part.surface));
            let corner = |i: u32| {
                let i = i as usize;
                Corner {
                    p: mesh.positions[i],
                    n: mesh.normals[i],
                    uv: mesh.uvs[i],
                }
            };
            let faces = mesh.indices.as_chunks::<3>().0.iter();
            let faces = faces.map(|t| Face {
                corners: t.map(corner),
                skin,
            });
            let open = analyze(&mesh).open_edges > 0;
            if let Some(body) = shared.filter(|_| open) {
                bodies[body].faces.extend(faces);
                continue;
            }
            if open {
                shared = Some(bodies.len());
            }
            bodies.push(Body {
                faces: faces.collect(),
                core,
            });
        }
        (Self { bodies }, skins)
    }

    fn points(&self) -> impl Iterator<Item = Vec3> {
        let faces = self.bodies.iter().flat_map(|b| &b.faces);
        faces.flat_map(|f| f.corners.map(|c| c.p))
    }

    fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.points()
            .map(|p| (p, p))
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
    }

    /// Something to sort by: long things break before compact ones of the same volume.
    fn size(&self) -> f32 {
        self.bounds()
            .map_or(0.0, |(lo, hi)| (hi - lo).length_squared())
    }

    /// Volume and centre of mass, from the closed bodies; of the surrounding box if there is none.
    fn volume(&self) -> (f32, Vec3) {
        let mut all = MeshData::default();
        for face in self.bodies.iter().flat_map(|b| &b.faces) {
            let base = all.positions.len() as u32;
            all.positions.extend(face.corners.map(|c| c.p));
            all.indices.extend([base, base + 1, base + 2]);
        }
        let (lo, hi) = self.bounds().unwrap_or_default();
        let around = (hi - lo).max(Vec3::splat(0.05)).element_product();
        let (volume, center) = volume_and_center(&all);
        if volume > around * 0.01 && center.cmpge(lo).all() && center.cmple(hi).all() {
            (volume, center)
        } else {
            (around * 0.1, (lo + hi) / 2.0)
        }
    }

    /// The parts below and above a plane, both closed again.
    fn split(self, normal: Vec3, offset: f32) -> (Self, Self) {
        let (mut below, mut above) = (Self::default(), Self::default());
        for body in self.bodies {
            let (low, high) = body.split(normal, offset);
            for (body, shard) in [(low, &mut below), (high, &mut above)] {
                if !body.faces.is_empty() {
                    shard.bodies.push(body);
                }
            }
        }
        (below, above)
    }

    fn chunk(&self, center: Vec3, mass: f32, toy: &Toy, skins: &Skins) -> Chunk {
        let mut meshes: Vec<MeshData> = vec![MeshData::default(); skins.0.len()];
        for face in self.bodies.iter().flat_map(|b| &b.faces) {
            let mesh = &mut meshes[face.skin];
            let base = mesh.positions.len() as u32;
            for c in face.corners {
                mesh.vertex(c.p - center, c.n, c.uv);
            }
            mesh.triangle(base, base + 1, base + 2);
        }
        let mut piece = Piece::default();
        for (mesh, (name, surface)) in meshes.into_iter().zip(&skins.0) {
            if !mesh.indices.is_empty() {
                piece.add_part(name, mesh, *surface, Transform::IDENTITY);
            }
        }
        piece.solids.push(Solid {
            shape: SolidShape::Hull {
                points: self.hull(center),
            },
            transform: Transform::IDENTITY,
            ground: toy.piece.solids.first().map_or_else(default, |s| s.ground),
        });
        Chunk {
            piece,
            mass,
            at: center,
        }
    }

    /// The outermost corners in evenly spread directions.
    fn hull(&self, center: Vec3) -> Vec<Vec3> {
        const DIRECTIONS: u32 = 26;
        let mut out: Vec<Vec3> = Vec::new();
        for i in 0..DIRECTIONS {
            // Points on a sphere along a golden spiral.
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / DIRECTIONS as f32;
            let around = Vec2::from_angle(i as f32 * 2.399_963) * (1.0 - y * y).sqrt();
            let direction = Vec3::new(around.x, y, around.y);
            let far = self
                .points()
                .max_by(|a, b| a.dot(direction).total_cmp(&b.dot(direction)));
            if let Some(p) = far.map(|p| p - center)
                && out.iter().all(|q| q.distance_squared(p) > 1e-4)
            {
                out.push(p);
            }
        }
        out
    }
}

impl Body {
    fn split(self, normal: Vec3, offset: f32) -> (Self, Self) {
        let empty = || Self {
            faces: Vec::new(),
            core: self.core,
        };
        let (mut below, mut above) = (empty(), empty());
        // Open edges of the lower half, between numbered corners.
        let mut rim = Rim::default();
        for face in self.faces {
            let height = face.corners.map(|c| {
                let h = c.p.dot(normal) - offset;
                if h.abs() < FLAT { 0.0 } else { h }
            });
            let mut low: Vec<(Corner, bool)> = Vec::with_capacity(4);
            let mut high: Vec<Corner> = Vec::with_capacity(4);
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (a, b) = (face.corners[i], face.corners[j]);
                let (ha, hb) = (height[i], height[j]);
                if ha <= 0.0 {
                    low.push((a, ha == 0.0));
                }
                if ha >= 0.0 {
                    high.push(a);
                }
                if ha * hb < 0.0 {
                    // From below to above, so that the neighbour gets exactly the same corner.
                    let cut = if ha < 0.0 {
                        Corner::mix(a, b, ha / (ha - hb))
                    } else {
                        Corner::mix(b, a, hb / (hb - ha))
                    };
                    low.push((cut, true));
                    high.push(cut);
                }
            }
            let flat = height == [0.0; 3];
            if low.len() > 2 && (flat || height.iter().any(|h| *h < 0.0)) {
                for i in 0..low.len() {
                    let ((a, on), (b, next)) = (low[i], low[(i + 1) % low.len()]);
                    if on && next {
                        rim.add(a.p, b.p);
                    }
                }
                let corners: Vec<Corner> = low.iter().map(|(c, _)| *c).collect();
                fan(&mut below.faces, &corners, face.skin);
            }
            if high.len() > 2 && height.iter().any(|h| *h > 0.0) {
                fan(&mut above.faces, &high, face.skin);
            }
        }
        // Both halves get a lid of fresh material.
        let along = normal.any_orthonormal_vector();
        let across = normal.cross(along);
        let flat = |p: Vec3| Vec2::new(p.dot(along), p.dot(across));
        for rings in rim.outlines(flat) {
            let points: Vec<Vec3> = rings.iter().flatten().copied().collect();
            let drawn: Vec<Vec<Vec2>> = rings
                .iter()
                .map(|r| r.iter().map(|p| flat(*p)).collect())
                .collect();
            let drawn: Vec<&[Vec2]> = drawn.iter().map(Vec::as_slice).collect();
            for t in triangulate(&drawn) {
                let corner = |i: u32, n: Vec3| Corner {
                    p: points[i as usize],
                    n,
                    uv: flat(points[i as usize]),
                };
                let [a, b, c] = t;
                below.faces.push(Face {
                    corners: [a, b, c].map(|i| corner(i, normal)),
                    skin: self.core,
                });
                above.faces.push(Face {
                    corners: [a, c, b].map(|i| corner(i, -normal)),
                    skin: self.core,
                });
            }
        }
        (below, above)
    }
}

fn fan(out: &mut Vec<Face>, corners: &[Corner], skin: usize) {
    for i in 1..corners.len() - 1 {
        out.push(Face {
            corners: [corners[0], corners[i], corners[i + 1]],
            skin,
        });
    }
}

/// The open edges along a cut. Neighbours calculate the corners on it in the same way, so they are equal to the
/// last bit.
#[derive(Default)]
struct Rim {
    ids: HashMap<[u32; 3], usize>,
    points: Vec<Vec3>,
    /// How often an edge is open.
    edges: HashMap<(usize, usize), u32>,
}

impl Rim {
    fn id(&mut self, p: Vec3) -> usize {
        // Zero has two signs.
        let bits = (p + 0.0).to_array().map(f32::to_bits);
        *self.ids.entry(bits).or_insert_with(|| {
            self.points.push(p);
            self.points.len() - 1
        })
    }

    /// Edges that run both ways are inside the cut: they cancel each other.
    fn add(&mut self, from: Vec3, to: Vec3) {
        let (from, to) = (self.id(from), self.id(to));
        if from == to {
            return;
        }
        match self.edges.get_mut(&(to, from)) {
            Some(open) if *open > 0 => *open -= 1,
            _ => *self.edges.entry((from, to)).or_default() += 1,
        }
    }

    /// Joins the edges into outlines, each followed by its holes. Chains whose ends are far apart belong to thin
    /// skins and get no lid.
    fn outlines(self, flat: impl Fn(Vec3) -> Vec2) -> Vec<Vec<Vec<Vec3>>> {
        // A hash map has no order of its own; the same seed must give the same chunks.
        let mut edges: Vec<_> = self.edges.into_iter().collect();
        edges.sort_unstable();
        // The lid runs the other way round than the skin that it closes.
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); self.points.len()];
        let mut arriving = vec![0; self.points.len()];
        for ((from, to), count) in edges {
            for _ in 0..count {
                next[to].push(from);
                arriving[from] += 1;
            }
        }
        // Chains with a gap have to be walked from their beginning.
        let (mut starts, rest): (Vec<usize>, Vec<usize>) =
            (0..next.len()).partition(|&i| next[i].len() > arriving[i]);
        starts.extend(rest);
        let area = |ring: &Vec<Vec3>| -> f32 {
            let ring: Vec<Vec2> = ring.iter().map(|p| flat(*p)).collect();
            signed_area(&ring)
        };
        let mut outer: Vec<(f32, Vec<Vec<Vec3>>)> = Vec::new();
        let mut holes: Vec<Vec<Vec3>> = Vec::new();
        // Pieces of outlines that wait for the rest.
        let mut chains: Vec<Vec<Vec3>> = Vec::new();
        for start in starts {
            while !next[start].is_empty() {
                let mut ring = vec![self.points[start]];
                let mut at = start;
                while let Some(to) = next[at].pop() {
                    at = to;
                    if at == start {
                        break;
                    }
                    ring.push(self.points[to]);
                }
                if at != start {
                    chains.push(ring);
                    ring = mended(&mut chains);
                }
                if ring.len() < 3 {
                    continue;
                }
                match area(&ring) {
                    a if a > SPECK => outer.push((a, vec![ring])),
                    a if a < -SPECK => holes.push(ring),
                    _ => {}
                }
            }
        }
        for hole in holes {
            // A hole belongs to the smallest outline around it. Single corners may touch the outline.
            let inside = |rings: &[Vec<Vec3>]| {
                let ring: Vec<Vec2> = rings[0].iter().map(|p| flat(*p)).collect();
                let count = hole.iter().filter(|p| contains(&ring, flat(**p))).count();
                count * 2 > hole.len()
            };
            let around = outer
                .iter_mut()
                .filter(|(_, rings)| inside(rings))
                .min_by(|(a, _), (b, _)| a.total_cmp(b));
            if let Some((_, rings)) = around {
                rings.push(hole);
            }
        }
        outer.into_iter().map(|(_, rings)| rings).collect()
    }
}

/// Sews chains whose ends nearly meet, and takes out the first that has become a ring. Empty if there is none.
fn mended(chains: &mut Vec<Vec<Vec3>>) -> Vec<Vec3> {
    let end = |c: &Vec<Vec3>, last: bool| {
        let p = if last { c.last() } else { c.first() };
        p.copied().unwrap_or_default()
    };
    loop {
        let near = |a: &Vec<Vec3>, b: &Vec<Vec3>| end(a, true).distance(end(b, false)) < STITCH;
        if let Some(i) = chains.iter().position(|c| c.len() > 2 && near(c, c)) {
            return chains.swap_remove(i);
        }
        let pair = (0..chains.len())
            .flat_map(|i| (0..chains.len()).map(move |j| (i, j)))
            .find(|&(i, j)| i != j && near(&chains[i], &chains[j]));
        let Some((i, j)) = pair else {
            return Vec::new();
        };
        let tail = std::mem::take(&mut chains[j]);
        chains[i].extend(tail);
        chains.swap_remove(j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    fn joined(piece: &Piece) -> MeshData {
        let mut all = MeshData::default();
        for part in &piece.parts {
            all.append(&part.mesh, part.transform);
        }
        all
    }

    #[test]
    fn a_block_splits_into_closed_splinters_of_the_same_volume() {
        for seed in 0..6 {
            let toy = super::super::blocks::letter_block(8.0, seed, Detail::Full);
            let before = analyze(&joined(&toy.piece)).volume;
            let chunks = shatter(&toy, seed);
            assert!((8..=11).contains(&chunks.len()), "{}", chunks.len());
            let mut volume = 0.0;
            for chunk in &chunks {
                let report = analyze(&joined(&chunk.piece));
                // Slivers along the cuts do not count.
                let few = report.triangles / 20 + 8;
                assert!(report.open_edges <= few, "{seed}: {report:?}");
                assert!(
                    report.flipped <= few / 2 && report.bad_numbers == 0,
                    "{report:?}"
                );
                volume += report.volume;
            }
            assert!((volume / before - 1.0).abs() < 0.04, "{volume} of {before}");
            let mass: f32 = chunks.iter().map(|c| c.mass).sum();
            assert!(
                (mass / toy.mass - 1.0).abs() < 0.04,
                "{mass} of {}",
                toy.mass
            );
        }
    }

    #[test]
    fn every_kind_of_prop_has_remains() {
        use PropKind as P;
        for kind in [
            P::LetterBlock,
            P::Brick,
            P::Marble,
            P::Pencil,
            P::Book,
            P::SodaCan,
            P::Domino,
            P::Cardboard,
            P::Ball,
        ] {
            let started = std::time::Instant::now();
            let chunks = remains(kind, 3);
            let triangles: usize = chunks
                .iter()
                .flat_map(|c| &c.piece.parts)
                .map(|p| p.mesh.triangle_count())
                .sum();
            println!(
                "{kind:?}: {} chunks, {triangles} triangles, {:.1} ms",
                chunks.len(),
                started.elapsed().as_secs_f32() * 1000.0
            );
            assert!(chunks.len() >= 3, "{kind:?}: {}", chunks.len());
            for chunk in &chunks {
                assert!(chunk.mass > 0.0 && chunk.at.is_finite(), "{kind:?}");
                let [
                    Solid {
                        shape: SolidShape::Hull { points },
                        ..
                    },
                ] = &chunk.piece.solids[..]
                else {
                    panic!("{kind:?}: one hull expected");
                };
                assert!(points.len() >= 4, "{kind:?}: {}", points.len());
                let (lo, hi) = joined(&chunk.piece).bounds().unwrap_or_default();
                let inside = |p: &Vec3| p.cmpge(lo - 0.01).all() && p.cmple(hi + 0.01).all();
                assert!(points.iter().all(inside), "{kind:?}");
            }
        }
    }

    #[test]
    fn the_same_seed_breaks_the_same_way() {
        let at = |seed| -> Vec<Vec3> {
            remains(PropKind::Domino, seed)
                .iter()
                .map(|c| c.at)
                .collect()
        };
        assert_eq!(at(5), at(5));
        assert_ne!(at(5), at(6));
    }
}
