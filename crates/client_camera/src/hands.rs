//! Drives the player's car: the pedals come from the hands, the aim from the view.

use crate::Sights;
use avian3d::prelude::{LinearVelocity, Position, Rotation};
use bevy::prelude::*;
use client_base::input::{Action, Controls, Grip, pedals, side_keys};
use client_base::prefs::{ControlPrefs, DrivePrefs};
use core_sim::prelude::*;
use leafwing_input_manager::prelude::*;

type Driven<'a> = (
    Entity,
    &'a Vehicle,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a mut DriveInput,
    &'a VehicleState,
);

/// The help along the tracks, and the car it belongs to.
#[derive(Default)]
struct Helped {
    car: Option<Entity>,
    lanes: LaneHelp,
}

/// Writes the player's wishes into the car every tick.
fn drive(
    controls: Query<&ActionState<Action>, With<Controls>>,
    grip: Res<Grip>,
    (prefs, help): (Res<ControlPrefs>, Res<DrivePrefs>),
    (state, arena): (Res<MatchState>, Res<ArenaInfo>),
    sights: Sights,
    mut vehicles: Query<Driven, With<LocalVehicle>>,
    piloted: Query<&Combatant, With<bot_ai::Autopilot>>,
    mut helped: Local<Helped>,
) {
    let Ok(actions) = controls.single() else {
        return;
    };
    for (entity, vehicle, position, rotation, velocity, mut input, state_of) in &mut vehicles {
        if piloted.iter().any(|c| c.slot == vehicle.slot) {
            continue;
        }
        let spec = vehicle.spec();
        let driving = state.phase == MatchPhase::Live && grip.is_held() && sights.on_own_car();
        let mut next = if driving {
            pedals(actions, &grip, prefs.dead_zone, spec.drive)
        } else {
            DriveInput::default()
        };
        let in_flight = state_of.leap.flying && state_of.grounded == 0;
        // Rollers go straight sideways with the handbrake and the steering. That stays as it is.
        let sidekey = actions.clamped_value(&Action::Strafe) != 0.0;
        if sidekey && !in_flight {
            side_keys(&mut next, spec.drive, state_of.speed);
        }
        if !driving || helped.car != Some(entity) {
            *helped = Helped {
                car: Some(entity),
                ..default()
            };
        }
        if driving {
            // Whoever pulls the handbrake or drives sideways has plans of their own.
            let free = next.handbrake || next.strafe != 0.0;
            let going = Going {
                at: position.0,
                forward: rotation.0 * Vec3::NEG_Z,
                velocity: velocity.0,
            };
            let strength = if free { 0.0 } else { help.lane_help };
            next.steer = helped
                .lanes
                .steer(&arena.lanes, &going, next.steer, strength, TICK);
        }
        if let (true, Some((yaw, pitch, steers))) = (driving, sights.heading()) {
            next.guide = true;
            (next.heading_yaw, next.heading_pitch) = (yaw, pitch);
            if in_flight {
                next.handbrake = !steers || grip.pressed(actions, Action::Handbrake);
            }
        }
        match sights.gun_direction(entity, vehicle.shell, position.0, rotation.0) {
            Some(direction) => next.look_along(direction),
            None => (next.aim_yaw, next.aim_pitch) = (input.aim_yaw, input.aim_pitch),
        }
        input.set_if_neq(next);
    }
}

pub fn plugin(app: &mut App) {
    app
        // Before the network layer packs the input of this tick, or it would be sent one tick late.
        .add_systems(
            FixedPreUpdate,
            drive
                .in_set(net_sync::LocalInputSystems::WriteClientInputs)
                .run_if(not(net_sync::replaying)),
        );
}
