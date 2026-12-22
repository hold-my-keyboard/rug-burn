//! Things worth driving over.

use crate::combat::{Health, Parts, SHIELD_PICKUP_SECONDS, SecondaryState, Status, repair_parts};
use crate::fx::FxCue;
use crate::modes::Ghost;
use crate::schedule::{SimSet, is_authority};
use crate::units::TICK;
use crate::vehicle::{Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// How close the body of a car has to come to the middle of a pad.
pub const PICKUP_RADIUS: f32 = 2.4;
/// Share of the hit points a wrench gives back, and of the magazine an ammo box.
pub const REPAIR_SHARE: f32 = 0.45;
pub const AMMO_SHARE: f32 = 0.5;
pub const OVERCHARGE_SECONDS: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum PickupKind {
    /// Wrench: hit points, every lost part, air in the tyres, and the fire goes out.
    #[default]
    Repair,
    /// Ammo for the tactical item.
    Ammo,
    /// Full boost tank and a cold engine.
    Boost,
    /// Ten seconds of extra damage.
    Overcharge,
    /// A few seconds in which nothing can hurt you.
    Shield,
}

/// A pickup pad. Stays where it is; only `cooldown` changes.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Pickup {
    pub kind: PickupKind,
    /// Index into [`ArenaInfo::pickups`](crate::arena::ArenaInfo::pickups).
    pub pad: u16,
    /// Seconds until it is back. 0 = there for the taking.
    pub cooldown: f32,
}

impl Pickup {
    pub fn respawn_seconds(kind: PickupKind) -> f32 {
        match kind {
            PickupKind::Repair => 22.0,
            PickupKind::Ammo => 16.0,
            PickupKind::Boost => 12.0,
            PickupKind::Overcharge => 55.0,
            PickupKind::Shield => 48.0,
        }
    }
}

type Collector<'a> = (
    &'a Vehicle,
    &'a Position,
    &'a Rotation,
    &'a mut Health,
    &'a mut Parts,
    &'a mut Status,
    &'a mut VehicleState,
    &'a mut SecondaryState,
);

/// Whether driving over this pad would do anything for a car. Bots ask this too.
pub fn is_useful(
    kind: PickupKind,
    health: &Health,
    parts: &Parts,
    status: &Status,
    item: &SecondaryState,
) -> bool {
    match kind {
        PickupKind::Repair => health.share() < 1.0 || parts.lost != 0 || status.popped != 0,
        PickupKind::Ammo => item.ammo < item.max_ammo,
        PickupKind::Boost | PickupKind::Overcharge | PickupKind::Shield => true,
    }
}

fn collect(
    mut pads: Query<(&mut Pickup, &GlobalTransform)>,
    mut vehicles: Query<Collector, Without<Ghost>>,
    mut fx: MessageWriter<FxCue>,
) {
    for (mut pad, at) in &mut pads {
        let center = at.translation();
        if pad.cooldown > 0.0 {
            pad.cooldown = (pad.cooldown - TICK).max(0.0);
            if pad.cooldown <= 0.0 {
                fx.write(FxCue::PickupReady {
                    kind: pad.kind,
                    point: center,
                });
            }
            continue;
        }
        for (vehicle, position, turn, mut health, mut parts, mut status, mut state, mut item) in
            &mut vehicles
        {
            // Long cars pick things up with their nose, not only with their middle.
            let half = vehicle.spec().size / 2.0;
            let middle = Vec3::Y * half.y;
            let local = turn.0.inverse() * (center - position.0) - middle;
            let gap = local - local.clamp(-half, half);
            if !health.alive()
                || gap.length() > PICKUP_RADIUS
                || !is_useful(pad.kind, &health, &parts, &status, &item)
            {
                continue;
            }
            match pad.kind {
                PickupKind::Repair => {
                    health.current = (health.current + health.max * REPAIR_SHARE).min(health.max);
                    repair_parts(&mut parts, &mut status);
                    status.burning = 0.0;
                }
                PickupKind::Ammo => {
                    let more = (f32::from(item.max_ammo) * AMMO_SHARE).ceil() as u8;
                    item.ammo = item.max_ammo.min(item.ammo + more);
                }
                PickupKind::Boost => {
                    state.boost = 1.0;
                    state.heat = 0.0;
                    state.overheated = false;
                }
                PickupKind::Overcharge => status.overcharge = OVERCHARGE_SECONDS,
                PickupKind::Shield => {
                    status.shielded = status.shielded.max(SHIELD_PICKUP_SECONDS);
                    status.star = true;
                }
            }
            pad.cooldown = Pickup::respawn_seconds(pad.kind);
            fx.write(FxCue::PickedUp {
                slot: vehicle.slot,
                kind: pad.kind,
                point: center,
            });
            break;
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<Pickup>().add_systems(
        FixedUpdate,
        collect.in_set(SimSet::Hazards).run_if(is_authority),
    );
}
