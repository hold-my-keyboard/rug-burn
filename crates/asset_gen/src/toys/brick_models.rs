//! Things built from interlocking bricks that stand still: scenery made of many bricks at the price of a few. What
//! cars should be able to knock over is a group of loose bricks instead, see [`super::bricks`].

use super::bricks::{COLORS, COURSE, GAP, PITCH, STUD_HEIGHT, STUD_RADIUS, brick};
use super::geom::carve::{face, wrap};
use super::geom::poly::{offset_left, rounded_rect};
use super::geom::{Profile, Rng, revolve, rounded_corners};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::collections::{BTreeMap, HashSet};
use std::f32::consts::FRAC_PI_2;

/// One brick of a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laid {
    /// Its corner with the smallest `x` and `z`, counted in studs, and its course: 0 stands on the ground.
    pub at: IVec3,
    pub studs: UVec2,
    /// Index into [`COLORS`].
    pub color: usize,
}

/// A brick `x` by `z` studs large at stud `at.x`, course `at.y`, stud `at.z`.
fn laid(at: (i32, i32, i32), studs: (u32, u32), color: usize) -> Laid {
    Laid {
        at: IVec3::new(at.0, at.1, at.2),
        studs: UVec2::new(studs.0, studs.1),
        color,
    }
}

/// Many bricks as one piece that never moves: a mesh for each colour, and only the studs that are not inside another
/// brick. Stud (0, 0) of the model has its corner on the origin.
pub fn brick_model(bricks: &[Laid], detail: Detail) -> Piece {
    let mut out = Piece::default();
    let taken: HashSet<IVec3> = bricks.iter().flat_map(|b| cells(b, 0)).collect();
    let stud = plain_stud();
    let mut meshes: BTreeMap<usize, MeshData> = BTreeMap::new();
    for b in bricks {
        let size = Vec3::new(b.studs.x as f32 * PITCH, COURSE, b.studs.y as f32 * PITCH);
        let corner = b.at.as_vec3() * Vec3::new(PITCH, COURSE, PITCH);
        let center = corner + size / 2.0;
        out.add_box(
            center,
            size / 2.0 - Vec3::new(GAP, 0.0, GAP),
            GroundSurface::HardPlastic,
        );
        if !detail.visuals() {
            continue;
        }
        let mesh = meshes.entry(b.color % COLORS.len()).or_default();
        let foot = Transform::from_translation(center.with_y(corner.y));
        mesh.append(&body(b.studs), foot);
        for above in cells(b, 1).filter(|c| !taken.contains(c)) {
            let at = (above.as_vec3() + Vec3::new(0.5, 0.0, 0.5)) * Vec3::new(PITCH, COURSE, PITCH);
            mesh.append(&stud, Transform::from_translation(at));
        }
    }
    for (color, mesh) in meshes {
        let plastic = Surface::tinted(SurfaceKind::BrickPlastic, COLORS[color]);
        out.add_part("bricks", mesh, plastic, Transform::IDENTITY);
    }
    out
}

/// The stud cells of a brick, or those `up` courses above it.
fn cells(b: &Laid, up: i32) -> impl Iterator<Item = IVec3> + use<> {
    let (at, studs) = (b.at + IVec3::Y * up, b.studs.as_ivec2());
    (0..studs.x).flat_map(move |x| (0..studs.y).map(move |z| at + IVec3::new(x, 0, z)))
}

/// A closed brick without its inside, standing on the origin.
fn body(studs: UVec2) -> MeshData {
    let half = studs.as_vec2() * PITCH / 2.0 - Vec2::splat(GAP);
    let outline = rounded_rect(-half, half, 0.12, 1);
    let edge = 0.06;
    let side = Profile::line_with(
        &[
            Vec2::new(-edge, 0.0),
            Vec2::new(0.0, edge),
            Vec2::new(0.0, COURSE - edge),
            Vec2::new(-edge, COURSE),
        ],
        1.0,
    );
    let mut out = MeshData::default();
    wrap(&mut out, &outline, &side);
    let rim = offset_left(&outline, edge);
    face(&mut out, &rim, &[], COURSE, true);
    face(&mut out, &rim, &[], 0.0, false);
    out.transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)))
}

/// A stud without the dimple.
fn plain_stud() -> MeshData {
    let ring = rounded_corners(
        &[
            (Vec2::new(0.0, -0.02), 0.0),
            (Vec2::new(STUD_RADIUS, -0.02), 0.0),
            (Vec2::new(STUD_RADIUS, STUD_HEIGHT), 0.07),
            (Vec2::new(0.0, STUD_HEIGHT), 0.0),
        ],
        true,
        1,
    );
    revolve(&Profile::ring(&ring), 14, STUD_RADIUS)
}

/// Lays bricks for a straight wall two studs thick, `courses` high, in running bond. `along_x` picks its direction.
fn wall(
    out: &mut Vec<Laid>,
    from: (i32, i32),
    length: i32,
    courses: std::ops::Range<i32>,
    along_x: bool,
    mut color: impl FnMut() -> usize,
) {
    for y in courses {
        let mut s = 0;
        let mut first = if y % 2 == 0 { 4 } else { 2 };
        while s < length {
            let studs = first.min(length - s);
            first = 4;
            let (at, size) = if along_x {
                ((from.0 + s, y, from.1), (studs as u32, 2))
            } else {
                ((from.0, y, from.1 + s), (2, studs as u32))
            };
            out.push(laid(at, size, color()));
            s += studs;
        }
    }
}

/// A square tower of 4 by 4 studs with battlements.
fn tower(
    out: &mut Vec<Laid>,
    at: (i32, i32),
    courses: i32,
    crown: bool,
    mut color: impl FnMut() -> usize,
) {
    for y in 0..courses {
        for k in [0, 2] {
            out.push(if y % 2 == 0 {
                laid((at.0, y, at.1 + k), (4, 2), color())
            } else {
                laid((at.0 + k, y, at.1), (2, 4), color())
            });
        }
    }
    if crown {
        for (x, z) in [(0, 0), (3, 0), (0, 3), (3, 3)] {
            out.push(laid((at.0 + x, courses, at.1 + z), (1, 1), color()));
        }
    }
}

/// Footprint of [`brick_fort`] in units: it reaches from the origin to here.
pub const FORT: Vec2 = Vec2::new(18.0 * PITCH, 14.0 * PITCH);

/// A castle that somebody is still building: two towers, a gate that looks to `+Z`, one side wall unfinished and
/// loose bricks lying around. The corner of its ground plan is on the origin, see [`FORT`].
pub fn brick_fort(seed: u32, detail: Detail) -> Piece {
    let mut rng = Rng::new(seed ^ 0xF027);
    // Two main colours, and now and then whatever was at hand.
    let main = [[4, 0], [6, 4], [2, 1], [3, 2]][seed as usize % 4];
    let mut draw = rng.fork(1);
    let mut color = move || {
        if draw.chance(0.10) {
            draw.below(COLORS.len() as u32) as usize
        } else {
            main[usize::from(draw.chance(0.38))]
        }
    };
    let mut bricks = Vec::new();
    let front = 10;
    tower(&mut bricks, (0, front), 8, true, &mut color);
    tower(&mut bricks, (14, front), 6, false, &mut color);
    // The gate: four studs free, a beam above it.
    wall(&mut bricks, (4, front + 1), 3, 0..3, true, &mut color);
    wall(&mut bricks, (11, front + 1), 3, 0..3, true, &mut color);
    wall(&mut bricks, (4, front + 1), 10, 3..5, true, &mut color);
    for x in [4, 7, 10, 12] {
        bricks.push(laid((x, 5, front + 1), (1, 2), color()));
    }
    wall(&mut bricks, (0, 0), 10, 0..4, false, &mut color);
    for z in [0, 3, 6] {
        bricks.push(laid((0, 4, z), (2, 1), color()));
    }
    wall(&mut bricks, (16, 4), 6, 0..2, false, &mut color);
    wall(&mut bricks, (2, 0), 14, 0..3, true, &mut color);
    bricks.push(laid((2, 3, 0), (4, 2), color()));
    bricks.push(laid((6, 3, 0), (2, 2), color()));
    let mut out = brick_model(&bricks, detail);

    // Loose ones, in front of the unfinished side.
    for (x, z, up) in [
        (20.6, 9.0, true),
        (19.4, 13.4, false),
        (21.8, 16.6, true),
        (16.0, 18.4, true),
    ] {
        let toy = brick(
            UVec2::new(if rng.chance(0.6) { 4 } else { 2 }, 2),
            COLORS[rng.below(COLORS.len() as u32) as usize],
            detail,
        );
        let turn = Quat::from_rotation_y(rng.range(0.0, 3.0));
        let (tilt, lift) = if up {
            (Quat::IDENTITY, 0.0)
        } else {
            // On its side.
            (Quat::from_rotation_x(FRAC_PI_2), PITCH - GAP)
        };
        let at = Vec3::new(x * PITCH, lift, z * PITCH);
        let place = Transform::from_translation(at).with_rotation(turn * tilt);
        out.place(toy.piece, place);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn models_are_closed_and_cheap() {
        let fort = brick_fort(0, Detail::Full);
        let mut triangles = 0;
        for part in &fort.parts {
            let report = analyze(&part.mesh);
            triangles += report.triangles;
            assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        }
        println!("fort: {} parts, {triangles} triangles", fort.parts.len());
        assert!(triangles < 45_000);
    }

    #[test]
    fn covered_studs_are_left_out() {
        let one = brick_model(&[laid((0, 0, 0), (2, 2), 0)], Detail::Full);
        let two = brick_model(
            &[laid((0, 0, 0), (2, 2), 0), laid((0, 1, 0), (2, 2), 0)],
            Detail::Full,
        );
        let count = |p: &Piece| p.parts[0].mesh.indices.len() / 3;
        let body = body(UVec2::new(2, 2)).indices.len() / 3;
        assert_eq!(count(&two), count(&one) + body);
        assert_eq!(two.solids.len(), 2);
    }

    #[test]
    fn no_two_bricks_share_a_place() {
        for seed in 0..4 {
            let fort = brick_fort(seed, Detail::SolidsOnly);
            let boxes: Vec<(Vec3, Vec3)> = fort
                .solids
                .iter()
                .filter(|s| s.transform.rotation == Quat::IDENTITY)
                .filter_map(|s| match s.shape {
                    crate::piece::SolidShape::Box { half } => Some((s.transform.translation, half)),
                    _ => None,
                })
                .collect();
            for (i, a) in boxes.iter().enumerate() {
                for b in &boxes[i + 1..] {
                    let apart = (a.0 - b.0).abs() - a.1 - b.1;
                    assert!(apart.max_element() > -1e-3, "{} and {}", a.0, b.0);
                }
            }
        }
    }
}
