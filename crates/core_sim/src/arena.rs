//! What the simulation, the bots and the modes need to know about an arena.
//!
//! The arena crate fills in [`ArenaInfo`] and spawns the colliders and volumes; the systems that act
//! on volumes live here because client prediction needs them too.

use crate::lanes::Lane;
use crate::nav::NavGraph;
use crate::pickups::{Pickup, PickupKind};
use crate::schedule::SimSet;
use crate::vehicle::{Simulated, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Facts about the loaded arena.
#[derive(Resource, Clone, Debug, Default)]
pub struct ArenaInfo {
    pub name: &'static str,
    /// Inside of the room. Anything outside is wrecked and respawned.
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub spawns: Vec<SpawnPoint>,
    pub pickups: Vec<PickupPad>,
    /// Places the moving capture zone visits, in order.
    pub zones: Vec<ZoneSpot>,
    /// Race gates in driving order. The first one is the start and finish line.
    pub checkpoints: Vec<Checkpoint>,
    /// The middle of every track, ramp and bridge, for whoever wants to stay on it.
    pub lanes: Vec<Lane>,
    pub nav: NavGraph,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnPoint {
    pub position: Vec3,
    /// Heading in radians, 0 faces `-Z`.
    pub yaw: f32,
    /// Which team starts here in team modes; `None` is for everyone.
    pub team: Option<u8>,
    /// Race start grid position, 0 is pole.
    pub grid: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickupPad {
    pub position: Vec3,
    pub kind: PickupKind,
    /// `position` is the middle of the item itself, high above any ground.
    pub air: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneSpot {
    pub name: &'static str,
    pub position: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checkpoint {
    pub position: Vec3,
    /// Driving direction through the gate.
    pub forward: Vec3,
    pub half_width: f32,
}

/// A movable or breakable arena object. The number is the same on the server and every client, so
/// netcode can send "block 17 is here" without replicating an entity.
#[derive(
    Component,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize,
)]
#[reflect(Component)]
pub struct PropId(pub u16);

/// What a prop is, for sound, debris and bots.
#[derive(
    Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize,
)]
#[reflect(Component)]
pub enum PropKind {
    /// Wooden alphabet block.
    #[default]
    LetterBlock,
    /// Interlocking plastic brick.
    Brick,
    Marble,
    Pencil,
    Book,
    SodaCan,
    Domino,
    Cardboard,
    Ball,
}

/// A prop that can be shot or rammed apart.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Destructible {
    pub hit_points: f32,
}

/// Where a prop goes back to, and when.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct PropHome {
    pub position: Vec3,
    pub rotation: Quat,
    /// Seconds until a broken or lost prop returns. 0 = it is out there.
    pub returns_in: f32,
}

/// A new match begins: whatever was moved, broken or used up goes back to where it started, so that
/// the same seed plays the same match. Written by the match flow in [`SimSet::Flow`].
/// [`ArenaClock`], every [`Pickup`] and every prop with a [`PropHome`] are reset in the same tick; an
/// arena that keeps more state than that reads this message too.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct ResetArena;

/// A box that acts on vehicles inside it. The entity's transform places it; `half` is its size.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[require(Transform)]
pub struct Volume {
    pub half: Vec3,
    pub effect: VolumeEffect,
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub enum VolumeEffect {
    /// Pushes along the volume's `-Z` axis, in units/s². `sway` swings it left and right by this
    /// many radians every `period` seconds (the oscillating fan).
    Wind {
        strength: f32,
        sway: f32,
        period: f32,
    },
    /// Launches forward along the volume's `-Z` axis to at least this speed.
    Booster { speed: f32 },
    /// Thick air: slows everything (hanging jackets, dust bunnies). Units/s² per unit/s.
    Drag { amount: f32 },
}

/// Simulation time in seconds. Moving arena parts are functions of this, so they need no syncing.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct ArenaClock(pub f32);

fn act_on_vehicles(
    clock: Res<ArenaClock>,
    volumes: Query<(&Volume, &GlobalTransform)>,
    mut vehicles: Query<(Forces, &Vehicle, &ComputedMass), (With<Simulated>, With<VehicleState>)>,
) {
    for (mut forces, vehicle, mass) in &mut vehicles {
        let center = forces.position() + forces.rotation() * vehicle.spec().center_of_mass;
        for (volume, at) in &volumes {
            let (_, rotation, origin) = at.to_scale_rotation_translation();
            let local = rotation.inverse() * (center - origin);
            if !local.abs().cmple(volume.half).all() {
                continue;
            }
            let mass = mass.value();
            match volume.effect {
                VolumeEffect::Wind {
                    strength,
                    sway,
                    period,
                } => {
                    let swing = (clock.0 / period.max(0.1) * std::f32::consts::TAU).sin() * sway;
                    let direction = rotation * Quat::from_rotation_y(swing) * Vec3::NEG_Z;
                    let fade =
                        1.0 - ((local.z + volume.half.z) / (2.0 * volume.half.z)).clamp(0.0, 1.0);
                    // Light things catch more wind.
                    let sail = (60.0 / mass).clamp(0.25, 2.0);
                    forces.apply_force(
                        direction * strength * (0.4 + 0.6 * (1.0 - fade)) * mass * sail,
                    );
                }
                VolumeEffect::Booster { speed } => {
                    let direction = rotation * Vec3::NEG_Z;
                    let missing = speed - forces.linear_velocity().dot(direction);
                    if missing > 0.0 {
                        forces.apply_force(direction * missing * mass * 9.0);
                    }
                }
                VolumeEffect::Drag { amount } => {
                    let velocity = forces.linear_velocity();
                    forces.apply_force(-velocity * amount * mass);
                }
            }
        }
    }
}

fn tick_clock(mut clock: ResMut<ArenaClock>) {
    clock.0 += crate::units::TICK;
}

type HomeRow<'a> = (
    &'a mut PropHome,
    &'a mut Position,
    &'a mut Rotation,
    Option<&'a mut LinearVelocity>,
    Option<&'a mut AngularVelocity>,
);

/// Puts everything back for a new match. Runs in the middle of the match flow, see `modes`.
pub(crate) fn reset(
    mut requests: MessageReader<ResetArena>,
    mut clock: ResMut<ArenaClock>,
    mut pads: Query<&mut Pickup>,
    mut props: Query<HomeRow>,
) {
    if requests.read().last().is_none() {
        return;
    }
    clock.0 = 0.0;
    for mut pad in &mut pads {
        pad.cooldown = 0.0;
    }
    for (mut home, mut position, mut rotation, velocity, spin) in &mut props {
        position.0 = home.position;
        rotation.0 = home.rotation;
        if let Some(mut velocity) = velocity {
            velocity.0 = Vec3::ZERO;
        }
        if let Some(mut spin) = spin {
            spin.0 = Vec3::ZERO;
        }
        // A broken one comes back the way it always does, only at once.
        home.returns_in = home.returns_in.min(crate::units::TICK);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<ArenaInfo>()
        .init_resource::<ArenaClock>()
        .add_message::<ResetArena>()
        .register_type::<PropId>()
        .register_type::<PropKind>()
        .register_type::<Destructible>()
        .register_type::<Volume>()
        .add_systems(
            FixedUpdate,
            (tick_clock, act_on_vehicles)
                .chain()
                .in_set(SimSet::Hazards),
        );
}
