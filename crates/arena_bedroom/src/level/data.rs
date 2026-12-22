//! What the level adds on top of its static solids.

use asset_gen::prelude::*;
use asset_gen::toys::Toy;
use bevy::prelude::*;
use core_sim::arena::Volume;

/// One movable object of the room. Its `PropId` is its index in [`Level::props`](super::Level).
#[derive(Clone, Debug)]
pub struct PropDef {
    /// Which of [`Level::toys`](super::Level) it is. Equal things share meshes and shapes.
    pub toy: usize,
    /// Where it stands, and where it goes back to.
    pub home: Transform,
    /// What stands together comes back together.
    pub cluster: usize,
    pub rolls: Option<Rolls>,
}

/// Starts again and again from its home, like a marble on a run.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Rolls {
    /// Seconds from one start to the next, and how far into that it is when the match begins.
    pub every: f32,
    pub phase: f32,
    /// Speed it is given at the start.
    pub push: Vec3,
}

/// A thing of which there may be several in the room.
#[derive(Clone, Debug)]
pub struct ToyDef {
    pub name: &'static str,
    pub toy: Toy,
}

/// A box that acts on cars inside it.
#[derive(Clone, Copy, Debug)]
pub struct VolumeDef {
    pub name: &'static str,
    pub transform: Transform,
    pub volume: Volume,
}

/// How a part of the room moves by itself. The arena clock drives it, so it is the same everywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Swings about `axis` by `angle` radians to both sides, once every `period` seconds.
    Sway { axis: Vec3, angle: f32, period: f32 },
    /// Turns on and on, `speed` in radians per second.
    Spin { axis: Vec3, speed: f32 },
}

impl Motion {
    /// The turn away from the home position after this many seconds.
    pub fn turn(self, seconds: f32) -> Quat {
        match self {
            Self::Sway {
                axis,
                angle,
                period,
            } => {
                let swing = (seconds / period.max(0.1) * std::f32::consts::TAU).sin();
                Quat::from_axis_angle(axis, swing * angle)
            }
            Self::Spin { axis, speed } => {
                Quat::from_axis_angle(axis, (seconds * speed) % std::f32::consts::TAU)
            }
        }
    }
}

/// Something that moves, with what is mounted on it.
#[derive(Clone, Debug)]
pub struct MoverDef {
    pub name: &'static str,
    pub piece: Piece,
    /// Relative to what carries it, or to the room.
    pub home: Transform,
    pub motion: Motion,
    pub carries: Option<Box<MoverDef>>,
}
