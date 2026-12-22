//! The closet: a recess with a shelf and a hanging rod, and two sliding doors on a rail. One of them is
//! a mirror from top to bottom.

use super::trim::{PAINTED, casing_profile};
use super::{RoomSpec, WALL_THICK};
use crate::furniture::hardware::{STEEL, on_surface, out_of_front, screw};
use crate::furniture::kit::Build;
use crate::furniture::shapes::{cylinder, cylinder_along, raised_field, rect, washer};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const PAINT: Surface = Surface::tinted(SurfaceKind::WallPaint, [232, 230, 224]);
const SHELF: Surface = Surface::new(SurfaceKind::PineRaw);
const DOOR: Surface = Surface::tinted(SurfaceKind::PaintedWood, [236, 233, 224]);
const FRAME: Surface = Surface::tinted(SurfaceKind::OakVarnish, [236, 224, 208]);
const MIRROR: Surface = Surface::new(SurfaceKind::Mirror);
const DARK: Surface = Surface::new(SurfaceKind::InteriorDark);

/// The recess is this much wider than its mouth on each side, and higher.
const WIDER: f32 = 3.0;
const HIGHER: f32 = 22.0;
const LINING: f32 = 1.6;
/// Space for the rail over the doors.
const RAIL: f32 = 5.0;
/// Thickness of a door, and where the front ones and the rear ones run behind the wall's face.
const LEAF: f32 = 2.6;
const TRACKS: [f32; 2] = [2.2, 6.0];

/// Walls, ceiling, shelf and rod of the closet behind the south wall, in world coordinates.
pub(super) fn recess(b: &mut Build, spec: &RoomSpec) {
    let mouth = spec.closet;
    let (x0, x1) = (mouth.min.x - WIDER, mouth.max.x + WIDER);
    let (front, back) = (spec.max.z, spec.max.z + spec.closet_depth);
    let top = mouth.max.y + HIGHER;
    let inside = front + WALL_THICK - 1.0;
    let v = Vec3::new;
    let wood = GroundSurface::Hardwood;
    let thick = 10.0;
    let walls = [
        (
            v(x0 - thick, -4.0, back),
            v(x1 + thick, top + 6.0, back + thick),
        ),
        (v(x0 - thick, -4.0, inside), v(x0, top + 5.0, back + 4.0)),
        (v(x1, -4.0, inside), v(x1 + thick, top + 5.0, back + 4.0)),
        (
            v(x0 - 4.0, top, inside),
            v(x1 + 4.0, top + thick, back + 5.0),
        ),
    ];
    for (min, max) in walls {
        b.block("closet_walls", PAINT, min, max, 0.0, wood);
    }
    // A plain board along the foot of the three walls.
    let board = rect(Vec2::new(-0.3, 0.0), Vec2::new(1.2, 8.0));
    let path = [
        v(x0, 0.0, front + WALL_THICK),
        v(x0, 0.0, back),
        v(x1, 0.0, back),
        v(x1, 0.0, front + WALL_THICK),
    ];
    b.trim("skirting", PAINTED, &board, &path, Vec3::Y, false);
    b.solid(v(x0, 0.0, back - 1.2), v(x1, 8.0, back), wood);

    // Shelf on cleats, and the rod for the hangers.
    let shelf = mouth.max.y - 33.0;
    b.block(
        "closet_shelf",
        SHELF,
        v(x0 + 0.1, shelf, back - 34.0),
        v(x1 - 0.1, shelf + 2.0, back - 0.1),
        0.25,
        wood,
    );
    for (min, max) in [
        (
            v(x0, shelf - 4.0, back - 33.0),
            v(x0 + 2.0, shelf + 0.02, back - 1.0),
        ),
        (
            v(x1 - 2.0, shelf - 4.0, back - 33.0),
            v(x1, shelf + 0.02, back - 1.0),
        ),
        (
            v(x0, shelf - 4.0, back - 2.0),
            v(x1, shelf + 0.01, back - 0.05),
        ),
    ] {
        b.board("closet_shelf", SHELF, min, max, 0.2);
    }
    if b.visuals() {
        let (y, z) = (shelf - 7.0, back - 27.0);
        let rod = cylinder_along(0, 1.6, x1 - x0 - 0.2, 0.05, 24);
        let middle = (x0 + x1) / 2.0;
        b.mesh(
            "closet_steel",
            STEEL,
            &rod,
            Transform::from_xyz(middle, y, z),
        );
        for (x, normal) in [(x0, Vec3::X), (x1, Vec3::NEG_X)] {
            let at = on_surface(v(x, y, z), normal) * out_of_front();
            b.mesh("closet_steel", STEEL, &washer(3.4, 1.62, 1.1, 0.25, 28), at);
        }
    }
    mouth_trim(b, spec);
}

/// Where the rod for the hangers runs: from, to. The layout hangs jackets on it.
pub(super) fn rod_line(spec: &RoomSpec) -> (Vec3, Vec3) {
    let y = spec.closet.max.y - 40.0;
    let z = spec.max.z + spec.closet_depth - 27.0;
    let x = |x: f32| Vec3::new(x, y, z);
    (x(spec.closet.min.x - WIDER), x(spec.closet.max.x + WIDER))
}

/// Lining and casing of the mouth, the rail at its top and the guide on its floor.
fn mouth_trim(b: &mut Build, spec: &RoomSpec) {
    let mouth = spec.closet;
    let v = Vec3::new;
    let face = spec.max.z;
    let (deep, high) = (face + WALL_THICK + 0.3, mouth.max.y);
    for (x, side) in [(mouth.min.x, -1.0f32), (mouth.max.x, 1.0)] {
        let (a, c) = (x - side * LINING, x + side * 1.0);
        b.board(
            "trim",
            PAINTED,
            v(a.min(c), -0.3, face - 0.12),
            v(a.max(c), high + 0.5, deep),
            0.12,
        );
    }
    b.board(
        "trim",
        PAINTED,
        v(mouth.min.x - 1.0, high - LINING, face - 0.1),
        v(mouth.max.x + 1.0, high + 1.0, deep - 0.05),
        0.12,
    );
    let (x0, x1) = (mouth.min.x + 0.7 - LINING, mouth.max.x - 0.7 + LINING);
    let y = high + 0.7 - LINING;
    // Seen from the room the path runs up on the left, over, and down on the right.
    let path = [
        v(x1, -0.2, face),
        v(x1, y, face),
        v(x0, y, face),
        v(x0, -0.2, face),
    ];
    b.trim(
        "trim",
        PAINTED,
        &casing_profile(),
        &path,
        Vec3::NEG_Z,
        false,
    );
    // The rail: a steel channel with three lips, hidden behind a board.
    let (x0, x1) = (mouth.min.x + LINING, mouth.max.x - LINING);
    let top = high - LINING;
    b.board(
        "trim",
        PAINTED,
        v(x0 - 0.1, top - RAIL, face + 0.6),
        v(x1 + 0.1, top + 0.1, face + 1.6),
        0.2,
    );
    b.board(
        "closet_steel",
        STEEL,
        v(x0, top - 0.5, face + 1.5),
        v(x1, top + 0.05, face + 10.4),
        0.03,
    );
    for z in [5.35, 9.9] {
        b.board(
            "closet_steel",
            STEEL,
            v(x0, top - 3.4, face + z),
            v(x1, top, face + z + 0.3),
            0.05,
        );
    }
    // The guide on the floor lies flush enough to drive over.
    b.board(
        "closet_steel",
        STEEL,
        v(x0, -0.3, face + 1.6),
        v(x1, 0.1, face + 9.0),
        0.05,
    );
    for track in TRACKS {
        let z = face + track + LEAF / 2.0;
        b.board(
            "closet_steel",
            STEEL,
            v(x0, 0.0, z - 0.14),
            v(x1, 0.22, z + 0.14),
            0.05,
        );
    }
}

/// A raised board in the corner of the closet, on one post and two cleats. `size` is its footprint and
/// the height of its top. The post stands at the corner toward `-X` and `-Z`; the origin is on the
/// floor under the middle.
pub fn closet_loft(size: Vec3, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0C10_10F7);
    let wood = GroundSurface::Hardwood;
    let v = Vec3::new;
    let half = size / 2.0;
    let under = size.y - 2.0;
    b.block(
        "pine",
        SHELF,
        v(-half.x, under, -half.z),
        v(half.x, size.y, half.z),
        0.25,
        wood,
    );
    let post = v(-half.x + 0.2, 0.0, -half.z + 0.2);
    b.block(
        "pine",
        SHELF,
        post,
        post + v(3.4, under + 0.05, 3.4),
        0.3,
        wood,
    );
    for (min, max) in [
        (
            v(half.x - 2.0, under - 3.6, -half.z + 0.6),
            v(half.x, under + 0.05, half.z),
        ),
        (
            v(-half.x + 0.6, under - 3.6, half.z - 2.0),
            v(half.x - 1.8, under + 0.04, half.z),
        ),
        (
            v(-half.x + 3.4, under - 3.6, -half.z + 0.9),
            v(half.x - 1.8, under + 0.03, -half.z + 2.7),
        ),
    ] {
        b.board("pine", SHELF, min, max, 0.2);
    }
    for (x, z) in [
        (-half.x + 1.9, -half.z + 1.9),
        (half.x - 1.2, half.z - 1.2),
        (half.x - 1.2, -half.z + 1.9),
    ] {
        let at = on_surface(v(x, size.y, z), Vec3::Y);
        screw(&mut b, "closet_steel", STEEL, at, 0.42);
    }
    b.finish()
}

#[derive(Clone, Copy, Debug)]
pub struct ClosetDoorsSpec {
    /// Size of the closet's mouth.
    pub opening: Vec2,
    /// Middle of the front door (the mirror) and of the rear door, from the middle of the mouth
    /// toward the left as seen from the room (east in the bedroom).
    pub at: [f32; 2],
    /// Width of each door.
    pub width: f32,
}

impl Default for ClosetDoorsSpec {
    fn default() -> Self {
        Self {
            opening: Vec2::new(150.0, 205.0),
            // Both stand in the middle, so cars can get in at either end.
            at: [-1.0, 0.0],
            width: 74.0,
        }
    }
}

/// Two sliding doors. The origin is on the floor in the middle of the closet's mouth, on the wall's
/// inner face, looking into the room.
pub fn closet_doors(spec: &ClosetDoorsSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0C10_5E70);
    let height = spec.opening.y - LINING - RAIL + 2.0;
    let size = Vec2::new(spec.width / 2.0, height - 0.5);
    let reach = (spec.opening.x - spec.width) / 2.0 - LINING;
    for (index, z) in TRACKS.into_iter().enumerate() {
        let x = spec.at[index].clamp(-reach, reach);
        b.within(Transform::from_xyz(x, 0.5, z), |b| {
            if index == 0 {
                mirror_door(b, size);
            } else {
                panel_door(b, size);
            }
            let ground = if index == 0 {
                GroundSurface::Glass
            } else {
                GroundSurface::Hardwood
            };
            b.solid(
                Vec3::new(-size.x, -0.45, 0.0),
                Vec3::new(size.x, size.y, LEAF),
                ground,
            );
        });
    }
    b.finish()
}

fn mirror_door(b: &mut Build, size: Vec2) {
    let (stile, rail) = (5.0, 7.0);
    let middle = Transform::from_xyz(0.0, 0.0, LEAF / 2.0);
    let outline = rect(Vec2::new(-size.x, 0.0), size);
    let hole = rect(
        Vec2::new(stile - size.x, rail),
        Vec2::new(size.x - stile, size.y - rail),
    );
    b.sawn(
        "closet_frame",
        FRAME,
        &outline,
        &[hole],
        LEAF,
        0.35,
        1,
        middle,
    );
    let glass = Vec2::new(size.x - stile + 0.3, size.y - rail + 0.3);
    b.board_with(
        "mirror",
        MIRROR,
        Vec3::new(-glass.x, rail - 0.3, 0.75),
        Vec3::new(glass.x, glass.y, 1.6),
        0.0,
        1,
        0,
    );
    b.board(
        "closet_frame",
        FRAME,
        Vec3::new(-glass.x, rail - 0.3, 1.55),
        Vec3::new(glass.x, glass.y, 2.3),
        0.05,
    );
    finger_pull(b, Vec3::new(size.x - stile / 2.0, 96.0, 0.0));
}

fn panel_door(b: &mut Build, size: Vec2) {
    let stile = 9.0;
    let rails = [16.0, 12.0, 11.0];
    let half = (size.y - rails.iter().sum::<f32>()) / 2.0;
    let mut holes = Vec::new();
    let mut y = 0.0;
    for rail in &rails[..2] {
        y += rail;
        holes.push((
            Vec2::new(stile - size.x, y),
            Vec2::new(size.x - stile, y + half),
        ));
        y += half;
    }
    let outline = rect(Vec2::new(-size.x, 0.0), size);
    let cut: Vec<Vec<Vec2>> = holes.iter().map(|(a, c)| rect(*a, *c)).collect();
    let middle = Transform::from_xyz(0.0, 0.0, LEAF / 2.0);
    b.sawn("closet_door", DOOR, &outline, &cut, LEAF, 0.45, 1, middle);
    for (low, high) in holes {
        b.board(
            "closet_door",
            DOOR,
            Vec3::new(low.x - 0.3, low.y - 0.3, 1.2),
            Vec3::new(high.x + 0.3, high.y + 0.3, 1.7),
            0.0,
        );
        if b.visuals() {
            let offset = b.grain_offset();
            let field = raised_field((high - low) / 2.0 - Vec2::splat(1.4), 2.6, 0.9, 1, offset);
            let center = ((low + high) / 2.0).extend(1.25);
            b.mesh(
                "closet_door",
                DOOR,
                &field,
                Transform::from_translation(center),
            );
        }
    }
    finger_pull(b, Vec3::new(size.x - stile / 2.0, 96.0, 0.0));
}

/// A round steel cup let into the edge of a sliding door.
fn finger_pull(b: &mut Build, at: Vec3) {
    if !b.visuals() {
        return;
    }
    let front = Transform::from_translation(at + Vec3::Z * 0.1);
    b.mesh(
        "closet_steel",
        STEEL,
        &washer(2.2, 1.7, 0.3, 0.08, 28),
        front * out_of_front(),
    );
    let cup = cylinder(1.75, 0.08, 0.0, 28);
    b.mesh("closet_cups", DARK, &cup, front * out_of_front());
}
