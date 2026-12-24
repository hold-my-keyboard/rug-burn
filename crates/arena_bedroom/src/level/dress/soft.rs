//! Curtains, plush animals, laundry, shoes, pillows. The clothes in the closet swing, they are in
//! `clothes.rs`.
//!
//! Every thing is one line in a list: what it is (a name in `asset_gen::soft::ITEMS`), where, and how
//! it is turned. Heights come from the furniture below. What stands on the floor leaves the lanes
//! free; the level's tests drive them with everything in place.

use super::{Builder, show, stand};
use asset_gen::piece::Piece;
use asset_gen::soft;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

/// Whether cars can feel a thing.
#[derive(Clone, Copy, PartialEq)]
enum Touch {
    Solid,
    /// Out of reach, or cloth that cars push through.
    Air,
}
use Touch::{Air, Solid};

/// Name, position, turns around `Y`, then `X`, then `Z` in degrees, size.
type Thing = (Touch, &'static str, [f32; 3], [f32; 3], f32);

#[rustfmt::skip]
const THINGS: [Thing; 28] = [
    // The bear with the eye patch guards the pillows, the octopus with the odd socks the foot of the bed.
    (Solid, "bear", [-207.0, 58.0, -70.0], [-150.0, 8.0, 0.0], 1.0),
    (Solid, "cushion_star", [-156.0, 74.0, -84.0], [6.0, 64.0, 0.0], 1.0),
    (Solid, "cushion_stripe", [-184.0, 70.0, -86.0], [-4.0, 60.0, 8.0], 0.9),
    (Solid, "octopus", [-155.0, 51.5, 93.0], [-135.0, -9.2, -9.2], 0.7),
    // The rabbit leans on the star.
    (Solid, "rabbit", [-167.0, 59.5, -63.0], [168.0, 8.0, 0.0], 0.85),
    // On the rug the snake sleeps in the west, the whale is a ramp to the north.
    (Solid, "snake", [-76.0, 1.2, 4.0], [4.0, 0.0, 0.0], 0.6),
    (Solid, "whale", [-32.0, 1.2, -50.0], [-12.0, 0.0, 0.0], 1.0),
    // The laundry basket, and what was thrown at it and missed.
    (Solid, "laundry_basket", [-38.0, 1.2, 26.0], [84.0, 0.0, 0.0], 1.0),
    (Solid, "sock_ball", [-9.0, 1.2, 8.0], [40.0, 0.0, 0.0], 1.0),
    // A town to drive through. Its main street lies where the race comes along.
    (Solid, "playmat", [128.0, 0.0, 118.0], [0.0, 0.0, 0.0], 1.0),
    // Trousers over the back of the chair, the legs on the far side, and a sock on the seat.
    (Air, "jeans_chair", [111.6, 88.0, -116.0], [90.0, 0.0, 0.0], 1.0),
    (Solid, "sock_crumpled", [79.0, 44.7, -129.0], [20.0, 0.0, 0.0], 1.0),
    // School is over: the backpack leans on the toy chest and touches the wall, or cars get stuck behind it.
    (Solid, "backpack", [222.4, 0.0, -149.5], [5.0, 0.0, 0.0], 1.0),
    // The king's hat.
    (Solid, "cap", [215.0, 84.0, -12.0], [6.0, 0.0, 0.0], 1.0),
    // Shoes: before the closet's doors, where the sneaker is a jump, in the closet, beside the bed. The boot's heel
    // stands in the corner and its toe points into the closet, or cars get stuck behind it.
    (Solid, "sneaker_ramp", [128.0, 0.0, 199.5], [-86.0, 0.0, 0.0], 1.0),
    (Solid, "slide_sandal", [-36.0, 0.0, 202.0], [84.0, 0.0, 0.0], 1.0),
    (Solid, "sneaker_side", [192.0, 0.0, 227.0], [12.0, 0.0, 0.0], 1.0),
    (Solid, "boot_standing", [199.1, 0.0, 257.0], [35.0, 0.0, 0.0], 1.0),
    (Solid, "slipper", [-131.0, 0.0, -58.0], [82.0, 0.0, 0.0], 1.0),
    (Solid, "slipper_left", [-146.0, 0.0, -44.0], [131.0, 0.0, 0.0], 1.0),
    // Lost under the bed.
    (Solid, "flip_flop", [-150.0, 0.0, 84.0], [-40.0, 0.0, 0.0], 1.0),
    (Solid, "sock_tunnel", [-216.0, 0.0, -4.0], [12.0, 0.0, 0.0], 1.0),
    (Solid, "sock_crumpled", [-205.0, 0.0, 66.0], [70.0, 0.0, 0.0], 1.0),
    (Solid, "paper_ball", [-146.0, 0.0, 58.0], [20.0, 0.0, 0.0], 1.0),
    // Its solid has an upright rim that stops low cars, and it lies across a lane.
    (Air, "scarf", [-150.0, 0.0, 22.0], [64.0, 0.0, 0.0], 1.0),
    // In the corner behind the alarm clock.
    (Solid, "tissue", [-231.0, 50.0, -147.0], [35.0, 0.0, 0.0], 0.5),
    // The curtains hang from furniture's rod and are tied back beside the window. They end 16 above the desk, or
    // the camera behind a car at the back of the desk would be in the cloth.
    (Air, "curtain_left", [36.3, 228.0, -203.0], [0.0, 0.0, 0.0], 0.94),
    (Air, "curtain_right", [155.7, 228.0, -203.0], [0.0, 0.0, 0.0], 0.94),
];

/// Cloth that hangs where no car gets has thin blocks inside, as two opposite corners: the arm of the camera stops
/// at them, or the player would look at the threads from within. They stay inside of the cloth, which is narrow where
/// it is tied back, and the western curtain is thin below, beside the end of the yardstick.
const BACKINGS: [[[f32; 3]; 2]; 5] = [
    [[23.5, 91.5, -206.0], [37.5, 150.0, -203.6]],
    [[23.5, 150.0, -205.4], [44.0, 226.0, -200.8]],
    [[156.0, 91.5, -205.4], [168.0, 155.0, -200.8]],
    [[148.5, 155.0, -205.4], [170.0, 226.0, -200.8]],
    // The legs of the trousers behind the back of the chair.
    [[113.2, 27.0, -132.5], [115.4, 87.0, -99.0]],
];

fn put(b: &mut Builder, (touch, name, at, turn, size): Thing) {
    let [y, x, z] = turn.map(f32::to_radians);
    let at = Transform::from_translation(Vec3::from(at))
        .with_rotation(Quat::from_euler(EulerRot::YXZ, y, x, z))
        .with_scale(Vec3::splat(size));
    let piece = soft::piece(name, b.kit.detail);
    match touch {
        Solid => stand(b, piece, at),
        Air => show(b, piece, at),
    }
}

pub fn dress(b: &mut Builder) {
    for thing in THINGS {
        put(b, thing);
    }
    let mut backings = Piece::default();
    for corners in BACKINGS {
        let [lo, hi] = corners.map(Vec3::from);
        backings.add_box((lo + hi) / 2.0, (hi - lo) / 2.0, GroundSurface::Fabric);
    }
    stand(b, backings, Transform::IDENTITY);
}
