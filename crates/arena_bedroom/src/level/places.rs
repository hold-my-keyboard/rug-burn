//! Where matches happen: spawn points, pickup pads, capture zones and the race course.

use super::Builder;
use super::route::{EAST, NORTH, SOUTH, WEST};
use super::world::StaticWorld;
use super::{dresser, spans};
use crate::plan::*;
use bevy::prelude::*;
use core_sim::arena::{Checkpoint, PickupPad, ZoneSpot};
use core_sim::nav::{LinkKind, NavGraph, NodeId};
use core_sim::pickups::PickupKind as P;

/// Seats of a full race grid.
const GRID: u8 = 12;

pub fn build(b: &mut Builder) {
    spawns(b);
    pads(b);
    zones(b);
    course(b);
}

fn spawns(b: &mut Builder) {
    let rug = RUG.max.y;
    // Free for all: spread over the room, each with a free run of at least 80 units and a wide view.
    // The finest comes first, because the player of a new match gets it: from the rug north between
    // the block towers to the shield, the helix to the left, the window to the right and the orange
    // track above. A test measures every one of them.
    for (x, y, z, yaw) in [
        (10.0, rug, 84.0, NORTH),
        (-108.0, 0.0, -78.0, SOUTH),
        (60.0, rug, 89.0, WEST),
        (-70.0, rug, 60.0, EAST),
        (110.0, rug, 40.0, WEST),
        (199.0, 84.0, 40.0, NORTH),
        (128.0, 75.0, -163.0, WEST),
        (-70.0, rug, -60.0, NORTH),
        (-108.0, 0.0, 30.0, SOUTH),
        (140.0, 0.0, -90.0, SOUTH),
        (140.0, 0.0, 90.0, NORTH),
        (120.0, 0.0, 160.0, WEST),
        (-20.0, 0.0, -130.0, WEST),
        (62.0, 0.0, -118.0, WEST),
        (146.0, 0.0, 165.0, NORTH),
        (-75.0, 0.0, 165.0, EAST),
    ] {
        b.spawn(Vec3::new(x, y, z), yaw, None, None);
    }
    // Red starts in the west between the bed and the rug, blue in the east below the dresser. Both
    // stand in a file with the whole length of the room in front of them, so far apart that the camera
    // behind a car does not have the next one's gun in its picture. Red's lane is the only one on that
    // side that passes between the legs of all the tracks.
    for i in 0..6 {
        let z = 96.0 - i as f32 * 26.0;
        b.spawn(Vec3::new(-108.0, 0.0, z), NORTH, Some(0), None);
        b.spawn(Vec3::new(140.0, 0.0, z), NORTH, Some(1), None);
    }
    // Two staggered columns behind the line in front of the room door.
    for i in 0..GRID {
        let x = 9.0 - f32::from(i) * 7.0;
        let z = if i % 2 == 0 { 172.0 } else { 187.0 };
        b.spawn(Vec3::new(x, 0.0, z), EAST, None, Some(i));
    }
}

fn pads(b: &mut Builder) {
    for (x, y, z, kind) in [
        // Strong things in risky places.
        (34.0, 110.0, -198.2, P::Overcharge),
        (-212.0, 0.0, 34.0, P::Overcharge),
        (10.0, 1.2, 0.0, P::Shield),
        (214.0, 84.0, 14.0, P::Shield),
        // Repairs where one can hide.
        (-12.0, 8.0, -193.0, P::Repair),
        (152.0, 0.0, 245.0, P::Repair),
        (-214.0, 50.0, -126.0, P::Repair),
        (222.0, 0.0, 128.0, P::Repair),
        (172.0, dresser::STAGE + dresser::MORE, 16.0, P::Repair),
        // Ammo on the main ways.
        (180.0, dresser::STEP + dresser::MORE, 30.0, P::Ammo),
        (104.0, 75.0, -161.0, P::Ammo),
        (-160.0, 22.0, 164.0, P::Ammo),
        (-183.0, 50.3, 58.0, P::Ammo),
        (60.0, 0.0, 150.0, P::Ammo),
        (80.0, 0.0, -176.0, P::Ammo),
        // Boost before straights and jumps.
        (-143.0, 0.0, -153.0, P::Boost),
        (140.0, 0.0, 40.0, P::Boost),
        (188.0, 40.0, 256.0, P::Boost),
        (-46.0, 75.0, -186.0, P::Boost),
        (77.0, 45.0, -108.0, P::Boost),
    ] {
        b.pads.push(PickupPad {
            position: Vec3::new(x, y, z),
            kind,
            air: false,
        });
    }
    // Only for those who fly. The two bottles lead the way: across the rug to the bed, and from the
    // chair up to the desk.
    for (x, y, z, kind) in [
        (-78.0, 34.0, 30.0, P::Boost),
        (128.0, 58.0, -92.0, P::Boost),
        // The gap between the bookshelf and the ceiling: a climb of a whole tank, straight up the wall.
        (-44.0, 214.0, -190.0, P::SuperGun),
        // Inside the spiral of the orange track: through the middle, from above or from below.
        (-143.0, 58.0, -153.0, P::SuperItem),
        // The gap over the top shelf of the closet: in beside the mirror door, and hardly higher
        // than a truck.
        (180.0, 190.0, 240.0, P::SuperGun),
        // Above the rim of the basketball hoop on the door. Whoever wants it has to dunk.
        (-53.0, 192.0, 196.0, P::SuperItem),
    ] {
        b.pads.push(PickupPad {
            position: Vec3::new(x, y, z),
            kind,
            air: true,
        });
    }
}

/// Distance between two small fuel bottles on the ground, and from any other pickup.
const FUEL_APART: f32 = 56.0;
const FUEL_ASIDE: f32 = 20.0;
/// How many of them hang in each trail through the air, and the room they need around them.
const TRAIL: u16 = 4;
const TRAIL_ROOM: f32 = 5.0;

/// Trails of fuel through the air, from one high place to the next: begin, end, and how far the middle
/// is above both.
const TRAILS: [(Vec3, Vec3, f32); 9] = [
    // Off the rug and onto the bed.
    (
        Vec3::new(-52.0, 16.0, 44.0),
        Vec3::new(-122.0, 66.0, 40.0),
        8.0,
    ),
    // Off the bed and over to the desk.
    (
        Vec3::new(-108.0, 80.0, -40.0),
        Vec3::new(22.0, 96.0, -128.0),
        16.0,
    ),
    // From the desk to the dresser.
    (
        Vec3::new(150.0, 96.0, -128.0),
        Vec3::new(204.0, 102.0, -74.0),
        8.0,
    ),
    // Off the dresser into the middle of the room, and on from there to the bed.
    (
        Vec3::new(178.0, 104.0, 30.0),
        Vec3::new(56.0, 116.0, 44.0),
        12.0,
    ),
    (
        Vec3::new(-14.0, 120.0, 40.0),
        Vec3::new(-116.0, 82.0, 16.0),
        6.0,
    ),
    // The way up to the four that supercharge. None of these trails goes all the way.
    (
        Vec3::new(-44.0, 92.0, -140.0),
        Vec3::new(-44.0, 170.0, -164.0),
        0.0,
    ),
    (
        Vec3::new(140.0, 60.0, 150.0),
        Vec3::new(176.0, 140.0, 196.0),
        0.0,
    ),
    (
        Vec3::new(-53.0, 60.0, 96.0),
        Vec3::new(-53.0, 150.0, 158.0),
        0.0,
    ),
    // Up from the welcome mat over the rug.
    (
        Vec3::new(30.0, 18.0, 128.0),
        Vec3::new(30.0, 104.0, 74.0),
        6.0,
    ),
];

/// Small bottles of fuel all over the room. On the ground they lie on the roads: first where a jump
/// begins, then evenly over the rest. The others lead through the air.
pub(super) fn fuel(nav: &NavGraph, world: &StaticWorld, pads: &mut Vec<PickupPad>) {
    let jumps = nav.links.iter().filter_map(|link| {
        matches!(link.kind, LinkKind::Jump { .. } | LinkKind::Boost).then_some(link.from)
    });
    let all = 0..nav.nodes.len() as NodeId;
    let others: Vec<Vec3> = pads.iter().map(|pad| pad.position).collect();
    let mut laid: Vec<Vec3> = Vec::new();
    for node in jumps.chain(all) {
        let at = nav.node(node).position + Vec3::Y * super::PAD_LIFT;
        let near = |list: &[Vec3], room: f32| list.iter().any(|p| p.distance(at) < room);
        if !near(&laid, FUEL_APART) && !near(&others, FUEL_ASIDE) {
            laid.push(at);
        }
    }
    let mut put = |position, air| {
        pads.push(PickupPad {
            position,
            kind: P::Fuel,
            air,
        });
    };
    laid.into_iter().for_each(|at| put(at, false));
    for (from, to, rise) in TRAILS {
        for step in 0..TRAIL {
            let t = f32::from(step) / f32::from(TRAIL - 1);
            let at = from.lerp(to, t) + Vec3::Y * rise * 4.0 * t * (1.0 - t);
            // Where a track or a lamp is in the way there is a gap in the trail.
            if !world.blocked(at - Vec3::Y * 1.5, TRAIL_ROOM) {
                put(at, true);
            }
        }
    }
}

fn zones(b: &mut Builder) {
    for (name, x, y, z, radius) in [
        ("Dresser Top", 214.0, 84.0, 12.0, 20.0),
        ("The Rug", 10.0, 1.2, 40.0, 22.0),
        ("Quilt Hills", -183.0, 50.3, 22.0, 22.0),
        ("The Desk", 74.0, 75.0, -160.0, 13.0),
        ("Under the Bed", -190.0, 0.0, 0.0, 22.0),
        ("Shoebox Alley", 126.0, 0.0, 228.0, 14.0),
        ("Welcome Mat", 10.0, 0.0, 150.0, 20.0),
        ("The Bookshelf", -46.0, 75.0, -187.0, 13.0),
    ] {
        b.zones.push(ZoneSpot {
            name,
            position: Vec3::new(x, y, z),
            radius,
        });
    }
}

/// One lap: floor, drawers, dresser, windy track, desk, orange track, bed, quilt, finish.
fn course(b: &mut Builder) {
    let mut gate = |x: f32, y: f32, z: f32, yaw: f32, half_width: f32| {
        b.gates.push(Checkpoint {
            position: Vec3::new(x, y, z),
            forward: super::route::heading(yaw),
            half_width,
        });
    };
    let half = std::f32::consts::FRAC_PI_4;
    gate(20.0, 0.0, 178.0, EAST, 26.0);
    gate(112.0, 0.0, 142.0, EAST + half, 26.0);
    gate(139.0, 0.0, 20.0, NORTH, 16.0);
    // Far from the road on the right, so that one swings wide for the turn onto it.
    gate(133.0, 0.0, -100.0, NORTH, 20.0);
    // In the mouth of the road up the drawers.
    let foot = dresser::climb().at(6.0).pos;
    gate(foot.x, foot.y, foot.z, SOUTH, 9.0);
    gate(161.0, 25.6, -50.0, SOUTH, 6.0);
    // In the middle of the bend above the stage.
    let bend = dresser::climb().at(dresser::APEX).pos;
    gate(bend.x, bend.y, bend.z, EAST, 6.0);
    gate(205.0, 84.0, -44.0, EAST + half, 14.0);
    let mid = spans::windy().at(66.0 + 38.0);
    gate(mid.pos.x, mid.pos.y, mid.pos.z, mid.yaw(), 6.0);
    gate(112.0, 75.0, -160.0, WEST, 14.0);
    let orange = spans::orange();
    for s in [40.0, 140.0, 262.0] {
        let at = orange.at(s);
        gate(at.pos.x, at.pos.y, at.pos.z, at.yaw(), 6.0);
    }
    gate(-183.0, 50.3, 24.0, SOUTH, 18.0);
    gate(-119.0, 53.0, 61.0, EAST - half, 17.0);
    gate(-52.0, 9.0, 133.0, EAST - half, 17.0);
}
