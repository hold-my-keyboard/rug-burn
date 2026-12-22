//! The closet in the south wall: a slalom between shoeboxes on the floor, a climb over lids along the
//! back wall, a shelf board as a loft, and a long orange road from there to the top of the dresser.

use super::Builder;
use super::data::VolumeDef;
use super::kit::{DECK, Road};
use super::nav::{WIDE, Way};
use super::route::{Draft, EAST, SOUTH};
use super::shell;
use crate::plan::*;
use asset_gen::furniture::room::closet_loft;
use asset_gen::garage::shapes::rod;
use asset_gen::prelude::SurfaceKind;
use asset_gen::toys::track::End;
use bevy::prelude::*;
use core_sim::arena::{Volume, VolumeEffect};
use core_sim::nav::NavZone as Z;

/// Middle of the climb along the back wall.
const CLIMB_Z: f32 = 262.5;
/// Where the road to the dresser meets the loft.
const JOINT_X: f32 = 189.0;
/// Thickness of the dresser's top and of the loft.
const DRESSER_BOARD: f32 = 2.6;
const LOFT_BOARD: f32 = 2.0;
/// Depth (z) and height of the low clothes rail, and where it ends: above the loft long coats hang.
const RAIL: Vec2 = Vec2::new(236.0, 100.0);
const RAIL_END: f32 = 156.0;

pub fn build(b: &mut Builder) {
    // The slalom: boxes stick out from the doors and from the climb in turn.
    for (x0, z0, x1, z1, h, seed) in [
        (86.0, 214.5, 106.0, 235.0, 12.0, 1),
        (116.0, 238.0, 137.0, 256.0, 12.0, 2),
        (146.0, 214.5, 160.0, 234.0, 13.0, 3),
    ] {
        b.kit.shoebox(span(x0, 0.0, z0, x1, h, z1), seed);
    }
    b.kit
        .shoebox(span(147.0, 13.0, 215.0, 159.5, 25.0, 233.0), 4);
    // A long sheet over boxes along the back wall makes the way up.
    let up = Draft::new(Vec3::new(61.0, 0.05, CLIMB_Z), EAST)
        .go(4.0, 0.0)
        // Round off before the board's edge, or it stands in the way like a kerb.
        .go(88.0, LOFT.max.y)
        .go(22.0, 0.0)
        .finish();
    let sheet = Road::cardboard("closet_climb", 12.0).filled_to(0.0);
    b.kit.road(&up, &sheet);
    for (from, to, seed) in [(27.0, 47.0, 51), (50.0, 70.0, 54), (73.0, 93.0, 58)] {
        b.kit.boxes_under(&up, &sheet, (from, to), 0.0, seed);
    }
    let count = b.nav.along(&up, "cl", Way::both(Z::Closet, WIDE), &[]);

    let size = LOFT.size().with_y(LOFT.max.y);
    let loft = closet_loft(size, b.kit.detail);
    b.kit
        .place(loft, Transform::from_translation(LOFT.base().with_y(0.0)));

    let y = LOFT.max.y;
    let n = &mut b.nav;
    n.node("loft_s", Vec3::new(188.0, y, 256.0), Z::Closet);
    n.node("loft_n", Vec3::new(JOINT_X, y, 230.0), Z::Closet);
    n.drive(&format!("cl{}", count - 1), "loft_s", WIDE);
    n.drive("loft_s", "loft_n", WIDE);

    // The slalom on the floor, from door to door.
    n.node("cw", Vec3::new(75.0, 0.0, 202.0), Z::Floor);
    n.node("c1", Vec3::new(72.0, 0.0, 224.0), Z::Closet);
    // Whoever wants up the climb begins in front of it, or a wheel rides up the side of the sheet.
    n.node("c0", Vec3::new(62.0, 0.0, 246.0), Z::Closet);
    n.node("c2", Vec3::new(77.0, 0.0, 244.0), Z::Closet);
    n.node("c3", Vec3::new(98.0, 0.0, 246.0), Z::Closet);
    n.node("c4", Vec3::new(126.0, 0.0, 226.0), Z::Closet);
    n.node("c5", Vec3::new(152.5, 0.0, 244.0), Z::Closet);
    n.node("c6", Vec3::new(178.0, 0.0, 236.0), Z::Closet);
    n.node("ce", Vec3::new(182.0, 0.0, 202.0), Z::Floor);
    n.chain(WIDE, &["cw", "c1", "c2", "c3", "c4", "c5", "c6", "ce"]);
    n.chain(WIDE, &["c2", "c0", "cl0"]);
    b.floor_joints.push(("cw".into(), 56.0));
    b.floor_joints.push(("ce".into(), 56.0));

    dresser_road(b);
    jackets(b);
}

/// From the top of the dresser over the south-east corner down to the loft.
fn dresser_road(b: &mut Builder) {
    let (top, loft) = (DRESSER.max.y + DECK, LOFT.max.y + DECK);
    let from = 215.0;
    let shift = 116.0;
    let fall = 36.0;
    let road = Draft::new(Vec3::new(from, top, 46.0), SOUTH)
        .go(20.0, 0.0)
        .shift(from - JOINT_X, shift, -fall)
        .go(28.0, loft - top + fall)
        .go(10.0, 0.0)
        .finish();
    let edge = LOFT.min.z - 46.0;
    // No post in the east door, where the way out of the closet joins the floor.
    let door = span(168.0, -1.0, 172.0, 190.0, 70.0, 216.0);
    b.kit.keep_free.push(door);
    let track = Road::track("closet_road")
        .ends(End::Apron, End::Apron)
        .clamped(12.0, DRESSER_BOARD, false)
        .clamped(
            road.length() - (road.last().z - 46.0 - edge),
            LOFT_BOARD,
            true,
        );
    b.kit.road(&road, &track);
    let count = b.nav.along(&road, "sd", Way::both(Z::Track, WIDE), &[]);
    b.nav.drive("top_s", "sd0", WIDE);
    b.nav.drive(&format!("sd{}", count - 1), "loft_n", WIDE);
}

/// Jackets on a low rail hang down to the floor. Cars push through them and lose speed.
fn jackets(b: &mut Builder) {
    // From the same wall as the high rail, but within reach of a child. Its free end hangs from it.
    let (from, to) = shell::spec().hanger_rod();
    let at = |end: Vec3| Vec3::new(end.x.min(RAIL_END), RAIL.y, RAIL.x);
    let rail = rod(at(from), at(to), 1.2, 24);
    b.kit.show("hanger_rail", rail, SurfaceKind::BrushedSteel);
    let hanger = rod(at(to), to.with_x(RAIL_END), 0.5, 12);
    b.kit.show("hanger_rail", hanger, SurfaceKind::BrushedSteel);
    for (name, x, z) in [("jacket_a", 111.0, 243.0), ("jacket_b", 141.0, 226.0)] {
        b.volumes.push(VolumeDef {
            name,
            transform: Transform::from_xyz(x, 6.0, z),
            volume: Volume {
                half: Vec3::new(4.0, 6.0, 11.0),
                effect: VolumeEffect::Drag { amount: 1.1 },
            },
        });
    }
}
