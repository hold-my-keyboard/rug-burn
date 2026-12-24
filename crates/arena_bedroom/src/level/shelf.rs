//! The bookshelf on the north wall: a reading nook at the bottom, a drive-through at desk height, and
//! a yardstick that climbs through the tall compartment to the perch above the desk.

use super::Builder;
use super::kit::Road;
use super::nav::{WIDE, Way};
use super::route::{Draft, EAST, NORTH, WEST};
use crate::plan::*;
use asset_gen::furniture::{BookshelfSpec, Facing, bookshelf};
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;

/// Height of the perch on the pile of books, where the yardstick ends.
pub const PERCH: f32 = 110.0;
/// Middle of the yardstick's lane and of the ruler bridge below it. Both pass between the posts.
const HIGH_LANE: f32 = -198.2;
const LOW_LANE: f32 = -186.0;

pub fn build(b: &mut Builder) {
    let spec = BookshelfSpec {
        size: BOOKSHELF.size(),
        facing: Facing::South,
        shelves: SHELF_HEIGHTS.to_vec(),
    };
    let piece = bookshelf(&spec, b.kit.detail);
    b.kit
        .place(piece, Transform::from_translation(BOOKSHELF.base()));
    nook(b);
    through(b);
}

/// Where the skirting board along the north wall ends.
const SKIRTING: f32 = ROOM.min.z + 2.6;

/// The bottom shelf hides a car from everybody above. Notebooks lean against it from three sides.
///
/// The ramps at both ends stand away from the wall, because a leg of the desk and a post of the track leave no room
/// there at their foot. The strip behind them was a pit, in the east with no way out: whoever came off that side of
/// the ramp stayed in it. A second notebook lies there now, as high as the first, from the leg or the post up to the
/// shelf. So the ramp goes to the wall, and has no side to fall off.
fn nook(b: &mut Builder) {
    let floor = SHELF_HEIGHTS[0] + 0.05;
    // The last number tells where the second notebook begins, and on which side it lies.
    let ways = [
        ("nf", Vec3::new(-60.0, 0.05, -148.0), NORTH, 41, None),
        (
            "ne",
            Vec3::new(34.0, 0.05, -193.0),
            WEST,
            42,
            Some((1.0, 8.5)),
        ),
        (
            "nw",
            Vec3::new(-122.0, 0.05, -193.0),
            EAST,
            43,
            Some((-1.0, 6.8)),
        ),
    ];
    let inside = [
        ("nook_w", -78.0, -193.0),
        ("nook_m", -58.0, -193.0),
        ("nook_e", -12.0, -193.0),
    ];
    for (name, x, z) in inside {
        b.nav.node(name, Vec3::new(x, floor, z), Z::Bookshelf);
    }
    b.nav.chain(WIDE, &["nook_w", "nook_m", "nook_e"]);
    let goals = ["nook_m", "nook_e", "nook_w"];
    for ((prefix, start, yaw, seed, second), goal) in ways.into_iter().zip(goals) {
        let route = Draft::new(start, yaw)
            .go(4.0, 0.0)
            .go(20.0, 8.0)
            .go(7.0, 0.0)
            .ease(3.0)
            .finish();
        let road = Road::notebook("nook_ramp", 12.0).filled_to(0.0);
        b.kit.road(&route, &road);
        b.kit.books_under(&route, &road, (13.0, 24.5), 0.0, seed);
        if let Some((side, from)) = second {
            let width = start.z - road.width / 2.0 - SKIRTING;
            let offset = side * (road.width + width) / 2.0;
            // It ends at the corner post of the shelf.
            let beside = route.beside(offset, from, 29.9);
            let road = Road::notebook("nook_ramp", width).filled_to(0.0);
            b.kit.verge(&beside, &road);
        }
        let n = b
            .nav
            .along(&route, prefix, Way::both(Z::Bookshelf, WIDE), &[]);
        b.nav.drive(&format!("{prefix}{}", n - 1), goal, WIDE);
        let foot = format!("{prefix}_foot");
        let before = start - super::route::heading(yaw) * 9.0;
        b.nav.node(&foot, before.with_y(0.0), Z::Floor);
        b.nav.drive(&foot, &format!("{prefix}0"), WIDE);
        b.floor_joints.push((foot, 60.0));
    }
}

/// From the helix straight through to the desk, and up the yardstick to the perch.
fn through(b: &mut Builder) {
    let y = SHELF_HEIGHTS[2];
    let n = &mut b.nav;
    n.node("shelf_1", Vec3::new(-80.0, y, LOW_LANE), Z::Bookshelf);
    n.node("shelf_2", Vec3::new(-46.0, y, LOW_LANE), Z::Bookshelf);
    n.node("shelf_3", Vec3::new(-12.0, y, LOW_LANE), Z::Bookshelf);
    n.chain(WIDE, &["shelf_w", "shelf_1", "shelf_2", "shelf_3"]);

    // A steel ruler: thin enough to lie on both boards without a step.
    let low = Draft::new(Vec3::new(-3.0, y + 0.04, LOW_LANE), EAST)
        .go(1.0, 0.0)
        .go(2.0, 0.26)
        .go(28.0, 0.0)
        .go(2.0, -0.26)
        .go(1.0, 0.0)
        .ease(1.0)
        .finish();
    b.kit.road(&low, &Road::steel("ruler_bridge", 10.0));
    b.nav
        .spot("ruler", Vec3::new(14.0, y, LOW_LANE), Z::Bookshelf, 3.6);
    b.nav.chain(WIDE, &["shelf_3", "ruler", "desk_nw"]);

    let high = Draft::new(Vec3::new(BOOKSHELF.min.x - 3.0, y + 0.06, HIGH_LANE), EAST)
        .go(8.0, 0.0)
        .go(83.0, PERCH - y)
        .go(28.0, 0.0)
        .finish();
    b.kit.road(&high, &Road::ruler("yardstick", 11.0));
    let last = b.nav.along(&high, "ys", Way::both(Z::Bookshelf, WIDE), &[]);
    b.nav.drive("shelf_w", "ys0", WIDE);
    b.nav.drive(&format!("ys{}", last - 1), "perch", WIDE);
}
