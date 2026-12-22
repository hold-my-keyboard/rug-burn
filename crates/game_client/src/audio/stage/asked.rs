//! What the rest of the game can ask the stage for: sounds that go on and things that happen.

use super::super::ears::{NEAR, Place};
use bevy::prelude::*;
use core_sim::prelude::SlotId;
use sound_gen::bank::Sfx;
use sound_gen::live::{Controls, Patch, TextureId};
use sound_gen::mix::Group;

/// Names one continuous sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopKey {
    /// Something on a vehicle.
    Car(SlotId, CarSound),
    /// Something that belongs to an entity; the number tells several apart.
    Thing(Entity, u8),
    /// Part of the room.
    Room(RoomSound),
}

/// What in the bedroom makes a continuous sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomSound {
    /// The capture zone.
    Zone,
    /// The air of the place the player is in.
    Tone(TextureId),
    /// Outside the window.
    Garden,
    Mower,
    /// The alarm clock.
    Clock,
}

/// What on a vehicle makes a continuous sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CarSound {
    Engine,
    Tyres,
    Boost,
    /// Gatling barrels.
    Barrels,
    /// Rail coil charging.
    Coil,
    Torch,
    /// A turret turning.
    Turret,
    /// Forklift mast or grapple.
    Lift,
    /// The cable of the grapple.
    Winch,
    Fire,
    /// Steam from an overheated motor.
    Steam,
    /// Sparks while the electronics are out.
    Shorts,
    Shield,
    /// Too much power in the weapons.
    Overcharge,
    /// Loose parts.
    Rattle,
    /// A motor that is about to give up.
    Sputter,
    /// The body grinding along something.
    Scrape,
    /// The blade of a plow on the floor.
    Plow,
    /// Air rushing past the player.
    Wind,
    /// A missile is after the player.
    Warning,
}

/// A continuous sound as it should be in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub key: LoopKey,
    pub patch: Patch,
    pub controls: Controls,
    pub group: Group,
    pub place: Place,
    /// Loudness in dB on top of what the patch makes.
    pub level: f32,
    /// Distance up to which it keeps its full loudness.
    pub reach: f32,
    /// Higher wins when there are too many.
    pub priority: u8,
    /// Seconds to fade in, and to fade out when nobody asks for it any more.
    pub fade: f32,
    pub release: f32,
    /// How many dB quieter it gets after a few seconds: a car that burns is news, a car that goes on
    /// burning is not.
    pub settles: f32,
}

impl Hold {
    pub fn new(key: LoopKey, patch: Patch, controls: Controls, group: Group, place: Place) -> Self {
        Self {
            key,
            patch,
            controls,
            group,
            place,
            level: 0.0,
            reach: NEAR,
            priority: 3,
            fade: 0.08,
            release: 0.18,
            settles: 0.0,
        }
    }
}

/// Something that happened.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub sfx: Sfx,
    pub place: Place,
    /// Loudness in dB on top of the table.
    pub level: f32,
    pub pitch: f32,
    /// Seconds until it starts.
    pub delay: f32,
    /// A certain version instead of any.
    pub take: Option<usize>,
    /// The player did it, or it was done to them.
    pub mine: bool,
}

impl Shot {
    pub fn new(sfx: Sfx, place: Place) -> Self {
        Self {
            sfx,
            place,
            level: 0.0,
            pitch: 1.0,
            delay: 0.0,
            take: None,
            mine: place == Place::Own,
        }
    }

    /// Something that concerns the player although it happens somewhere in the room.
    pub fn mine(self, mine: bool) -> Self {
        Self { mine, ..self }
    }

    pub fn level(self, level: f32) -> Self {
        Self { level, ..self }
    }

    pub fn pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    pub fn delay(self, delay: f32) -> Self {
        Self { delay, ..self }
    }

    pub fn take(self, take: usize) -> Self {
        Self {
            take: Some(take),
            ..self
        }
    }
}
