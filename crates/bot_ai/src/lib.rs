//! Drivers without a human behind the wheel.
//!
//! Bots only read the world and write [`DriveInput`](core_sim::prelude::DriveInput), exactly like a
//! player. Every tick runs through the same stations:
//!
//! 1. [`field`]: one snapshot of cars, shots, puddles and pickups, shared by all bots.
//! 2. [`senses`]: what this bot has noticed of it, and how late.
//! 3. [`mind`]: weighs its options with [`utility`] scores a few times per second.
//! 4. [`roads`] and [`route`]: the way there, over ramps, jumps, drops and boosters.
//! 5. [`pilot`]: pedals and steering, around whatever is in the way.
//! 6. [`guns`]: where to aim, when to shoot, when to use the tactical item.
//!
//! [`skill`] and [`temper`] make them different from each other.

pub mod field;
pub mod guns;
pub mod mind;
pub mod pilot;
pub mod roads;
pub mod route;
pub mod senses;
pub mod skill;
pub mod temper;
pub mod utility;

pub use mind::{Brain, Goal, Mood};

use bevy::prelude::*;
use core_sim::prelude::*;

/// Everything bots do in a tick, inside [`SimSet::Input`].
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BotSet;

pub struct BotPlugin;

impl Plugin for BotPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<field::Field>()
            .init_resource::<roads::RoadMap>()
            .register_type::<Autopilot>()
            .register_type::<Mood>()
            .add_systems(
                FixedUpdate,
                (
                    (mind::assign, roads::survey, field::observe),
                    mind::think,
                    mind::act,
                )
                    .chain()
                    .in_set(BotSet)
                    .in_set(SimSet::Input)
                    // On a network client only an autopilot has something to do.
                    .run_if(is_authority.or_else(any_with_component::<Autopilot>)),
            );
    }
}

/// Makes a vehicle drive itself even though its seat belongs to a human: demo mode and play tests.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct Autopilot(pub BotSkill);
