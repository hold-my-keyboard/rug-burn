//! What the place around the player does to sound: the bedroom rings, the space under the bed booms,
//! a closet full of clothes swallows everything.
//!
//! A few rays per frame feel for the walls. How far they get says how big the place is, what they
//! hit says how much of the sound comes back.

use super::ears::{Ears, Place};
use super::stage::{Hold, LoopKey, RoomSound, Stage};
use arena_bedroom::plan;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;
use sound_gen::dsp::{inverse_lerp, lerp};
use sound_gen::live::{Controls, Patch, TextureControls, TextureId};
use sound_gen::mix::{Command, Group, ReverbParams};

/// Up, down, eight along the floor, four towards the edges of the ceiling.
const DIRECTIONS: [Vec3; 14] = {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    [
        Vec3::Y,
        Vec3::X,
        Vec3::new(D, D, 0.0),
        Vec3::Z,
        Vec3::new(D, 0.0, D),
        Vec3::new(0.0, D, D),
        Vec3::NEG_X,
        Vec3::new(-D, 0.0, D),
        Vec3::new(-D, D, 0.0),
        Vec3::NEG_Z,
        Vec3::new(-D, 0.0, -D),
        Vec3::new(0.0, D, -D),
        Vec3::new(D, 0.0, -D),
        Vec3::NEG_Y,
    ]
};
const RAYS_PER_FRAME: usize = 2;
const FARTHEST: f32 = 300.0;
/// Average distance to the walls in a drawer and in the open bedroom.
const SPAN: (f32, f32) = (9.0, 130.0);
/// How soft something is that says nothing about itself: painted wood and plaster.
const PLAIN: f32 = 0.12;
/// Change in any number that is worth telling the mixer about.
const WORTH_IT: f32 = 0.015;

/// What the rays found lately.
#[derive(Resource)]
pub struct Walls {
    /// Distance, and how much of the sound stays in the wall, 0..1.
    felt: [(f32, f32); DIRECTIONS.len()],
    next: usize,
    known: bool,
    told: Option<ReverbParams>,
}

impl Default for Walls {
    fn default() -> Self {
        Self {
            felt: [(FARTHEST, PLAIN); DIRECTIONS.len()],
            next: 0,
            known: false,
            told: None,
        }
    }
}

impl Walls {
    /// 0 = a drawer, 1 = the open bedroom.
    pub fn size(&self) -> f32 {
        let logs: f32 = self.felt.iter().map(|(d, _)| d.max(1.0).ln()).sum();
        let mean = logs / self.felt.len() as f32;
        inverse_lerp(SPAN.0.ln(), SPAN.1.ln(), mean)
    }

    /// 0 = everything comes back, 1 = nothing. Near walls count more.
    fn softness(&self) -> f32 {
        let (mut sum, mut weights) = (0.0, 0.0);
        for (distance, soft) in self.felt {
            let weight = 1.0 / (distance + 25.0);
            sum += soft * weight;
            weights += weight;
        }
        sum / weights
    }

    fn reverb(&self) -> ReverbParams {
        let (size, soft) = (self.size(), self.softness());
        ReverbParams {
            // Walls close by answer louder.
            wet: lerp(1.5, 1.0, size) * lerp(1.0, 0.35, soft),
            decay: lerp(0.14, 1.15, size.powf(1.4)) * lerp(1.15, 0.45, soft),
            damping: lerp(0.28, 0.9, soft),
            size,
            pre_delay: lerp(0.001, 0.040, size),
        }
    }
}

/// How much of the sound a surface keeps.
fn softness(surface: GroundSurface) -> f32 {
    match surface {
        GroundSurface::Fabric => 1.0,
        GroundSurface::Carpet => 0.85,
        GroundSurface::Rubber => 0.6,
        GroundSurface::Paper | GroundSurface::Cardboard => 0.45,
        GroundSurface::Soda | GroundSurface::Oil | GroundSurface::Glue => 0.3,
        GroundSurface::Hardwood
        | GroundSurface::PlasticTrack
        | GroundSurface::Metal
        | GroundSurface::HardPlastic
        | GroundSurface::Glass => PLAIN,
    }
}

/// Feels for the walls and tells the mixer when the place has changed.
pub fn feel(
    ears: Res<Ears>,
    space: SpatialQuery,
    surfaces: Query<&GroundSurface>,
    mut walls: ResMut<Walls>,
    stage: Res<Stage>,
) {
    let filter = sight_filter();
    let count = if walls.known && !ears.jumped {
        RAYS_PER_FRAME
    } else {
        DIRECTIONS.len()
    };
    for _ in 0..count {
        let at = walls.next;
        walls.next = (at + 1) % DIRECTIONS.len();
        let Ok(direction) = Dir3::new(DIRECTIONS[at]) else {
            continue;
        };
        let hit = space.cast_ray(ears.point, direction, FARTHEST, true, &filter);
        walls.felt[at] = hit.map_or((FARTHEST, PLAIN), |hit| {
            let soft = surfaces.get(hit.entity).map_or(PLAIN, |s| softness(*s));
            (hit.distance, soft)
        });
    }
    walls.known = true;
    let now = walls.reverb();
    let new = walls.told.is_none_or(|old| {
        (old.wet - now.wet).abs()
            + (old.decay - now.decay).abs()
            + (old.size - now.size).abs()
            + (old.damping - now.damping).abs()
            > WORTH_IT
    });
    if new {
        walls.told = Some(now);
        stage.tell(Command::Reverb(now));
    }
}

/// A part of the bedroom with air of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Open,
    UnderBed,
    Drawer,
    Closet,
}

impl Spot {
    /// `size` tells the inside of a drawer from the floor in front of it, see [`Walls::size`].
    pub fn at(point: Vec3, size: f32) -> Self {
        let mut drawers = plan::DRESSER;
        drawers.min.x -= 34.0;
        if plan::CLOSET.contains(point) {
            Self::Closet
        } else if plan::BED.contains(point.with_y(1.0)) && point.y < plan::BED_CLEARANCE + 4.0 {
            Self::UnderBed
        } else if drawers.contains(point) && size < 0.4 {
            Self::Drawer
        } else {
            Self::Open
        }
    }

    fn tone(self) -> TextureId {
        match self {
            Self::Open => TextureId::RoomTone,
            Self::UnderBed => TextureId::UnderBedTone,
            Self::Drawer => TextureId::DrawerTone,
            Self::Closet => TextureId::ClosetTone,
        }
    }
}

/// The air of the place the player is in.
pub fn tone(ears: Res<Ears>, walls: Res<Walls>, mut stage: ResMut<Stage>) {
    let spot = Spot::at(ears.point, walls.size());
    let mut hold = Hold::new(
        LoopKey::Room(RoomSound::Tone(spot.tone())),
        Patch::Texture(spot.tone()),
        Controls::Texture(TextureControls {
            intensity: 1.0,
            pitch: 1.0,
        }),
        Group::Ambience,
        Place::Flat,
    );
    hold.priority = 2;
    hold.fade = 0.8;
    stage.hold(hold);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walls(distance: f32, soft: f32) -> Walls {
        Walls {
            felt: [(distance, soft); DIRECTIONS.len()],
            ..Default::default()
        }
    }

    #[test]
    fn a_drawer_is_small_and_short_and_the_room_large_and_long() {
        let drawer = walls(12.0, PLAIN).reverb();
        let room = walls(160.0, PLAIN).reverb();
        assert!(drawer.size < 0.2 && room.size > 0.9);
        assert!(drawer.decay < 0.3 && room.decay > 0.8);
    }

    #[test]
    fn clothes_swallow_the_echo() {
        let hall = walls(50.0, PLAIN).reverb();
        let closet = walls(50.0, 1.0).reverb();
        assert!(closet.wet < 0.5 * hall.wet);
        assert!(closet.decay < 0.6 * hall.decay);
        assert!(closet.damping > hall.damping);
    }

    #[test]
    fn places_are_told_apart() {
        let spot = |x, y, z, size| Spot::at(Vec3::new(x, y, z), size);
        assert_eq!(spot(-180.0, 4.0, 0.0, 0.5), Spot::UnderBed);
        assert_eq!(spot(-180.0, 60.0, 0.0, 0.9), Spot::Open);
        assert_eq!(spot(130.0, 4.0, 240.0, 0.5), Spot::Closet);
        assert_eq!(spot(200.0, 30.0, -30.0, 0.2), Spot::Drawer);
        assert_eq!(spot(170.0, 30.0, -30.0, 0.9), Spot::Open);
    }
}
