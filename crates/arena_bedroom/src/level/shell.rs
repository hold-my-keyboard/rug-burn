//! Walls, floor, ceiling, door and the closet's sliding doors: the box the whole game happens in.
//! What hangs on the walls and in the window is in `dress`. The pieces are the carpenter's
//! (`asset_gen::furniture::room`); this file says where the holes are and closes them for the
//! physics.

use super::{Builder, kit::Kit};
use crate::plan::*;
use asset_gen::furniture::{
    ClosetDoorsSpec, Facing, OnWall, Opening, RoomSpec, closet_doors, room,
};
use bevy::prelude::*;
use core_sim::surface::GroundSurface as G;

/// How far walls are closed for the physics behind their faces. Nothing gets through in one tick.
const DEEP: f32 = 24.0;

/// The carpenter's drawing of this room.
pub fn spec() -> RoomSpec {
    let hole = |s: Span| Opening {
        min: s.min.xy(),
        max: s.max.xy(),
    };
    RoomSpec {
        min: ROOM.min,
        max: ROOM.max,
        window: hole(WINDOW),
        door: hole(DOOR),
        closet: hole(CLOSET),
        closet_depth: CLOSET.max.z - CLOSET.min.z,
        ..RoomSpec::default()
    }
}

pub fn build(b: &mut Builder) {
    let spec = spec();
    let detail = b.kit.detail;
    b.kit.place(room(&spec, detail), Transform::IDENTITY);

    let mouth = CLOSET.center().x;
    let parked = CLOSET_DOORS.center().x - mouth;
    let doors = ClosetDoorsSpec {
        opening: spec.closet.size(),
        at: [parked; 2],
        width: CLOSET_DOORS.size().x,
    };
    let on = OnWall::new(mouth, 0.0, ROOM.max.z, Facing::North);
    b.kit.place(closet_doors(&doors, detail), on.transform());
    backstops(&mut b.kit);
}

/// Thick invisible walls behind the visible ones, a floor below the floor: nobody leaves the room.
fn backstops(k: &mut Kit) {
    let (lo, hi, c) = (ROOM.min, ROOM.max, CLOSET);
    let (out, inside) = (6.0 + DEEP, 6.0);
    let g = G::Hardwood;
    let (bottom, top) = (-DEEP, hi.y + DEEP);
    let south = c.max.z;
    for s in [
        span(
            lo.x - out,
            bottom,
            lo.z - out,
            lo.x - inside,
            top,
            south + out,
        ),
        span(
            hi.x + inside,
            bottom,
            lo.z - out,
            hi.x + out,
            top,
            south + out,
        ),
        span(
            lo.x - out,
            bottom,
            lo.z - out,
            hi.x + out,
            top,
            lo.z - inside,
        ),
        span(
            lo.x - out,
            bottom,
            hi.z + inside,
            c.min.x - inside,
            top,
            south + out,
        ),
        span(
            c.max.x + inside,
            bottom,
            hi.z + inside,
            hi.x + out,
            top,
            south + out,
        ),
        span(
            c.min.x - inside,
            c.max.y + inside,
            hi.z + inside,
            c.max.x + inside,
            top,
            south + out,
        ),
        span(
            c.min.x - out,
            bottom,
            south + inside,
            c.max.x + out,
            top,
            south + out,
        ),
        span(
            lo.x - out,
            hi.y + inside,
            lo.z - out,
            hi.x + out,
            top,
            south + out,
        ),
        span(
            lo.x - out,
            bottom,
            lo.z - out,
            hi.x + out,
            -2.0,
            south + out,
        ),
    ] {
        k.blocker(s, g);
    }
}
