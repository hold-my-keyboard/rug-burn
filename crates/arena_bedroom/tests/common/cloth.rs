//! Cloth beside hard things, as the player sees it. Every cloth is cut along the surfaces it meets.
//!
//! Cloth that lies on a board, or sinks into it a little, stays in one piece outside of the wood. Cloth that
//! goes through a board falls into several pieces, and the smaller ones are what one sees on the wrong side.

#![allow(dead_code, reason = "the test and the tools use different parts of it")]

use arena_bedroom::level::Level;
use asset_gen::prelude::*;
use asset_gen::simplify;
use avian3d::parry::query::{PointQuery, Ray, RayCast};
use avian3d::parry::shape::TriMesh;
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// The view for which levels of detail are chosen: a picture 1440 high through the usual lens.
const FOCAL: f32 = 1250.0;
/// What `arena_bedroom::look` and `render_rt::lod` do, see there.
const SIMPLE: usize = 160;
const LEVELS: usize = 4;
const HYSTERESIS: f32 = 0.2;
/// Corners closer together than this are one.
const WELD: f32 = 1e-3;

/// One visible mesh in the room.
pub struct Shape {
    pub name: &'static str,
    pub surface: Surface,
    pub cloth: bool,
    pub mesh: TriMesh,
    pub lo: Vec3,
    pub hi: Vec3,
}

pub fn is_cloth(kind: SurfaceKind) -> bool {
    use SurfaceKind as K;
    matches!(
        kind,
        K::BedSheet | K::Quilt | K::Knit | K::Denim | K::Canvas | K::Plush | K::Terry | K::Nylon
    )
}

/// The level the game shows of a mesh with this radius, coming closer from far away.
fn level(radius: f32, far: f32) -> usize {
    let allowed = 1.0 - HYSTERESIS;
    let error = |level: usize| {
        simplify::max_error(level) * 2.0 * radius * FOCAL / (far - radius).max(0.1)
    };
    (1..LEVELS).rev().find(|l| error(*l) <= allowed).unwrap_or(0)
}

/// The mesh of a part as it is drawn from this far away, in the place where it is. 0 is the finest.
fn drawn(part: &PiecePart, far: f32) -> MeshData {
    let mut mesh = part.mesh.clone();
    let Some((lo, hi)) = mesh.bounds() else {
        return mesh;
    };
    let middle = (lo + hi) / 2.0;
    if far <= 0.0 || mesh.triangle_count() <= SIMPLE || part.name == "print" {
        return mesh;
    }
    let radius = mesh
        .positions
        .iter()
        .map(|p| p.distance(middle))
        .fold(0.0, f32::max);
    let level = level(radius * part.transform.scale.max_element(), far);
    if level == 0 {
        return mesh;
    }
    mesh.positions.iter_mut().for_each(|p| *p -= middle);
    // Not from the cache on disk: that belongs to the game.
    let mut mesh = simplify::levels_uncached(&mesh, LEVELS).swap_remove(level);
    mesh.positions.iter_mut().for_each(|p| *p += middle);
    mesh
}

impl Shape {
    pub fn new(part: &PiecePart, far: f32) -> Option<Self> {
        let mesh = drawn(part, far);
        let points: Vec<Vec3> = mesh
            .positions
            .iter()
            .map(|p| part.transform.transform_point(*p))
            .collect();
        let lo = points.iter().copied().reduce(Vec3::min)?;
        let hi = points.iter().copied().reduce(Vec3::max)?;
        let triangles = mesh.indices.as_chunks::<3>().0.to_vec();
        Some(Self {
            name: part.name,
            surface: part.surface,
            cloth: is_cloth(part.surface.kind),
            mesh: TriMesh::new(points, triangles).ok()?,
            lo,
            hi,
        })
    }

    pub fn meets(&self, other: &Self) -> bool {
        self.lo.cmple(other.hi).all() && self.hi.cmpge(other.lo).all()
    }

    /// Where the line from `a` to `b` goes through the surface: distances from `a`, and whether it goes in.
    pub fn crossings(&self, a: Vec3, b: Vec3) -> Vec<(f32, bool)> {
        let (lo, hi) = (a.min(b), a.max(b));
        let length = a.distance(b);
        let mut out = Vec::new();
        if length < WELD || !(self.lo.cmple(hi).all() && self.hi.cmpge(lo).all()) {
            return out;
        }
        let way = (b - a) / length;
        let mut from = 0.0;
        while out.len() < 12 && from < length {
            let ray = Ray::new(a + way * from, way);
            let hit = self
                .mesh
                .cast_local_ray_and_get_normal(&ray, length - from, false);
            let Some(hit) = hit else { break };
            let at = from + hit.time_of_impact;
            out.push((at, !self.mesh.is_backface(hit.feature)));
            from = at + WELD;
        }
        out
    }
}

/// Groups of things that belong together.
struct Groups(Vec<u32>);

impl Groups {
    fn new(count: usize) -> Self {
        Self((0..count as u32).collect())
    }

    fn of(&mut self, i: u32) -> u32 {
        let mut root = i;
        while self.0[root as usize] != root {
            root = self.0[root as usize];
        }
        let mut next = i;
        while self.0[next as usize] != root {
            next = std::mem::replace(&mut self.0[next as usize], root);
        }
        root
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// A mesh as a net of corners and edges, without the seams of its texture.
pub struct Net {
    pub corners: Vec<Vec3>,
    pub edges: Vec<[u32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    /// Number of the piece of cloth each corner belongs to: a pile is many pieces in one mesh.
    piece: Vec<u32>,
}

impl Net {
    pub fn new(shape: &Shape) -> Self {
        let mut known: BTreeMap<[i32; 3], u32> = BTreeMap::new();
        let mut corners = Vec::new();
        let ids: Vec<u32> = shape
            .mesh
            .vertices()
            .iter()
            .map(|p| {
                let key = (*p / WELD).round().to_array().map(|v| v as i32);
                *known.entry(key).or_insert_with(|| {
                    corners.push(*p);
                    corners.len() as u32 - 1
                })
            })
            .collect();
        let triangles: Vec<[u32; 3]> = shape
            .mesh
            .indices()
            .iter()
            .map(|t| t.map(|i| ids[i as usize]))
            .collect();
        let edges: BTreeSet<[u32; 2]> = triangles
            .iter()
            .flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]])
            .map(|[a, b]| [*a.min(b), *a.max(b)])
            .filter(|[a, b]| a != b)
            .collect();
        let edges: Vec<[u32; 2]> = edges.into_iter().collect();
        let mut groups = Groups::new(corners.len());
        for [a, b] in &edges {
            groups.join(*a, *b);
        }
        let piece = (0..corners.len() as u32).map(|i| groups.of(i)).collect();
        Self {
            corners,
            edges,
            triangles,
            piece,
        }
    }
}

/// A bit of cloth on the wrong side of something hard.
#[derive(Clone, Debug)]
pub struct Bit {
    /// How far it sticks out, and how much of it there is.
    pub out: f32,
    pub area: f32,
    pub lo: Vec3,
    pub hi: Vec3,
    /// Its corner furthest out.
    pub tip: Vec3,
    pub corners: Vec<Vec3>,
}

/// Cuts a cloth along the surface of a hard thing. What is left outside in more than one place has gone
/// through; the largest piece is where the cloth belongs, the others are returned.
pub fn bits(net: &Net, hard: &Shape) -> Vec<Bit> {
    let count = net.corners.len();
    let mut groups = Groups::new(count);
    // Which side of the surface the ends of a cut edge are on: more than 0 is outside.
    let mut side = vec![0i32; count];
    let mut cut = false;
    for [a, b] in &net.edges {
        let hits = hard.crossings(net.corners[*a as usize], net.corners[*b as usize]);
        let (Some(first), Some(last)) = (hits.first(), hits.last()) else {
            groups.join(*a, *b);
            continue;
        };
        cut = true;
        side[*a as usize] += if first.1 { 1 } else { -1 };
        side[*b as usize] += if last.1 { -1 } else { 1 };
    }
    if !cut {
        return Vec::new();
    }
    let mut votes: BTreeMap<u32, i32> = BTreeMap::new();
    let mut area: BTreeMap<u32, f32> = BTreeMap::new();
    for i in 0..count as u32 {
        *votes.entry(groups.of(i)).or_default() += side[i as usize];
    }
    for t in &net.triangles {
        let [a, b, c] = t.map(|i| net.corners[i as usize]);
        let share = (b - a).cross(c - a).length() / 6.0;
        for i in t {
            *area.entry(groups.of(*i)).or_default() += share;
        }
    }
    // The outside parts of every piece of cloth, the largest first.
    let mut outside: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (group, votes) in &votes {
        if *votes > 0 {
            let piece = net.piece[*group as usize];
            outside.entry(piece).or_default().push(*group);
        }
    }
    let mut wrong = BTreeSet::new();
    for groups in outside.values_mut() {
        groups.sort_by(|a, b| area.get(b).unwrap_or(&0.0).total_cmp(area.get(a).unwrap_or(&0.0)));
        wrong.extend(groups.iter().skip(1).copied());
    }
    let mut members: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    for i in 0..count as u32 {
        let group = groups.of(i);
        if wrong.contains(&group) {
            members
                .entry(group)
                .or_default()
                .push(net.corners[i as usize]);
        }
    }
    members
        .into_iter()
        .map(|(group, corners)| {
            let away = |p: &Vec3| hard.mesh.project_local_point(*p, false).point.distance(*p);
            let (out, tip) = corners
                .iter()
                .map(|p| (away(p), *p))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or_default();
            Bit {
                out,
                area: area.get(&group).copied().unwrap_or_default(),
                lo: corners.iter().copied().fold(Vec3::MAX, Vec3::min),
                hi: corners.iter().copied().fold(Vec3::MIN, Vec3::max),
                tip,
                corners,
            }
        })
        .collect()
}

/// Directions to look into from a point: a cube's faces, edges and corners.
fn directions() -> impl Iterator<Item = Vec3> {
    (0..27)
        .map(|n| Vec3::new((n % 3) as f32, (n / 3 % 3) as f32, (n / 9) as f32) - Vec3::ONE)
        .filter(|d| *d != Vec3::ZERO)
        .map(Vec3::normalize)
}

/// The first thing on the way from a point: how far, whether one sees it from outside, and which.
pub fn look<'a>(
    shapes: &'a [Shape],
    from: Vec3,
    way: Vec3,
    reach: f32,
) -> Option<(f32, bool, &'a Shape, Vec3)> {
    let slow = Vec3::select(way.abs().cmplt(Vec3::splat(1e-6)), Vec3::splat(1e-6), way);
    let inverse = slow.recip();
    let mut best = reach;
    let mut found = None;
    for shape in shapes {
        let (t1, t2) = ((shape.lo - from) * inverse, (shape.hi - from) * inverse);
        let near = t1.min(t2).max_element().max(0.0);
        let far = t1.max(t2).min_element();
        if near > far + 1e-3 || near > best {
            continue;
        }
        let ray = Ray::new(from, way);
        if let Some(hit) = shape
            .mesh
            .cast_local_ray_and_get_normal(&ray, best, false)
        {
            best = hit.time_of_impact;
            let front = !shape.mesh.is_backface(hit.feature);
            found = Some((best, front, shape, hit.normal));
        }
    }
    found
}

/// The share of directions in which a point is open to view for at least `reach`. 0 inside of something.
pub fn open(shapes: &[Shape], point: Vec3, reach: f32) -> f32 {
    let free = directions().filter(|way| look(shapes, point + *way * 0.02, *way, reach).is_none());
    free.count() as f32 / 26.0
}

/// Every fixed part of the room, as seen from this far away.
pub fn room(level: &Level, far: f32) -> Vec<Shape> {
    level
        .piece
        .parts
        .iter()
        .filter_map(|p| Shape::new(p, far))
        .collect()
}
