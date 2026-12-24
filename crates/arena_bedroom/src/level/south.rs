//! The south strip in front of the room door: start and finish of the race, a toy town, and the
//! storage bins that lead back up to the bed.

use super::Builder;
use super::kit::Road;
use super::nav::{WIDE, Way};
use super::route::{Draft, NORTH, WEST};
use crate::plan::*;
use asset_gen::furniture::{BinSpec, storage_bin};
use asset_gen::prelude::SurfaceKind;
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;
use core_sim::surface::GroundSurface;

/// Middle of the climb over the bins.
const CLIMB_Z: f32 = 193.0;
/// Middle of the bridge from the bins to the bed.
const BRIDGE_X: f32 = -224.0;

pub fn build(b: &mut Builder) {
    let (low, high) = (BIN.y, 2.0 * BIN.y);
    let (west, east) = (BINS.min.x + BIN.x / 2.0, BINS.max.x - BIN.x / 2.0);
    for (x, y, lid) in [
        (east, 0.0, [236, 178, 62]),
        (west, 0.0, [44, 118, 190]),
        (west, low, [206, 70, 62]),
    ] {
        let bin = storage_bin(&BinSpec { size: BIN, lid }, b.kit.detail);
        b.kit.place(bin, Transform::from_xyz(x, y, BINS.center().z));
    }
    // A folded moving box fills the slot between the stack and the wall: small cars fell into it from
    // the lid and never came out. It is almost as high as the lid, so no wheel hangs down there either.
    let slit = 0.3;
    let folded = span(
        ROOM.min.x + slit,
        0.0,
        BINS.min.z + 1.0,
        BINS.min.x - slit,
        high - 0.2,
        BINS.max.z - 1.0,
    );
    b.kit.deck(
        "moving_box",
        folded,
        SurfaceKind::Cardboard,
        GroundSurface::Cardboard,
    );

    // One long ramp over the single bin to the top of the stack.
    let up = Draft::new(Vec3::new(-76.0, 0.05, CLIMB_Z), WEST)
        .go(6.0, 0.0)
        .go(98.0, high)
        .go(14.0, 0.0)
        .finish();
    b.kit.road(&up, &Road::cardboard("bin_ramp", 12.0));
    let n = b.nav.along(&up, "bi", Way::both(Z::Floor, WIDE), &[]);

    // Over the gap to the foot of the bed.
    let bridge = Draft::new(Vec3::new(BRIDGE_X, high + 0.05, 153.0), NORTH)
        .go(6.0, 0.0)
        .go(33.0, 9.4)
        .go(21.0, 0.0)
        .finish();
    b.kit.road(&bridge, &Road::cardboard("bed_bridge", 12.0));
    let over = b.nav.along(&bridge, "bb", Way::both(Z::BedTop, WIDE), &[]);

    let nav = &mut b.nav;
    nav.node("bin_foot", Vec3::new(-66.0, 0.0, CLIMB_Z), Z::Floor);
    nav.drive("bin_foot", "bi0", WIDE);
    b.floor_joints.push(("bin_foot".into(), 60.0));
    nav.node("bin_top", Vec3::new(-212.0, high, 190.0), Z::BedTop);
    nav.node("bin_n", Vec3::new(-218.0, high, 163.0), Z::BedTop);
    nav.node("bin_low", Vec3::new(-160.0, low, 164.0), Z::Floor);
    nav.drive(&format!("bi{}", n - 1), "bin_top", WIDE);
    nav.drive("bin_top", "bin_n", WIDE);
    nav.drive("bin_n", "bb0", WIDE);
    nav.drive(&format!("bb{}", over - 1), "bed_sw", WIDE);
    // The single bin is a balcony: drop onto it from the stack, hop down in front of the bed.
    nav.node("bin_lip", Vec3::new(-193.0, high, 166.0), Z::BedTop);
    nav.drive("bin_n", "bin_lip", WIDE);
    nav.fall("bin_lip", "bin_low", WIDE);
    nav.node("bin_edge", Vec3::new(-160.0, low, 150.0), Z::Floor);
    nav.drive("bin_low", "bin_edge", WIDE);
    nav.node("bin_out", Vec3::new(-160.0, 0.0, 126.0), Z::Floor);
    nav.fall("bin_edge", "bin_out", WIDE);
    b.floor_joints.push(("bin_out".into(), 56.0));
}
