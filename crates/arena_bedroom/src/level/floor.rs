//! The floor: rug, and the net of places cars roam between furniture legs.

use super::Builder;
use super::bed;
use super::nav::Grid;
use super::world::StaticWorld;
use crate::plan::*;
use asset_gen::furniture::rug;
use bevy::prelude::*;
use core_sim::nav::NavZone as Z;

pub fn build(b: &mut Builder) {
    let piece = rug(RUG.size(), b.kit.detail);
    b.kit.place(piece, Transform::from_translation(RUG.base()));
}

fn zone(p: Vec3) -> Z {
    if bed::under(p) {
        Z::UnderBed
    } else if p.z > CLOSET.min.z {
        Z::Closet
    } else if RUG.contains(p.with_y(0.5)) {
        Z::Rug
    } else {
        Z::Floor
    }
}

/// Lays the grid of floor nodes and ties every way up to it. Needs all solids in place.
pub fn net(b: &mut Builder, world: &StaticWorld) {
    let step = 37.0;
    let min = Vec2::new(ROOM.min.x + 18.0, ROOM.min.z + 18.0);
    let cells = ((Vec2::new(ROOM.max.x, ROOM.max.z) - 18.0 - min) / step).floor();
    b.nav.grid(
        world,
        &Grid {
            prefix: "f",
            min,
            max: min + cells * step,
            step,
            level: 0.6,
            tolerance: 1.2,
        },
        zone,
    );
    for (name, reach) in std::mem::take(&mut b.floor_joints) {
        b.nav.attach(world, &name, "f", reach);
    }
    b.nav.forget_lonely("f");
}
