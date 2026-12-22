//! One dresser drawer: oak front, pine box with through dovetails behind the front, where you see them
//! when the drawer is open, plywood bottom, two brass bail pulls. Open drawers are driven in, so
//! every wall has a collision box that matches what you see.

use super::hardware::{bail_pull, on_surface, screw};
use super::kit::Build;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

const OAK_FRONT: Surface = Surface::new(SurfaceKind::OakVarnish);
const PINE: Surface = Surface::new(SurfaceKind::PineRaw);
/// Cut ends are darker than the face of the board: that is what makes a dovetail visible.
const PINE_END: Surface = Surface::tinted(SurfaceKind::PineRaw, [214, 186, 152]);
const PLYWOOD: Surface = Surface::tinted(SurfaceKind::PineRaw, [250, 240, 222]);

/// Thickness of the oak front.
pub const FRONT_THICK: f32 = 1.9;
/// Thickness of the pine sides and back.
pub const WALL: f32 = 1.2;
/// Thickness of the plywood bottom.
const BOTTOM: f32 = 0.6;
/// Lower edge of the box over the lower edge of the front.
const BOX_LIFT: f32 = 0.5;
/// Height of the bottom's top face over the lower edge of the box: the groove it sits in.
const FLOOR_LIFT: f32 = 1.3;
/// Gap between the box and the opening: runners live there.
pub const SIDE_CLEARANCE: f32 = 1.2;
/// Hairline between a pin and a tail.
const JOINT_GAP: f32 = 0.035;
/// Dovetails per front corner.
const TAILS: usize = 4;

/// An opening sawn into a side wall, down to the bottom board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notch {
    /// Distance from the back of the front to the start of the opening.
    pub from: f32,
    pub width: f32,
}

/// Size of one drawer.
#[derive(Clone, Copy, Debug)]
pub struct Drawer {
    /// Width and height of the oak front.
    pub front: Vec2,
    /// Depth of the box behind the front.
    pub length: f32,
    /// Openings in the left and the right wall as seen from the front.
    pub notches: [Option<Notch>; 2],
    /// A closed drawer is only a front: nothing behind it can be seen or driven in.
    pub closed: bool,
}

impl Drawer {
    /// Half the outer width of the box.
    pub fn box_half_width(&self) -> f32 {
        self.front.x / 2.0 - SIDE_CLEARANCE
    }

    /// Lower and upper edge of the sides, over the lower edge of the front.
    fn box_span(&self) -> (f32, f32) {
        (BOX_LIFT, self.front.y - 1.4)
    }

    /// Height of the drivable bottom over the lower edge of the front.
    pub fn floor(&self) -> f32 {
        BOX_LIFT + FLOOR_LIFT
    }
}

/// Adds a drawer. The origin is the middle of the lower edge of the front's outer face, the box runs
/// toward `+Z`.
pub fn add_drawer(b: &mut Build, d: &Drawer) {
    let ground = GroundSurface::Hardwood;
    let (w, h) = (d.front.x, d.front.y);
    b.block(
        "oak_fronts",
        OAK_FRONT,
        Vec3::new(-w / 2.0, 0.0, 0.0),
        Vec3::new(w / 2.0, h, FRONT_THICK),
        0.5,
        ground,
    );
    for x in [-w * 0.27, w * 0.27] {
        bail_pull(b, "brass", Transform::from_xyz(x, h * 0.56, 0.0), 2.9);
    }
    if d.closed {
        return;
    }
    // Screws that hold the front to the box, seen from inside.
    let half = d.box_half_width();
    let (low, high) = d.box_span();
    for x in [-half + 5.0, half - 5.0] {
        for y in [low + 4.0, high - 3.0] {
            let at = on_surface(Vec3::new(x, y, FRONT_THICK + WALL), Vec3::Z);
            screw(b, "steel", super::hardware::STEEL, at, 0.42);
        }
    }

    // The box: its front between the dovetails, bottom and back.
    let end = FRONT_THICK + d.length;
    let inside = half - WALL;
    let joint = FRONT_THICK + WALL;
    for (z0, z1) in [(FRONT_THICK - 0.05, joint), (end - WALL, end)] {
        let (min, max) = (
            Vec3::new(-inside - 0.02, low, z0),
            Vec3::new(inside + 0.02, high, z1),
        );
        b.block("pine_boxes", PINE, min, max, 0.12, ground);
    }
    let floor = d.floor();
    b.block(
        "plywood",
        PLYWOOD,
        Vec3::new(-inside - 0.3, floor - BOTTOM, joint - 0.3),
        Vec3::new(inside + 0.3, floor, end - WALL + 0.3),
        0.03,
        ground,
    );
    for (side, notch) in [1.0f32, -1.0].into_iter().zip(d.notches) {
        side_wall(b, d, side, end, notch);
        dovetails(b, d, side);
    }
}

/// One side board: a slab, or with an opening down to the bottom.
fn side_wall(b: &mut Build, d: &Drawer, side: f32, z_end: f32, notch: Option<Notch>) {
    let ground = GroundSurface::Hardwood;
    let half = d.box_half_width();
    let (low, high) = d.box_span();
    let (x0, x1) = if side > 0.0 {
        (half - WALL, half)
    } else {
        (-half, -half + WALL)
    };
    // The solid reaches the front, the visible board only the joint.
    let (z0, joint) = (FRONT_THICK, FRONT_THICK + WALL - 0.02);
    let Some(n) = notch else {
        let (min, max) = (Vec3::new(x0, low, joint), Vec3::new(x1, high, z_end));
        b.board("pine_boxes", PINE, min, max, 0.14);
        b.solid(min.with_z(z0), max, ground);
        return;
    };
    let (n0, n1) = (
        FRONT_THICK + n.from,
        (FRONT_THICK + n.from + n.width).min(z_end - 1.0),
    );
    let sill = d.floor();
    // The outline in (z, y), with round inner corners where the saw turned.
    let r = 1.2;
    let mut outline = vec![
        Vec2::new(joint, low),
        Vec2::new(z_end, low),
        Vec2::new(z_end, high),
        Vec2::new(n1, high),
    ];
    let turn = |c: Vec2, from: f32| super::shapes::arc(c, r, from, from - FRAC_PI_2, 5);
    outline.extend(turn(Vec2::new(n1 - r, sill + r), 0.0));
    outline.extend(turn(Vec2::new(n0 + r, sill + r), -FRAC_PI_2));
    outline.push(Vec2::new(n0, high));
    outline.push(Vec2::new(joint, high));
    let at = Transform::from_xyz((x0 + x1) / 2.0, 0.0, 0.0)
        .with_rotation(Quat::from_rotation_y(-FRAC_PI_2));
    b.sawn("pine_boxes", PINE, &outline, &[], WALL, 0.14, 0, at);
    b.solid(Vec3::new(x0, low, z0), Vec3::new(x1, high, n0), ground);
    b.solid(Vec3::new(x0, low, n1), Vec3::new(x1, high, z_end), ground);
    b.solid(Vec3::new(x0, low, n0), Vec3::new(x1, sill, n1), ground);
}

/// Through dovetails where a side meets the front of the box. Seen from the side there are tails (face
/// grain of the side board) between pins (cut ends of the box front).
fn dovetails(b: &mut Build, d: &Drawer, side: f32) {
    if !b.visuals() {
        return;
    }
    let half = d.box_half_width();
    let (low, high) = d.box_span();
    let x = side * (half - WALL / 2.0);
    let pitch = (high - low) / TAILS as f32;
    // A tail is wider at its free end than at its root.
    let (root, tip) = (pitch * 0.5, pitch * 0.74);
    // Outlines are in (distance from the root toward the front, height).
    let at = Transform::from_xyz(x, 0.0, FRONT_THICK + WALL)
        .with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    let edges = |k: usize, sign: f32, gap: f32| {
        let middle = low + pitch * (k as f32 + 0.5);
        (
            middle + sign * (root / 2.0 + gap),
            middle + sign * (tip / 2.0 + gap),
        )
    };
    for k in 0..TAILS {
        let (below, above) = (edges(k, -1.0, -JOINT_GAP), edges(k, 1.0, -JOINT_GAP));
        let tail = [
            Vec2::new(-0.05, below.0),
            Vec2::new(WALL + 0.03, below.1),
            Vec2::new(WALL + 0.03, above.1),
            Vec2::new(-0.05, above.0),
        ];
        b.sawn("pine_boxes", PINE, &tail, &[], WALL, 0.04, 0, at);
    }
    for k in 0..=TAILS {
        let below = if k == 0 {
            (low, low)
        } else {
            edges(k - 1, 1.0, 0.0)
        };
        let above = if k == TAILS {
            (high, high)
        } else {
            edges(k, -1.0, 0.0)
        };
        let pin = [
            Vec2::new(0.02, below.0),
            Vec2::new(WALL + 0.02, below.1),
            Vec2::new(WALL + 0.02, above.1),
            Vec2::new(0.02, above.0),
        ];
        // A hair proud of the tails, as they are after a year of dry winter air.
        b.sawn("pine_ends", PINE_END, &pin, &[], WALL + 0.03, 0.03, 1, at);
    }
}
