//! The bedroom door, closed: a leaf with six raised panels, lining, casing, brass hinges, knob and
//! key plate, light from the hall under it, and the spring that stops it.

use super::OVERLAP;
use super::trim::{PAINTED, casing_profile};
use crate::furniture::hardware::{BRASS, STEEL, hinge, knob, out_of_front, screw};
use crate::furniture::kit::Build;
use crate::furniture::shapes::{
    PZ, circle, coil, cylinder, raised_field, rect, rounded_rect, smooth, turned,
};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const LEAF: Surface = Surface::tinted(SurfaceKind::PaintedWood, [236, 233, 224]);
const DARK: Surface = Surface::new(SurfaceKind::InteriorDark);
const HALL: Surface = Surface::tinted(SurfaceKind::LampShade, [118, 104, 84]);
const TIP: Surface = Surface::tinted(SurfaceKind::SneakerRubber, [236, 232, 222]);
const SADDLE: Surface = Surface::tinted(SurfaceKind::OakVarnish, [214, 196, 178]);

const LINING: f32 = 2.0;
const LEAF_THICK: f32 = 4.0;
/// The front of the leaf lies this far behind the wall's face.
const LEAF_FRONT: f32 = 0.8;
/// Space under the door, and around the other three sides of the leaf.
const UNDER: f32 = 1.1;
const GAP: f32 = 0.25;

/// A closed door for a hole of `size` in a wall `wall` thick. The origin is on the floor, in the middle
/// of the hole, on the wall's inner face. The hinges are on the left as seen from the room.
pub fn door(size: Vec2, wall: f32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0D00_0207);
    let half = size.x / 2.0;
    let v = Vec3::new;
    let deep = wall + 0.4;
    for side in [-1.0f32, 1.0] {
        let (a, c) = (side * (half - LINING), side * (half + OVERLAP / 4.0));
        b.board(
            "trim",
            PAINTED,
            v(a.min(c), -0.3, -0.12),
            v(a.max(c), size.y + 0.5, deep),
            0.12,
        );
        // The stop the leaf closes against.
        let (a, c) = (side * (half - LINING - 1.3), side * (half - LINING + 0.1));
        let z = LEAF_FRONT + LEAF_THICK + 0.1;
        b.board(
            "trim",
            PAINTED,
            v(a.min(c), 0.0, z),
            v(a.max(c), size.y - LINING, z + 3.4),
            0.2,
        );
    }
    // Between the leaf and the lining is a gap all round. One looks into it onto something dark, not
    // through it into the hall: a few bright rays from there would glitter along the whole door.
    let (edge, over) = (half - LINING - GAP, size.y - LINING);
    let (front, back) = (LEAF_FRONT + 1.0, LEAF_FRONT + LEAF_THICK + 0.2);
    for side in [-1.0f32, 1.0] {
        let (a, c) = (side * (edge - 0.1), side * (edge + GAP + 0.1));
        let (min, max) = (v(a.min(c), 0.2, front), v(a.max(c), over + 0.1, back));
        b.board("hall", DARK, min, max, 0.0);
    }
    b.board(
        "hall",
        DARK,
        v(0.1 - edge, over - GAP - 0.1, front),
        v(edge - 0.1, over + 0.1, back),
        0.0,
    );
    // The stop goes on over the leaf.
    let (inner, z) = (half - LINING - 1.3, LEAF_FRONT + LEAF_THICK + 0.1);
    b.board(
        "trim",
        PAINTED,
        v(-inner, over - 1.3, z),
        v(inner, over + 0.1, z + 3.4),
        0.2,
    );
    let lintel = v(half + OVERLAP / 4.0, size.y + OVERLAP / 4.0, deep - 0.05);
    b.board(
        "trim",
        PAINTED,
        v(-lintel.x, size.y - LINING, -0.1),
        lintel,
        0.12,
    );
    let x = half - LINING + 0.7;
    let y = size.y - LINING + 0.7;
    let path = [
        v(x, -0.2, 0.0),
        v(x, y, 0.0),
        v(-x, y, 0.0),
        v(-x, -0.2, 0.0),
    ];
    b.trim(
        "trim",
        PAINTED,
        &casing_profile(),
        &path,
        Vec3::NEG_Z,
        false,
    );

    // The hall: closed off, with a strip of warm light on its floor.
    let (hall_low, hall_high) = (
        v(-half - 2.0, -0.4, wall - 0.4),
        v(half + 2.0, size.y + 2.0, wall + 3.0),
    );
    b.board("hall", DARK, hall_low, hall_high, 0.0);
    b.board(
        "hall_light",
        HALL,
        v(-half + LINING + 0.5, 0.35, wall - 0.75),
        v(half - LINING - 0.5, UNDER + 0.7, wall - 0.35),
        0.0,
    );
    b.board(
        "saddle",
        SADDLE,
        v(-half + LINING - 0.2, -0.3, 0.6),
        v(half - LINING + 0.2, 0.32, wall - 0.5),
        0.25,
    );

    let leaf = Vec2::new(half - LINING - GAP, size.y - LINING - GAP);
    b.within(Transform::from_xyz(0.0, UNDER, LEAF_FRONT), |b| {
        add_leaf(b, Vec2::new(leaf.x, leaf.y - UNDER));
    });
    b.solid(
        v(-half, 0.0, LEAF_FRONT),
        v(half, size.y, LEAF_FRONT + LEAF_THICK),
        GroundSurface::Hardwood,
    );
    for y in [22.0, size.y * 0.5, size.y - 24.0] {
        hinge(
            &mut b,
            "brass",
            Transform::from_xyz(leaf.x + 0.1, y, LEAF_FRONT - 0.25),
            9.0,
        );
    }
    handle(&mut b, Vec3::new(-leaf.x + 6.5, 96.0, LEAF_FRONT));
    b.finish()
}

/// The leaf: a frame with six openings and a raised field in each. The front is at `z = 0`.
fn add_leaf(b: &mut Build, size: Vec2) {
    let (stile, post) = (11.5, 9.5);
    // Rails from the bottom up: height of the wood, then of the panel over it.
    let rows = [(21.0, 0.42), (17.0, 0.42), (10.5, 0.16)];
    let wood: f32 = rows.iter().map(|r| r.0).sum::<f32>() + 11.5;
    let free = size.y - wood;
    let width = (2.0 * size.x - 2.0 * stile - post) / 2.0;
    let mut openings = Vec::new();
    let mut y = 0.0;
    for (rail, share) in rows {
        y += rail;
        let height = free * share;
        for x in [-size.x + stile, post / 2.0] {
            openings.push((Vec2::new(x, y), Vec2::new(x + width, y + height)));
        }
        y += height;
    }
    let outline = rect(Vec2::new(-size.x, 0.0), size);
    let holes: Vec<Vec<Vec2>> = openings.iter().map(|(a, c)| rect(*a, *c)).collect();
    let middle = Transform::from_xyz(0.0, 0.0, LEAF_THICK / 2.0);
    b.sawn("leaf", LEAF, &outline, &holes, LEAF_THICK, 0.6, 1, middle);
    for (low, high) in openings {
        if !b.visuals() {
            break;
        }
        let half = (high - low) / 2.0;
        let center = (low + high) / 2.0;
        // The panel in its groove, and its field that rises almost to the frame's face.
        b.board_with(
            "leaf",
            LEAF,
            Vec3::new(low.x - 0.4, low.y - 0.4, 1.75),
            Vec3::new(high.x + 0.4, high.y + 0.4, 2.4),
            0.0,
            1,
            PZ,
        );
        let offset = b.grain_offset();
        let field = raised_field(half - Vec2::splat(1.5), 3.2, 1.25, 1, offset);
        b.mesh(
            "leaf",
            LEAF,
            &field,
            Transform::from_xyz(center.x, center.y, 1.8),
        );
    }
}

/// Knob on a round rose, with a key plate below.
fn handle(b: &mut Build, at: Vec3) {
    let front = Transform::from_translation(at);
    knob(b, "brass", BRASS, front, 2.9);
    if !b.visuals() {
        return;
    }
    let plate = rounded_rect(Vec2::new(1.5, 2.9), 1.4, 6);
    let mut hole = circle(Vec2::new(0.0, 0.55), 0.55, 12);
    hole.retain(|p| p.y > 0.2);
    hole.extend([Vec2::new(-0.28, -1.2), Vec2::new(0.28, -1.2)]);
    let below = front * Transform::from_xyz(0.0, -9.5, -0.12);
    b.sawn("brass", BRASS, &plate, &[hole], 0.3, 0.09, 1, below);
    b.board(
        "hall",
        DARK,
        at + Vec3::new(-0.7, -11.0, -0.06),
        at + Vec3::new(0.7, -8.0, 0.02),
        0.0,
    );
    for y in [-2.25f32, 2.25] {
        screw(
            b,
            "brass",
            BRASS,
            below * Transform::from_xyz(0.0, y, -0.14),
            0.3,
        );
    }
}

/// The spring door stop on the skirting board, 7 long, with a rubber tip. The origin is on the board.
pub fn door_stop(b: &mut Build, at: Transform) {
    if !b.visuals() {
        return;
    }
    b.within(at, |b| {
        b.mesh(
            "steel",
            STEEL,
            &cylinder(1.25, 0.5, 0.15, 20),
            out_of_front(),
        );
        let spring = coil(
            Vec3::new(0.0, 0.0, -0.4),
            Vec3::new(0.0, -0.25, -6.6),
            0.72,
            0.13,
            17.0,
            12,
        );
        b.mesh("steel", STEEL, &spring, Transform::IDENTITY);
        let tip = smooth(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(0.8, 0.0),
                Vec2::new(0.8, 0.0),
                Vec2::new(0.95, 0.4),
                Vec2::new(0.98, 1.1),
                Vec2::new(0.7, 1.5),
                Vec2::new(0.0, 1.6),
            ],
            2,
        );
        let end = Transform::from_xyz(0.0, -0.25, -6.3);
        b.mesh("rubber", TIP, &turned(&tip, 18), end * out_of_front());
    });
}
