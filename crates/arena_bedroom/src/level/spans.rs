//! The orange track over the rug and the windy track in the north-east corner.

use super::Builder;
use super::data::{Motion, MoverDef, VolumeDef};
use super::dresser::WINDY_X;
use super::kit::{DECK, Road, Side};
use super::nav::{WIDE, Way};
use super::route::{Draft, NORTH, Route, SOUTH};
use crate::plan::*;
use asset_gen::furniture::{
    Facing, FanSpec, ToyChestSpec, fan_blades, fan_head, fan_stand, toy_chest,
};
use asset_gen::toys::track::End;
use bevy::prelude::*;
use core_sim::arena::{Volume, VolumeEffect};
use core_sim::nav::NavZone as Z;

/// Speed a car has when it leaves the booster of the orange track.
const BOOST: f32 = 60.0;
/// Radius of the big banked curve over the rug.
const CURVE: f32 = 64.0;
/// Way on the desk, from there to the curve, from the curve to the bed, and over its edge.
const START: f32 = 8.0;
const NORTH_LEG: f32 = 78.0;
const WEST_LEG: f32 = 107.0;
const ARRIVE: f32 = 8.0;
/// Height of the quilt where the track lies on it.
const QUILT: f32 = 55.2;
/// The booster sits this far behind the curve.
const PAD: f32 = 32.0;
/// Thickness of the desk's and of the dresser's top.
const DESK_BOARD: f32 = 3.2;
const DRESSER_BOARD: f32 = 2.6;

/// How the fan swings, in radians and seconds.
const SWAY: f32 = 0.6;
const PERIOD: f32 = 7.0;
/// Turns per second of its blades.
const SPIN: f32 = 2.6;

/// From the desk down to the bed. The booster makes it a one-way road.
pub fn orange() -> Route {
    let from = DESK.max.y + DECK;
    let fall = QUILT + DECK - from;
    let curve = CURVE * std::f32::consts::FRAC_PI_2;
    let grade = fall / (NORTH_LEG + curve + WEST_LEG);
    Draft::new(Vec3::new(44.0, from, -150.0), SOUTH)
        .go(START, 0.0)
        .go(NORTH_LEG, NORTH_LEG * grade)
        .right(CURVE, 90.0, curve * grade, 20.0)
        .go(WEST_LEG, WEST_LEG * grade)
        .go(ARRIVE, 0.0)
        .finish()
}

/// From the dresser around the corner to the desk.
pub fn windy() -> Route {
    Draft::new(Vec3::new(WINDY_X, DRESSER.max.y + DECK, -50.0), NORTH)
        .go(12.0, 0.0)
        .go(54.0, -3.0)
        .left(48.0, 90.0, DESK.max.y - DRESSER.max.y + 3.0, 6.0)
        .go(12.0, 0.0)
        .finish()
}

pub fn build(b: &mut Builder) {
    // The chest stands below the windy track, so it has to be there before the towers.
    fan(b);
    express(b);
    let windy = windy();
    let at_desk = 12.0 + 54.0 + 48.0 * std::f32::consts::FRAC_PI_2;
    let road = Road::track("windy_track")
        .ends(End::Apron, End::Apron)
        .clamped(12.0, DRESSER_BOARD, false)
        .clamped(at_desk, DESK_BOARD, true);
    // The strip in front of the dresser's north side stays free: between it and a post is less room
    // than a big rig needs.
    let strip = span(192.0, -1.0, -72.0, 238.0, 90.0, -61.0);
    b.kit.keep_free.push(strip);
    b.kit.road(&windy, &road);
    let count = b.nav.along(&windy, "wt", Way::both(Z::Track, WIDE), &[]);
    b.nav.drive("top_n", "wt0", WIDE);
    b.nav.drive(&format!("wt{}", count - 1), "desk_e", WIDE);
}

fn express(b: &mut Builder) {
    let orange = orange();
    let pad = START + NORTH_LEG + CURVE * std::f32::consts::FRAC_PI_2 + PAD;
    let road = Road::track("orange_track")
        .ends(End::Apron, End::Apron)
        .clamped(4.0, DESK_BOARD, false)
        .booster(pad, BOOST);
    b.kit.road(&orange, &road);
    // One turns into it at speed, right at the edge of the desk.
    b.kit.mouth(&orange, &road, &[Side::Left, Side::Right]);
    let marks = [pad - 10.0, pad + 18.0];
    let count = b
        .nav
        .along(&orange, "ot", Way::single(Z::Track, WIDE), &marks);
    b.nav.drive_one_way("desk_t1", "ot0", WIDE);
    b.nav
        .drive_one_way(&format!("ot{}", count - 1), "bed_e", WIDE);
    b.boosters.push(("ot", orange.at(pad).pos));
}

/// The fan on the toy chest swings to and fro and blows across the windy curve.
fn fan(b: &mut Builder) {
    let detail = b.kit.detail;
    let chest = ToyChestSpec {
        size: CHEST.size(),
        facing: Facing::South,
    };
    b.kit.place(
        toy_chest(&chest, detail),
        Transform::from_translation(CHEST.base()),
    );
    let spec = FanSpec::default();
    let foot = Vec3::new(224.0, CHEST.max.y, -194.0);
    let head = foot + spec.pivot();
    // Towards the middle of the curve and on over its inner side.
    let aim = Vec3::new(196.0, head.y, -148.0);
    let ahead = (aim - head).normalize_or(Vec3::NEG_X);
    let turn = Transform::default().looking_to(ahead, Vec3::Y).rotation;
    b.kit.place(
        fan_stand(&spec, detail),
        Transform::from_translation(foot).with_rotation(turn),
    );
    b.movers.push(MoverDef {
        name: "fan_head",
        piece: fan_head(&spec, detail),
        home: Transform::from_translation(head).with_rotation(turn),
        // The same swing as the wind.
        motion: Motion::Sway {
            axis: Vec3::Y,
            angle: SWAY,
            period: PERIOD,
        },
        carries: Some(Box::new(MoverDef {
            name: "fan_blades",
            piece: fan_blades(&spec, detail),
            home: Transform::from_translation(spec.axle()),
            motion: Motion::Spin {
                axis: Vec3::Z,
                speed: SPIN * std::f32::consts::TAU,
            },
            carries: None,
        })),
    });
    let reach = 110.0;
    b.volumes.push(VolumeDef {
        name: "fan_wind",
        transform: Transform::from_translation(head + ahead * (reach / 2.0 + 6.0))
            .with_rotation(turn),
        volume: Volume {
            half: Vec3::new(17.0, 14.0, reach / 2.0),
            effect: VolumeEffect::Wind {
                strength: 10.0,
                sway: SWAY,
                period: PERIOD,
            },
        },
    });
}
