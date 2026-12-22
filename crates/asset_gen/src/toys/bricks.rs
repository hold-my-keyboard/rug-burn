//! Interlocking plastic bricks: studs with a dimple on top, tubes and ribs inside. Walls and towers are
//! groups of loose bricks that fly apart.

use super::geom::carve::{face, wrap};
use super::geom::poly::{cw, offset_left, rounded_rect};
use super::geom::shapes::{cylinder, tube};
use super::geom::{Profile, Rng, revolve, rounded_corners};
use super::toy::{Group, Toy, density};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::Detail;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

/// Distance between studs.
pub const PITCH: f32 = 1.6;
/// Height of a brick without its studs: what a course adds to a wall.
pub const COURSE: f32 = 3.2;
/// Height of a flat plate.
pub const PLATE: f32 = 1.0;
pub(super) const STUD_RADIUS: f32 = 0.5;
pub(super) const STUD_HEIGHT: f32 = 0.55;
/// Space around a brick, so that neighbours do not touch.
pub(super) const GAP: f32 = 0.03;
const WALL: f32 = 0.26;
const TOUGHNESS: f32 = 30.0;

/// The plastics bricks come in.
pub const COLORS: [[u8; 3]; 8] = [
    [201, 26, 20],
    [16, 86, 176],
    [246, 190, 16],
    [26, 128, 62],
    [238, 238, 232],
    [240, 112, 22],
    [92, 186, 210],
    [40, 42, 46],
];

/// A brick with `studs.x` by `studs.y` studs (along `x` and `z`), standing on the origin.
pub fn brick(studs: UVec2, color: [u8; 3], detail: Detail) -> Toy {
    brick_of_height(studs, COURSE, color, detail)
}

/// A flat plate: a third of a brick.
pub fn plate(studs: UVec2, color: [u8; 3], detail: Detail) -> Toy {
    brick_of_height(studs, PLATE, color, detail)
}

/// Any height, for slabs and pillars.
pub fn brick_of_height(studs: UVec2, height: f32, color: [u8; 3], detail: Detail) -> Toy {
    let studs = studs.max(UVec2::ONE);
    let size = Vec3::new(studs.x as f32 * PITCH, height, studs.y as f32 * PITCH);
    let mut toy =
        Toy::new(PropKind::Brick, size.element_product() * density::PLASTIC).tough(TOUGHNESS);
    // Without the studs, so that bricks can be stacked.
    toy.standing_box(
        size - Vec3::new(GAP, 0.0, GAP) * 2.0,
        GroundSurface::HardPlastic,
    );
    if detail.visuals() {
        toy.part(
            "brick",
            brick_mesh(studs, height),
            Surface::tinted(SurfaceKind::BrickPlastic, color),
        );
    }
    toy
}

fn brick_mesh(studs: UVec2, height: f32) -> MeshData {
    let half = Vec2::new(studs.x as f32, studs.y as f32) * PITCH / 2.0 - Vec2::splat(GAP);
    let outline = rounded_rect(-half, half, 0.12, 2);
    let edge = 0.06;
    let ceiling = height - WALL;
    let outside = Profile::line_with(
        &[
            Vec2::new(-edge, 0.0),
            Vec2::new(0.0, edge),
            Vec2::new(0.0, height - edge),
            Vec2::new(-edge * 0.3, height - edge * 0.3),
            Vec2::new(-edge, height),
        ],
        1.0,
    );
    let mut shell = MeshData::default();
    wrap(&mut shell, &outline, &outside);
    let rim = offset_left(&outline, edge);
    face(&mut shell, &rim, &[], height, true);
    // The cavity has square corners: a rounded one that small would turn inside out.
    let cavity = rounded_rect(-half + Vec2::splat(WALL), half - Vec2::splat(WALL), 0.0, 1);
    let inside = Profile::line(&[Vec2::ZERO, Vec2::new(0.0, ceiling)]);
    wrap(&mut shell, &cw(cavity.clone()), &inside);
    face(&mut shell, &rim, &[cw(cavity.clone())], 0.0, false);
    face(&mut shell, &cavity, &[], ceiling, false);
    // The outline reads like a map: its `y` is world `-z`.
    let mut out = shell.transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)));

    let place = |i: u32, count: u32| (i as f32 - (count - 1) as f32 / 2.0) * PITCH;
    let stud = stud_mesh();
    for z in 0..studs.y {
        for x in 0..studs.x {
            let at = Vec3::new(place(x, studs.x), height, place(z, studs.y));
            out.append(&stud, Transform::from_translation(at));
        }
    }
    let inside = ceiling - 0.12;
    if studs.x > 1 && studs.y > 1 {
        let pipe = tube(0.63, 0.47, inside + 0.02, 0.04, 14);
        for z in 0..studs.y - 1 {
            for x in 0..studs.x - 1 {
                let at = Vec3::new(place(x, studs.x - 1), 0.12, place(z, studs.y - 1));
                out.append(&pipe, Transform::from_translation(at));
            }
        }
    } else {
        let post = cylinder(0.28, inside + 0.02, 0.04, 12);
        let long = studs.max_element();
        for i in 0..long.saturating_sub(1) {
            let along = place(i, long - 1);
            let at = if studs.x > 1 {
                Vec3::new(along, 0.12, 0.0)
            } else {
                Vec3::new(0.0, 0.12, along)
            };
            out.append(&post, Transform::from_translation(at));
        }
    }
    // Stiffening ribs under the ceiling, across the brick.
    let drop = (inside * 0.4).min(1.1);
    for x in 0..studs.x.saturating_sub(1) {
        let rib = rounded_box(Vec3::new(0.05, drop / 2.0, half.y - WALL + 0.02), 0.02, 1);
        let at = Vec3::new(place(x, studs.x - 1), ceiling - drop / 2.0 + 0.02, 0.0);
        out.append(&rib, Transform::from_translation(at));
    }
    out
}

/// A stud with a dimple, standing on `y = 0` and sunk in a little.
fn stud_mesh() -> MeshData {
    let ring = rounded_corners(
        &[
            (Vec2::new(0.0, -0.02), 0.0),
            (Vec2::new(STUD_RADIUS, -0.02), 0.0),
            (Vec2::new(STUD_RADIUS, STUD_HEIGHT), 0.07),
            (Vec2::new(STUD_RADIUS * 0.62, STUD_HEIGHT), 0.03),
            (Vec2::new(STUD_RADIUS * 0.50, STUD_HEIGHT - 0.09), 0.03),
            (Vec2::new(0.0, STUD_HEIGHT - 0.09), 0.0),
        ],
        true,
        2,
    );
    revolve(&Profile::ring(&ring), 18, STUD_RADIUS)
}

/// A wall of 2-wide bricks in running bond, `length` studs long and `courses` high, standing on the origin and
/// running along `x`. Every brick is its own body.
pub fn brick_wall(length: u32, courses: u32, seed: u32, detail: Detail) -> Group {
    let mut rng = Rng::new(seed ^ 0xB41C);
    let mut group = Group::default();
    let mut known: Vec<(u32, usize, usize)> = Vec::new();
    let colors: Vec<usize> = (0..3)
        .map(|_| rng.below(COLORS.len() as u32) as usize)
        .collect();
    let length = length.max(2);
    for course in 0..courses {
        // Every other course starts with a half brick, so joints never line up.
        let mut x = 0;
        let mut first = if course % 2 == 1 { 2 } else { 4 };
        while x < length {
            let studs = first.min(length - x);
            first = 4;
            let color = rng.pick(&colors);
            let index = known
                .iter()
                .find(|k| (k.0, k.1) == (studs, color))
                .map(|k| k.2)
                .unwrap_or_else(|| {
                    let toy = brick(UVec2::new(studs, 2), COLORS[color], detail);
                    let index = group.add(toy);
                    known.push((studs, color, index));
                    index
                });
            let middle = (x as f32 + studs as f32 / 2.0 - length as f32 / 2.0) * PITCH;
            let at = Vec3::new(middle, course as f32 * COURSE, 0.0);
            group.places.push((index, Transform::from_translation(at)));
            x += studs;
        }
    }
    group
}

/// A square tower of 2x4 bricks laid crosswise, `courses` high, with a gap in the middle.
pub fn brick_tower(courses: u32, seed: u32, detail: Detail) -> Group {
    let mut rng = Rng::new(seed ^ 0x70E4);
    let mut group = Group::default();
    let first = rng.below(COLORS.len() as u32) as usize;
    for i in 0..3 {
        let color = COLORS[(first + i * 3) % COLORS.len()];
        group.add(brick(UVec2::new(4, 2), color, detail));
    }
    for course in 0..courses {
        let turn = Quat::from_rotation_y(FRAC_PI_2 * (course % 2) as f32);
        for side in [-1.0, 1.0] {
            let at = turn * Vec3::new(0.0, 0.0, PITCH * side) + Vec3::Y * course as f32 * COURSE;
            let brick = rng.below(3) as usize;
            group
                .places
                .push((brick, Transform::from_translation(at).with_rotation(turn)));
        }
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn bricks_are_closed_and_have_the_right_size() {
        for (x, z, most) in [(4, 2, 5200), (2, 2, 3000), (1, 1, 900), (6, 1, 3600)] {
            let toy = brick(UVec2::new(x, z), COLORS[0], Detail::Full);
            let report = analyze(&toy.piece.parts[0].mesh);
            assert_eq!(report.open_edges, 0, "{x}x{z} {report:?}");
            assert!(
                report.flipped == 0 && report.bad_numbers == 0,
                "{x}x{z} {report:?}"
            );
            assert!(report.triangles < most, "{x}x{z} {}", report.triangles);
            let size = Vec3::new(x as f32 * PITCH, COURSE + STUD_HEIGHT, z as f32 * PITCH);
            assert!(
                (report.size() - size).abs().max_element() < 0.1,
                "{report:?}"
            );
        }
    }

    #[test]
    fn walls_have_no_holes_and_no_overlaps() {
        let wall = brick_wall(18, 5, 7, Detail::SolidsOnly);
        let mut covered = 0.0;
        let mut boxes: Vec<(Vec3, Vec3)> = Vec::new();
        for (toy, at) in &wall.places {
            let crate::piece::SolidShape::Box { half } = wall.toys[*toy].piece.solids[0].shape
            else {
                panic!("bricks are boxes");
            };
            covered += half.x * 2.0 + GAP * 2.0;
            let center = at.translation + Vec3::Y * half.y;
            for (other, size) in &boxes {
                let apart = (center - *other).abs() - half - *size;
                assert!(
                    apart.max_element() > -1e-3,
                    "bricks overlap: {center} {other}"
                );
            }
            boxes.push((center, half));
        }
        assert!((covered - 18.0 * PITCH * 5.0).abs() < 0.01);
        assert!(
            wall.toys.len() <= 9,
            "equal bricks are shared: {}",
            wall.toys.len()
        );
    }
}
