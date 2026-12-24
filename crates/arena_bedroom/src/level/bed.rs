//! The west of the room: the bed with its hills, the quilt that slid down to the floor, the dark
//! cavern below and the nightstand.

use super::Builder;
use super::nav::WIDE;
use crate::plan::*;
use asset_gen::furniture::{BedSpec, Facing, NightstandSpec, bed, nightstand};
use asset_gen::pad::{Rim, pad};
use asset_gen::prelude::{Surface, SurfaceKind};
use asset_gen::soft;
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;
use core_sim::surface::GroundSurface as G;
use std::f32::consts::FRAC_PI_2;

/// Posts and board at the foot end stay below the quilt: cars leap over them.
const FOOT_POSTS: f32 = 50.0;
const FOOT_BOARD: f32 = 46.0;

/// The long wedge cushion between the quilt and the wall, seen from the foot of the bed: how far each
/// corner is from the wall and how high above its lower edge, counter-clockwise. The quilt's edge is
/// between 51 and 57 high there, the cushion stands over all of it and slopes down onto it.
const CUSHION: [Vec2; 7] = [
    Vec2::new(0.0, 0.0),
    Vec2::new(12.2, 0.0),
    Vec2::new(12.4, 4.5),
    Vec2::new(11.6, 8.2),
    Vec2::new(9.4, 11.2),
    Vec2::new(5.0, 15.6),
    Vec2::new(0.0, 20.5),
];
/// Height of its lower edge, and where it begins and ends: from the headboard to the foot of the quilt.
const CUSHION_LOW: f32 = 47.0;
const CUSHION_Z: (f32, f32) = (-90.5, 104.5);

/// The middle of the slid-off quilt: over the bed's edge, three spots on the slope, on the floor.
const SLIDE: [Vec3; 5] = [
    Vec3::new(-119.0, 53.0, 61.0),
    Vec3::new(-101.0, 44.5, 79.0),
    Vec3::new(-80.0, 28.0, 100.0),
    Vec3::new(-59.0, 14.0, 121.0),
    Vec3::new(-37.0, 1.0, 143.0),
];

pub fn build(b: &mut Builder) {
    let frame = BedSpec {
        size: BED.size(),
        facing: Facing::South,
        post: BED_POST,
        foot_height: FOOT_POSTS,
        foot_board: FOOT_BOARD,
        rail_top: 30.0,
        slat_top: 27.4,
    };
    let frame = bed(&frame, b.kit.detail);
    b.kit.place(frame, Transform::from_translation(BED.base()));
    let bedding = soft::piece("bedding", b.kit.detail);
    b.kit
        .place(bedding, Transform::from_translation(BED.base()));
    // The quilt is only a skin; the mattress below it is solid.
    let (c, m) = (BED.base(), Vec3::new(49.5, 0.0, 98.5));
    let mattress = Span::new((c - m).with_y(27.5), (c + m).with_y(47.5));
    b.kit.blocker(mattress, G::Fabric);
    cushion(b);
    let stand = NightstandSpec {
        size: NIGHTSTAND.size(),
        facing: Facing::East,
        ..NightstandSpec::default()
    };
    let stand = nightstand(&stand, b.kit.detail);
    b.kit
        .place(stand, Transform::from_translation(NIGHTSTAND.base()));
    // A folded moving box fills the slot behind it, in which a small car would stay for ever.
    let (n, slit) = (NIGHTSTAND, 0.3);
    let folded = span(
        ROOM.min.x + slit,
        0.0,
        n.min.z + 1.0,
        n.min.x - slit,
        n.max.y - 1.0,
        n.max.z - 1.0,
    );
    b.kit
        .deck("moving_box", folded, SurfaceKind::Cardboard, G::Cardboard);
    top_ways(b);
}

/// Between the quilt's edge and the wall is a slot just wide enough to swallow a small car. A long
/// cushion fills it, and its slope leads whoever lands there back onto the quilt.
fn cushion(b: &mut Builder) {
    let (head, foot) = CUSHION_Z;
    let at = |p: Vec2, z: f32| Vec3::new(ROOM.min.x + p.x, CUSHION_LOW + p.y, z);
    let corners = CUSHION
        .iter()
        .flat_map(|p| [at(*p, head), at(*p, foot)])
        .collect();
    b.kit.hull(corners, G::Fabric);
    // Below it nobody gets in from under the bed either.
    let slot = span(
        ROOM.min.x,
        20.0,
        BED.min.z,
        BED.min.x + 4.5,
        CUSHION_LOW + 0.5,
        BED.max.z,
    );
    b.kit.blocker(slot, G::Hardwood);
    if !b.kit.detail.visuals() {
        return;
    }
    // A pad grows upward. Laid on its side it grows from the headboard to the foot, and what is
    // toward the viewer in its outline points down.
    let middle = CUSHION.iter().sum::<Vec2>() / CUSHION.len() as f32;
    let outline: Vec<Vec2> = CUSHION
        .iter()
        .map(|p| Vec2::new(p.x - middle.x, middle.y - p.y))
        .collect();
    let lying = Transform::from_translation(at(middle, head))
        .with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    let mesh = pad(&outline, foot - head, 1.2, Rim::Round).transformed(lying);
    let cloth = Surface::tinted(SurfaceKind::Knit, [92, 122, 150]);
    b.kit.show("wedge_cushion", mesh, cloth);
}

fn top_ways(b: &mut Builder) {
    let n = &mut b.nav;
    // The valley down the middle and the flat spots beside it; the hills are for whoever dares. An
    // octopus sits between bed_se and bed_s, both ways keep clear of its legs.
    n.node("bed_nw", Vec3::new(-212.0, 55.0, -33.0), Z::BedTop);
    n.node("bed_n", Vec3::new(-182.0, 52.4, -33.0), Z::BedTop);
    n.node("bed_ne", Vec3::new(-150.0, 55.0, -34.0), Z::BedTop);
    n.node("bed_v1", Vec3::new(-182.0, 52.0, -8.0), Z::BedTop);
    n.node("bed_e", Vec3::new(-163.0, 55.0, 0.0), Z::BedTop);
    n.node("bed_v2", Vec3::new(-182.0, 52.0, 20.0), Z::BedTop);
    n.node("bed_e2", Vec3::new(-150.0, 53.2, 47.0), Z::BedTop);
    n.node("bed_v3", Vec3::new(-181.0, 52.0, 50.0), Z::BedTop);
    n.node("bed_se", Vec3::new(-143.0, 53.2, 68.0), Z::BedTop);
    n.node("bed_s", Vec3::new(-184.0, 52.6, 88.0), Z::BedTop);
    n.node("bed_sw", Vec3::new(-212.0, 55.0, 93.0), Z::BedTop);
    n.chain(
        WIDE,
        &["bed_n", "bed_v1", "bed_v2", "bed_v3", "bed_s", "bed_sw"],
    );
    n.chain(WIDE, &["bed_nw", "bed_n", "bed_ne"]);
    n.chain(WIDE, &["bed_v1", "bed_e", "bed_v2"]);
    n.chain(WIDE, &["bed_v3", "bed_e2", "bed_se"]);
    n.chain(WIDE, &["bed_v3", "bed_se"]);
    // Down the slid-off quilt. It is wide, so there are two lines on it.
    let across = Vec3::new(-1.0, 0.0, 1.0).normalize() * 8.0;
    for (name, side) in [("qa", -across), ("qb", across)] {
        for (i, middle) in SLIDE.into_iter().enumerate() {
            let zone = if i < 2 { Z::BedTop } else { Z::Floor };
            n.node(&format!("{name}{i}"), middle + side, zone);
        }
        for i in 1..SLIDE.len() {
            // Cloth is slippery: a slide for everybody, a climb only for the strong ones.
            n.drive_one_way(&format!("{name}{}", i - 1), &format!("{name}{i}"), WIDE);
        }
    }
    // From one line to the other, so that nobody has to turn off to the side to get to a place on the other.
    for i in 1..SLIDE.len() - 1 {
        for (from, to) in [("qa", "qb"), ("qb", "qa")] {
            n.drive_one_way(&format!("{from}{i}"), &format!("{to}{}", i + 1), WIDE);
        }
    }
    n.drive("bed_e2", "qa0", WIDE);
    n.drive("bed_se", "qb0", WIDE);
    n.node("slide_foot", Vec3::new(-20.0, 0.0, 165.0), Z::Floor);
    n.drive("qa4", "slide_foot", WIDE);
    n.drive("qb4", "slide_foot", WIDE);
    b.floor_joints.push(("slide_foot".into(), 60.0));

    // The nightstand is a balcony with a clock on it.
    n.node("night", Vec3::new(-214.0, 50.0, -118.0), Z::Track);
}

/// How far the ground may be from where the plan puts something. The quilt is modelled cloth, its
/// hills are only roughly known here; everything else is built from the plan.
pub fn give(p: Vec3) -> f32 {
    let over_bed = p.x < BED.max.x + 4.0 && p.z > BED.min.z && p.z < BED.max.z + 4.0;
    let along = Vec3::new(1.0, 0.0, 1.0).normalize();
    let from_slide = (p - SLIDE[0]).with_y(0.0).reject_from(along).length();
    let on_slide = from_slide < 17.0 && p.z > SLIDE[0].z && p.z < SLIDE[4].z;
    if p.y > 1.0 && (over_bed || on_slide) {
        7.0
    } else {
        2.4
    }
}

/// Everything under the bed belongs to one zone.
pub fn under(p: Vec3) -> bool {
    p.x < BED.max.x - 4.0 && p.z > BED.min.z && p.z < BED.max.z && p.y < BED_CLEARANCE
}
