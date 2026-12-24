//! The study desk below the window: a crossroads at height 75 with a hairpin of rulers and hardcover
//! books up to the perch, and a straight climb from the rug over the chair.

use super::Builder;
use super::kit::Road;
use super::nav::{NARROW, WIDE, Way};
use super::route::{Draft, EAST, NORTH, WEST};
use super::shelf::PERCH;
use crate::plan::*;
use asset_gen::furniture::{ChairSpec, DeskSpec, Facing};
use asset_gen::{furniture, toys};
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;

/// Height of the landing between the two flights of the hairpin.
const LANDING: f32 = 92.5;
/// Middle of the two flights. The upper one stays clear of the window sill.
const LOWER: f32 = -180.5;
const UPPER: f32 = -198.2;

pub fn build(b: &mut Builder) {
    let top = DESK.max.y;
    let spec = DeskSpec {
        size: DESK.size(),
        facing: Facing::South,
        ..DeskSpec::default()
    };
    let piece = furniture::desk(&spec, b.kit.detail);
    b.kit.place(piece, Transform::from_translation(DESK.base()));

    hairpin(b);
    chair(b);

    let n = &mut b.nav;
    n.node("desk_nw", Vec3::new(31.0, top, -186.0), Z::Desk);
    n.node("desk_w", Vec3::new(33.0, top, -172.0), Z::Desk);
    n.node("desk_t1", Vec3::new(44.0, top, -163.0), Z::Desk);
    n.node("desk_m", Vec3::new(74.0, top, -162.0), Z::Desk);
    n.node("desk_c", Vec3::new(104.0, top, -162.0), Z::Desk);
    n.node("desk_e", Vec3::new(130.0, top, -164.0), Z::Desk);
    n.node("desk_ne", Vec3::new(129.0, top, -182.0), Z::Desk);
    n.chain(
        WIDE,
        &[
            "desk_nw", "desk_w", "desk_t1", "desk_m", "desk_c", "desk_e", "desk_ne",
        ],
    );
    n.drive("desk_w", "desk_m", WIDE);
}

fn hairpin(b: &mut Builder) {
    let y = DESK.max.y;
    let up = Draft::new(Vec3::new(40.0, y + 0.05, LOWER), EAST)
        .go(8.0, 0.0)
        .go(48.0, LANDING - y)
        .go(8.0, 0.0)
        .finish();
    let first = Road::ruler("book_flight", 11.0).filled_to(y);
    b.kit.road(&up, &first);
    // The piles end where the upper flight does. Whoever falls off behind it, even the widest car, drives along the
    // wall and out again.
    let back = UPPER - 5.5;
    b.kit
        .books(span(100.0, y, back, 121.0, LANDING, -175.0), 11);
    let on = Draft::new(Vec3::new(104.0, LANDING + 0.05, UPPER), WEST)
        .go(8.0, 0.0)
        .go(48.0, PERCH - LANDING)
        .go(6.0, 0.0)
        .finish();
    let second = Road::cardboard("book_flight", 11.0).filled_to(y);
    b.kit.road(&on, &second);
    // Piles of books carry both flights.
    for (from, to, seed) in [(20.0, 34.0, 21), (38.0, 54.0, 22)] {
        b.kit.books_under(&up, &first, (from, to), y, seed);
    }
    for (from, to, seed) in [(6.0, 20.0, 23), (24.0, 38.0, 24), (42.0, 56.0, 25)] {
        b.kit.books_under(&on, &second, (from, to), y, seed);
    }
    // As far as the desk goes: the yardstick ends here, and the smallest wheels fall into any slit.
    b.kit
        .books(span(DESK.min.x, y, back, 43.5, PERCH, -192.4), 12);
    // Books stand between the flights, so nobody falls into the gap. Three slim ones lie on top of them:
    // they show how high the barrier is that ends the landing.
    let row = span(46.0, y, -192.4, 99.5, LANDING + 3.0, -186.2);
    b.kit.blocker(row, core_sim::surface::GroundSurface::Paper);
    let standing = toys::books::book_row(row.size().x, 17.5, 5, b.kit.detail).frozen();
    let at = Vec3::new(row.center().x, y, row.max.z + 0.2);
    b.kit.decorate(standing, Transform::from_translation(at));
    for (from, to, seed) in [(46.0, 63.4, 26), (63.8, 81.8, 27), (82.2, 99.5, 28)] {
        let lying = span(from, LANDING, row.min.z, to, row.max.y, row.max.z);
        b.kit.books(lying, seed);
    }

    let way = Way::both(Z::Desk, WIDE);
    let a = b.nav.along(&up, "ha", way, &[]);
    let c = b.nav.along(&on, "hc", way, &[]);
    let n = &mut b.nav;
    n.node("hair", Vec3::new(113.0, LANDING, -191.0), Z::Desk);
    n.node("perch", Vec3::new(34.0, PERCH, UPPER), Z::Desk);
    n.drive("ruler", "ha0", WIDE);
    n.drive("desk_w", "ha0", WIDE);
    n.drive(&format!("ha{}", a - 1), "hair", WIDE);
    n.drive("hair", "hc0", WIDE);
    n.drive(&format!("hc{}", c - 1), "perch", WIDE);
}

/// The chair looks west; a yardstick leans on a book on its seat, a school ruler goes on from there.
fn chair(b: &mut Builder) {
    let spec = ChairSpec {
        size: CHAIR.size(),
        seat: CHAIR_SEAT,
        facing: Facing::West,
    };
    let piece = furniture::chair(&spec, b.kit.detail);
    b.kit
        .place(piece, Transform::from_translation(CHAIR.base()));

    let x = 92.0;
    let prop = CHAIR_SEAT + 4.2;
    let book = span(x - 9.0, CHAIR_SEAT - 0.2, -111.0, x + 9.0, prop, -92.6);
    b.kit.books(book, 31);
    // Both rulers are level where they reach the edge they lean on.
    let long = Draft::new(Vec3::new(x, RUG.max.y + 0.05, 26.0), NORTH)
        .go(8.0, 0.0)
        .go(104.0, prop - RUG.max.y)
        .go(10.0, 0.0)
        .finish();
    b.kit.road(&long, &Road::ruler("yardstick", 12.0));
    let short = Draft::new(Vec3::new(x, prop + 0.06, -95.0), NORTH)
        .go(4.0, 0.0)
        .go(43.0, DESK.max.y - prop)
        .go(13.0, 0.0)
        .ease(4.0)
        .finish();
    b.kit.road(&short, &Road::ruler("school_ruler", 9.0));
    let a = b.nav.along(&long, "ca", Way::both(Z::Desk, WIDE), &[]);
    let s = b.nav.along(&short, "cb", Way::both(Z::Desk, NARROW), &[]);
    let n = &mut b.nav;
    n.node("chair_foot", Vec3::new(x, RUG.max.y, 36.0), Z::Rug);
    n.drive("chair_foot", "ca0", WIDE);
    n.drive(&format!("ca{}", a - 1), "cb1", NARROW);
    n.drive(&format!("cb{}", s - 1), "desk_m", NARROW);
    n.drive(&format!("cb{}", s - 1), "desk_c", NARROW);
    b.floor_joints.push(("chair_foot".into(), 52.0));
    // The rest of the seat is a small stage of its own.
    n.node("seat", Vec3::new(77.0, CHAIR_SEAT, -112.0), Z::Desk);
    n.fall(&format!("ca{}", a - 1), "seat", WIDE);
    n.node("seat_out", Vec3::new(52.0, 0.0, -112.0), Z::Floor);
    n.fall("seat", "seat_out", WIDE);
    b.floor_joints.push(("seat_out".into(), 52.0));
}
