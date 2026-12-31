//! Turns the simulation's cues into effects.

use super::kit::Fx;
use super::{blasts, impacts, weapons, world};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Radius of the blast when a car goes up, in units.
const WRECK_BLAST: f32 = 9.0;
/// Contact impulse that a loader's tool looks like when it takes hold.
const TOOL_KNOCK: f32 = 850.0;

pub fn play(mut cues: MessageReader<FxCue>, cars: Query<(&Vehicle, &LinearVelocity)>, mut fx: Fx) {
    let velocity_of = |slot: SlotId| {
        cars.iter()
            .find(|(car, _)| car.slot == slot)
            .map_or(Vec3::ZERO, |(_, velocity)| velocity.0)
    };
    for cue in cues.read() {
        match *cue {
            FxCue::Fired {
                weapon,
                muzzle,
                direction,
                ..
            } => weapons::muzzle(&mut fx, weapon, muzzle, direction),
            FxCue::Tracer { weapon, from, to } => weapons::tracer(&mut fx, weapon, from, to),
            FxCue::Impact {
                weapon,
                point,
                normal,
                material,
            } => impacts::impact(&mut fx, weapon, point, normal, material),
            FxCue::Explosion { point, radius, .. } => blasts::explosion(&mut fx, point, radius),
            FxCue::EmpPulse { point, radius, .. } => blasts::emp_pulse(&mut fx, point, radius),
            FxCue::Wrecked { point, .. } => blasts::explosion(&mut fx, point, WRECK_BLAST),
            FxCue::Ram {
                b,
                point,
                normal,
                strength,
                ..
            } => world::ram(&mut fx, point, normal, strength, b.is_some()),
            FxCue::Crushed { point, .. } => world::crushed(&mut fx, point),
            FxCue::Spawned { point, .. } => world::spawned(&mut fx, point),
            FxCue::PutBack { from, point, .. } => {
                world::spawned(&mut fx, point);
                world::vanished(&mut fx, from);
            }
            FxCue::Landed { point, speed, .. } => world::landed(&mut fx, point, speed),
            FxCue::PickedUp { slot, kind, point } => {
                world::picked_up(&mut fx, kind, point, velocity_of(slot));
            }
            FxCue::PickupReady { kind, point } => world::pickup_ready(&mut fx, kind, point),
            FxCue::Boosted { slot, point } | FxCue::Trick { slot, point, .. } => {
                world::boosted(&mut fx, point, velocity_of(slot));
            }
            FxCue::TirePopped { point, .. } => world::tire_popped(&mut fx, point),
            FxCue::PropBroken {
                kind,
                point,
                direction,
            } => world::prop_broken(&mut fx, kind, point, direction),
            FxCue::PartLost {
                point, velocity, ..
            } => world::part_torn_off(&mut fx, point, velocity),
            FxCue::Ignited { point, .. } => world::ignited(&mut fx, point, 2.0),
            FxCue::PatchIgnited { point, radius } => world::ignited(&mut fx, point, radius),
            FxCue::PatchLaid {
                surface,
                point,
                radius,
            } => world::splash(&mut fx, surface, point, radius),
            FxCue::MineBeep { point } => world::mine_light(&mut fx, point, true),
            FxCue::MineArmed { point } => world::mine_light(&mut fx, point, false),
            FxCue::SentryDropped { point, .. } => world::landed(&mut fx, point, 16.0),
            // Fork and claw knock against what they take. The line of the claw is in `cable`.
            FxCue::Tool {
                act: ToolAct::Grab | ToolAct::Throw,
                point,
                ..
            } => world::ram(&mut fx, point, Vec3::Y, TOOL_KNOCK, false),
            // Things for the HUD, the announcer and the statistics.
            FxCue::Tool { .. }
            | FxCue::Hit { .. }
            | FxCue::Assist { .. }
            | FxCue::LockOn { .. }
            | FxCue::Announce(_) => {}
        }
    }
}
