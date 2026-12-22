//! Looks at a piece from every side it can be seen from, for two faults that pictures hide:
//!
//! * Faces that lie in one plane. The renderer cannot decide between them: they flicker in the raster
//!   passes, and rays leaving one of them hit the other.
//! * Back faces: skins that are inside-out, and boards whose left-out side can be seen after all. The
//!   renderer draws nothing or black there.

use super::check::triangles;
use super::drive::down;
use crate::piece::Piece;
use bevy::prelude::*;
use std::collections::BTreeMap;

/// Faces looking the same way must be this far apart, if the cosine between them is above [`SAME_WAY`].
const APART: f32 = 0.006;
const SAME_WAY: f32 = 0.9995;
/// Rays per side of the box around a piece.
const RAYS: usize = 220;
/// Fewer rays than this on one pair are lucky hits on an edge, or round things that touch.
const CHANCE: usize = 25;
/// Rays on something flat are at least this far apart.
const FINEST: f32 = 0.02;

/// Where a piece is looked at from.
#[derive(Clone, Copy)]
pub enum Seen {
    /// It stands on something: nobody sees its underside.
    Standing,
    /// It hangs on a wall at `z = 0`: nobody sees what is behind that.
    Hanging,
    /// From the middle outwards, for the room between two corners.
    Inside(Vec3, Vec3),
}

/// One line for every pair of parts with a fault, seen from one side.
pub fn faults(piece: &Piece, seen: Seen) -> Vec<String> {
    let mut report = Vec::new();
    for direction in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        let hidden = match seen {
            Seen::Standing => direction == Vec3::NEG_Y,
            Seen::Hanging => direction == Vec3::Z,
            Seen::Inside(..) => false,
        };
        if hidden {
            continue;
        }
        // Turned so that faces looking along `direction` look up.
        let turn = Quat::from_rotation_arc(direction, Vec3::Y);
        let mut faces = Vec::new();
        for part in &piece.parts {
            for t in triangles(&part.mesh) {
                let at = |i: usize| turn * part.transform.transform_point(part.mesh.positions[i]);
                let corners = t.map(at);
                let normal = (corners[1] - corners[0])
                    .cross(corners[2] - corners[0])
                    .normalize_or_zero();
                // Faces seen exactly from their edge have no size.
                if normal.y.abs() > 1e-6 {
                    faces.push(Face {
                        name: part.name,
                        corners,
                        normal,
                    });
                }
            }
        }
        // Just before the middle, where the lamp hangs.
        let ceiling = match seen {
            Seen::Inside(..) => 0.42,
            _ => 1.0,
        };
        let in_sight = |place: Vec3| {
            let place = turn.inverse() * place;
            match seen {
                Seen::Standing => true,
                Seen::Hanging => place.z < -1e-3,
                Seen::Inside(min, max) => {
                    place.cmpgt(min - 0.5).all() && place.cmplt(max + 0.5).all()
                }
            }
        };
        for (fault, (count, place)) in look_down(&faces, ceiling, in_sight) {
            if count >= CHANCE {
                let place = turn.inverse() * place;
                report.push(format!(
                    "{fault} looking {direction}, {count} rays, for example at {place:.2}"
                ));
            }
        }
    }
    report
}

struct Face<'a> {
    name: &'a str,
    corners: [Vec3; 3],
    normal: Vec3,
}

/// Counts the faults that rays from above meet, by description, with the first place for each. The rays
/// start at the share `ceiling` of the height.
fn look_down(
    faces: &[Face],
    ceiling: f32,
    in_sight: impl Fn(Vec3) -> bool,
) -> BTreeMap<String, (usize, Vec3)> {
    let corners = || faces.iter().flat_map(|f| f.corners);
    let lo = corners().reduce(Vec3::min).unwrap_or_default();
    let hi = corners().reduce(Vec3::max).unwrap_or_default();
    let cell = ((hi - lo).xz() / RAYS as f32).max(Vec2::splat(FINEST));
    let start = lo.y + (hi.y + 1.0 - lo.y) * ceiling;
    // Which faces can lie under a ray.
    let mut bins: Vec<Vec<usize>> = vec![Vec::new(); RAYS * RAYS];
    for (index, face) in faces.iter().enumerate() {
        let last = UVec2::splat(RAYS as u32 - 1);
        let index_of = |p: Vec3| ((p - lo).xz() / cell).as_uvec2().min(last);
        let [a, b, c] = face.corners;
        let (from, to) = (index_of(a.min(b).min(c)), index_of(a.max(b).max(c)));
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                bins[z as usize * RAYS + x as usize].push(index);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (bin, near) in bins.iter().enumerate() {
        // Off the middle, because pieces are symmetric and their edges like to be there.
        let at = Vec2::new((bin % RAYS) as f32 + 0.37, (bin / RAYS) as f32 + 0.61) * cell;
        let from = Vec3::new(lo.x + at.x, start, lo.z + at.y);
        let mut hits: Vec<(f32, &Face)> = near
            .iter()
            .filter_map(|i| Some((down(from, faces[*i].corners)?, &faces[*i])))
            .collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some(&(top, first)) = hits.first() else {
            continue;
        };
        if !in_sight(from.with_y(top)) {
            continue;
        }
        let second = hits[1..]
            .iter()
            .find(|(_, f)| f.normal.dot(first.normal) > SAME_WAY);
        let fault = if first.normal.y < 0.0 {
            format!("back of `{}`", first.name)
        } else if let Some((_, second)) = second.filter(|(y, _)| top - y < APART) {
            let (a, b) = (first.name, second.name);
            format!("`{}` and `{}` in one plane", a.min(b), a.max(b))
        } else {
            continue;
        };
        out.entry(fault).or_insert((0, from.with_y(top))).0 += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Mount;
    use crate::furniture::{RoomSpec, catalog};
    use crate::piece::Detail;

    #[test]
    fn only_front_faces_can_be_seen_and_none_share_a_plane() {
        let mut bad = Vec::new();
        for entry in catalog() {
            let piece = (entry.build)(Detail::Full);
            let seen = match entry.mount {
                Mount::Room => {
                    let room = RoomSpec::default();
                    Seen::Inside(room.min, room.max)
                }
                Mount::Wall => Seen::Hanging,
                Mount::Floor => Seen::Standing,
            };
            for line in faults(&piece, seen) {
                bad.push(format!("{}: {line}", entry.name));
            }
        }
        assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
    }
}
