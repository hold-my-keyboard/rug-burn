//! Dust where nobody vacuums: headlights and lamps draw cones in it (`render_rt::volumetrics`).

use crate::ArenaEntity;
use crate::plan::{BED, BED_CLEARANCE, CLOSET};
use bevy::prelude::*;
use render_rt::prelude::DustVolume;

/// Times as much dust as in the rest of the room.
const UNDER_BED: f32 = 7.0;
const IN_CLOSET: f32 = 3.0;

pub fn spawn(mut commands: Commands) {
    let under_bed = BED.size().with_y(BED_CLEARANCE);
    for (name, middle, size, density) in [
        (
            "Dust under the bed",
            BED.center().with_y(BED_CLEARANCE / 2.0),
            under_bed,
            UNDER_BED,
        ),
        (
            "Dust in the closet",
            CLOSET.center(),
            CLOSET.size(),
            IN_CLOSET,
        ),
    ] {
        commands.spawn_scene(dust(name, middle, size, density));
    }
}

fn dust(name: &'static str, middle: Vec3, size: Vec3, density: f32) -> impl Scene {
    let volume = DustVolume {
        half_size: size / 2.0,
        density,
    };
    bsn! {
        Name(name)
        ArenaEntity
        volume
        Transform::from_translation(middle)
    }
}
