//! A cross-section moved along a line: rulers, cardboard sheets, planks, rails.

use crate::mesh::MeshData;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// One place the cross-section passes: where it is and which way it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub at: Vec3,
    /// Unit vector to the right of somebody walking along the line.
    pub right: Vec3,
    /// Unit vector out of the top.
    pub up: Vec3,
}

/// Sweeps a convex cross-section along the stations and closes both ends. `profile` holds
/// (right, up) offsets, counter-clockwise as seen by somebody walking along the line. Edges of the
/// profile stay sharp, the way along is smooth. UVs are in centimetres with the line along `V`, the
/// direction of wood grain.
pub fn sweep(profile: &[Vec2], stations: &[Station]) -> MeshData {
    let mut out = MeshData::default();
    if profile.len() < 3 || stations.len() < 2 {
        return out;
    }
    let mut along = vec![0.0f32];
    for pair in stations.windows(2) {
        along.push(along[along.len() - 1] + pair[0].at.distance(pair[1].at));
    }
    let place = |s: &Station, p: Vec2| s.at + s.right * p.x + s.up * p.y;
    let mut around = 0.0;
    for (i, &a) in profile.iter().enumerate() {
        let b = profile[(i + 1) % profile.len()];
        let edge = b - a;
        let outward = Vec2::new(edge.y, -edge.x).normalize_or(Vec2::Y);
        let base = out.positions.len() as u32;
        for (station, v) in stations.iter().zip(&along) {
            let normal = (station.right * outward.x + station.up * outward.y).normalize_or(Vec3::Y);
            out.vertex(place(station, a), normal, Vec2::new(around, *v));
            out.vertex(
                place(station, b),
                normal,
                Vec2::new(around + edge.length(), *v),
            );
        }
        around += edge.length();
        for k in 0..stations.len() as u32 - 1 {
            let [a0, b0, a1, b1] = [0, 1, 2, 3].map(|n| base + 2 * k + n);
            out.triangle(a0, b1, b0);
            out.triangle(a0, a1, b1);
        }
    }
    let (first, last) = (stations[0], stations[stations.len() - 1]);
    for (station, front) in [(first, false), (last, true)] {
        let ahead = station.up.cross(station.right);
        let normal = if front { ahead } else { -ahead };
        let base = out.positions.len() as u32;
        for &p in profile {
            out.vertex(place(&station, p), normal, p);
        }
        for i in 1..profile.len() as u32 - 1 {
            if front {
                out.triangle(base, base + i + 1, base + i);
            } else {
                out.triangle(base, base + i, base + i + 1);
            }
        }
    }
    out
}

/// The cross-section of a slab whose top is at height 0: `half` wide to each side, `depth` deep,
/// with its upper edges taken off by `chamfer`.
pub fn slab_profile(half: f32, depth: f32, chamfer: f32) -> Vec<Vec2> {
    let c = chamfer.min(half * 0.4).min(depth * 0.45);
    vec![
        Vec2::new(-half + c, -depth),
        Vec2::new(half - c, -depth),
        Vec2::new(half, -depth + c),
        Vec2::new(half, -c),
        Vec2::new(half - c, 0.0),
        Vec2::new(-half + c, 0.0),
        Vec2::new(-half, -c),
        Vec2::new(-half, -depth + c),
    ]
}

/// Longest stretch of a triangle along the thing before it is cut in two for bending.
const FACET: f32 = 2.0;

/// Bends a straight thing, like a ruler, along a line. It was made lying along `Z` with its middle at the
/// origin and its far end toward `-Z`; its top, at height `top`, then follows the line. `line` tells the
/// place at every distance from the near end, `length` how long the thing is.
pub fn bend(mesh: &MeshData, length: f32, top: f32, line: &dyn Fn(f32) -> Station) -> MeshData {
    let mut out = cut_across(mesh);
    for (position, normal) in out.positions.iter_mut().zip(&mut out.normals) {
        let place = line(length / 2.0 - position.z);
        let ahead = place.up.cross(place.right);
        *position = place.at + place.right * position.x + place.up * (position.y - top);
        *normal = (place.right * normal.x + place.up * normal.y - ahead * normal.z)
            .normalize_or(place.up);
    }
    out
}

/// Halves long edges until no triangle spans more than [`FACET`] along `Z`. Whether an edge is cut
/// depends on nothing but the edge, so neighbours stay closed.
fn cut_across(mesh: &MeshData) -> MeshData {
    let mut out = MeshData {
        indices: Vec::with_capacity(mesh.indices.len() * 2),
        ..mesh.clone()
    };
    let mut halves: HashMap<(u32, u32), u32> = HashMap::default();
    let mut waiting: Vec<[u32; 3]> = mesh.indices.as_chunks::<3>().0.to_vec();
    while let Some(t) = waiting.pop() {
        let span = |k: usize| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            (out.positions[a as usize].z - out.positions[b as usize].z).abs()
        };
        let (mut k, mut longest) = (0, span(0));
        for other in 1..3 {
            if span(other) > longest {
                (k, longest) = (other, span(other));
            }
        }
        if longest <= FACET {
            out.indices.extend(t);
            continue;
        }
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let middle = *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let (i, j) = (a as usize, b as usize);
            let position = (out.positions[i] + out.positions[j]) / 2.0;
            let normal = (out.normals[i] + out.normals[j]).normalize_or(out.normals[i]);
            let uv = (out.uvs[i] + out.uvs[j]) / 2.0;
            out.vertex(position, normal, uv)
        });
        waiting.extend([[a, middle, c], [middle, b, c]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_look_outward_along_a_bend() {
        let stations: Vec<Station> = (0..=12)
            .map(|i| {
                let turn = i as f32 * 0.12;
                let ahead = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
                Station {
                    at: Quat::from_rotation_y(turn) * Vec3::new(20.0, i as f32 * 0.3, 0.0),
                    right: ahead.cross(Vec3::Y),
                    up: Vec3::Y,
                }
            })
            .collect();
        let mesh = sweep(&slab_profile(5.0, 1.0, 0.2), &stations);
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            let face = (b - a).cross(c - a);
            let normal = mesh.normals[t[0] as usize];
            assert!(face.dot(normal) > 0.0, "winding and normal disagree");
        }
        // Straight up from the middle of the top is outside, straight down is inside.
        let top = mesh
            .normals
            .iter()
            .zip(&mesh.positions)
            .filter(|(n, _)| n.y > 0.9);
        assert!(top.count() > 10);
    }

    #[test]
    fn a_bent_board_keeps_its_size_and_follows_the_line() {
        let board = crate::mesh::rounded_box(Vec3::new(5.0, 0.6, 40.0), 0.1, 2)
            .transformed(Transform::from_xyz(0.0, 0.6, 0.0));
        // An arc of radius 100 going up.
        let line = |s: f32| {
            let (sin, cos) = (s / 100.0).sin_cos();
            Station {
                at: Vec3::new(0.0, 100.0 - 100.0 * cos, -100.0 * sin),
                right: Vec3::X,
                up: Vec3::new(0.0, cos, sin),
            }
        };
        let bent = bend(&board, 80.0, 1.2, &line);
        let far = |p: &Vec3| (*p - Vec3::new(0.0, 100.0, 0.0)).with_x(0.0).length();
        for p in &bent.positions {
            assert!((99.9..101.3).contains(&far(p)), "{p} strays");
        }
        for t in bent.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| bent.positions[i as usize]);
            let face = (b - a).cross(c - a);
            assert!(face.length() < 1e-5 || face.dot(bent.normals[t[0] as usize]) > 0.0);
        }
        assert!(bent.triangle_count() > board.triangle_count());
    }
}
