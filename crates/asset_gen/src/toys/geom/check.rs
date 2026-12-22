//! Measuring a mesh: is it closed, does it face outward, how big is it. Used by the tests of every
//! generator and by the export tool.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub triangles: usize,
    /// Edges that have no partner running the other way: holes.
    pub open_edges: usize,
    /// Where one of them begins, to find it.
    pub open_at: Option<Vec3>,
    /// Edges used twice in the same direction: overlapping or inside-out neighbours.
    pub doubled_edges: usize,
    /// Triangles that disagree with their vertex normals.
    pub flipped: usize,
    /// Triangles without area.
    pub degenerate: usize,
    /// Positions, normals or UVs that are not finite numbers, or normals that are not unit length.
    pub bad_numbers: usize,
    /// Signed volume: positive when the triangles face outward.
    pub volume: f32,
    pub min: Vec3,
    pub max: Vec3,
}

impl Report {
    /// Closed, consistent and without empty triangles.
    pub fn watertight(&self) -> bool {
        self.triangles > 0
            && self.open_edges == 0
            && self.doubled_edges == 0
            && self.degenerate == 0
            && self.bad_numbers == 0
    }

    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }
}

/// Corners closer together than a part of this many per unit count as the same.
const CELLS: f32 = 2000.0;

fn key(p: Vec3) -> [i64; 3] {
    p.to_array().map(|v| (v * CELLS).round() as i64)
}

/// Numbers for places. The same corner calculated in two ways gets the same number.
#[derive(Default)]
pub struct Places {
    ids: HashMap<[i64; 3], usize>,
    places: Vec<Vec3>,
}

impl Places {
    pub fn id(&mut self, p: Vec3) -> usize {
        // Two calculations of one corner can fall into two neighbouring cells: look into all near ones.
        let low = (p * CELLS).floor();
        for k in 0..8 {
            let cell = low + Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32);
            if let Some(&id) = self.ids.get(&cell.to_array().map(|v| v as i64))
                && self.places[id].distance_squared(p) < (0.5 / CELLS).powi(2)
            {
                return id;
            }
        }
        self.places.push(p);
        self.ids.insert(key(p), self.places.len() - 1);
        self.places.len() - 1
    }

    pub fn at(&self, id: usize) -> Vec3 {
        self.places[id]
    }
}

pub fn analyze(mesh: &MeshData) -> Report {
    let mut report = Report {
        triangles: mesh.triangle_count(),
        ..Report::default()
    };
    let Some((lo, hi)) = mesh.bounds() else {
        return report;
    };
    (report.min, report.max) = (lo, hi);
    let center = (lo + hi) / 2.0;
    let mut places = Places::default();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    let all_finite = |v: Vec3| v.is_finite();
    report.bad_numbers += mesh.positions.iter().filter(|p| !all_finite(**p)).count();
    report.bad_numbers += mesh
        .normals
        .iter()
        .filter(|n| !all_finite(**n) || (n.length() - 1.0).abs() > 0.02)
        .count();
    report.bad_numbers += mesh.uvs.iter().filter(|uv| !uv.is_finite()).count();
    let mut volume = 0.0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| mesh.positions[i as usize]);
        let [ia, ib, ic] = [a, b, c].map(|p| places.id(p));
        for (from, to) in [(ia, ib), (ib, ic), (ic, ia)] {
            if from != to {
                *edges.entry((from, to)).or_default() += 1;
            }
        }
        let face = (b - a).cross(c - a);
        if face.length_squared() < 1e-12 {
            report.degenerate += 1;
            continue;
        }
        let normal: Vec3 = tri.iter().map(|i| mesh.normals[*i as usize]).sum();
        if face.dot(normal) < 0.0 {
            report.flipped += 1;
        }
        volume += (a - center).dot((b - center).cross(c - center)) / 6.0;
    }
    report.volume = volume;
    for (&(from, to), &count) in &edges {
        if count > 1 {
            report.doubled_edges += 1;
        }
        if !edges.contains_key(&(to, from)) {
            report.open_edges += 1;
            report.open_at = Some(places.at(from));
        }
    }
    report
}

/// Makes new smooth normals for a mesh that has been bent or dented. Vertices for which `keep` is true hold on
/// to theirs: usually where the mesh meets a flat neighbour.
pub fn smooth_normals(mesh: &mut MeshData, keep: impl Fn(Vec3) -> bool) {
    let mut sums: HashMap<[i64; 3], Vec3> = HashMap::new();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| mesh.positions[i as usize]);
        let face = (b - a).cross(c - a);
        for p in [a, b, c] {
            *sums.entry(key(p)).or_default() += face;
        }
    }
    for (p, n) in mesh.positions.iter().zip(&mut mesh.normals) {
        if !keep(*p) {
            *n = sums.get(&key(*p)).map_or(*n, |s| s.normalize_or(*n));
        }
    }
}

/// Volume of a closed mesh and its centre of mass, assuming even density.
pub fn volume_and_center(mesh: &MeshData) -> (f32, Vec3) {
    let mut volume = 0.0;
    let mut moment = Vec3::ZERO;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| mesh.positions[i as usize]);
        let v = a.dot(b.cross(c)) / 6.0;
        volume += v;
        moment += (a + b + c) / 4.0 * v;
    }
    if volume.abs() < 1e-9 {
        return (
            0.0,
            mesh.bounds().map_or(Vec3::ZERO, |(l, h)| (l + h) / 2.0),
        );
    }
    (volume, moment / volume)
}
