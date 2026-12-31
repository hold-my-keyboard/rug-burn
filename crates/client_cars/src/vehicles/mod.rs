//! What vehicles look like.
//!
//! Put a [`VehicleModel`] on any entity with a [`Transform`]: a simulated vehicle, or a display model
//! in the garage or menu. This module spawns the meshes as children, rebuilds them when the loadout
//! changes, and moves them with whatever simulation state the entity has. See
//! `docs/notes/assembly.md`.

mod animate;
mod assets;
mod bake;
mod boxes;
mod damage;
mod dents;
mod gear;
mod lamps;
mod model;
mod motor;
mod own_light;
mod pose;
mod replay;
mod rig;
mod role;
mod shield;
mod spring;
mod suspension;
mod wreck;

pub use animate::barrel_pitch;
pub use assets::VehicleAssets;
pub use damage::{LostPart, SmokeEmitter};
pub use lamps::{Headlights, OwnHeadlights};
pub use motor::Motor;
pub use rig::{PartOffsets, Rig};
pub use spring::visible_rate;
pub use suspension::headroom;
pub use wreck::Wreck;

#[cfg(test)]
mod tests;

use avian3d::collider_tree::ColliderTrees;
use bevy::prelude::*;
use client_base::state::{LoadPhase, WARM_UP_SPOT, WarmUpEntity};
use core_sim::prelude::*;
use render_rt::prelude::KeepSharp;

/// Shows the vehicle a [`Loadout`] describes. Put it on any entity with a [`Transform`]: a simulated
/// vehicle, or a display model in the garage or menu.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, Visibility)]
pub struct VehicleModel(pub Loadout);

/// Root of a vehicle's meshes, a child of the entity with the [`VehicleModel`].
#[derive(Component, Clone, Copy, Debug)]
pub struct VehicleVisual;

/// The systems that show vehicles, in `Update`. Order after it to read where parts are.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VehicleVisuals;

/// Vehicles of the match show their loadout, and the lens keeps them readable.
fn show_simulated(
    mut commands: Commands,
    vehicles: Query<(Entity, &Loadout, Option<&VehicleModel>), With<Vehicle>>,
) {
    for (entity, loadout, model) in &vehicles {
        if model.is_none_or(|m| m.0 != *loadout) {
            commands.entity(entity).insert((
                VehicleModel(loadout.clone()),
                KeepSharp {
                    radius: loadout.shell.spec().size.length() / 2.0,
                },
            ));
        }
    }
}

/// The loading screen draws every shell once. Here is what else can happen to a car, so that nothing
/// about it is drawn for the first time in the middle of a match: lamps, both shields and a wreck.
fn warm_up(mut commands: Commands) {
    let shielded = |star| Status {
        shielded: 60.0,
        star,
        ..default()
    };
    let car = |shell, x: f32| {
        (
            WarmUpEntity,
            VehicleModel(Loadout::stock(shell)),
            Headlights::On,
            Transform::from_translation(WARM_UP_SPOT + Vec3::new(x, 6.0, 0.0)),
        )
    };
    commands.spawn((car(Shell::Brickhouse, -8.0), shielded(false)));
    commands.spawn((car(Shell::Dustmite, 0.0), shielded(true)));
    commands.spawn((car(Shell::BigGulch, 8.0), Wreck::on_show()));
}

pub fn plugin(app: &mut App) {
    app.add_message::<LostPart>()
        .init_resource::<OwnHeadlights>()
        .init_resource::<wreck::LastSeen>()
        .add_plugins((assets::plugin, replay::plugin))
        .add_systems(Startup, shield::make_cage)
        .add_systems(OnEnter(LoadPhase::WarmUp), warm_up)
        .add_systems(FixedPostUpdate, pose::capture.after(SimPostSet::Cleanup))
        .add_systems(
            Update,
            (
                motor::turn,
                show_simulated,
                wreck::rise,
                rig::build_rigs,
                pose::observe,
                // Before the part is taken off, so that it flies from where it was.
                (damage::shed, damage::throw_parts),
                damage::wear,
                damage::smoke,
                animate::animate,
                animate::run_belts,
                lamps::switch,
                lamps::sense_dark.run_if(resource_exists::<ColliderTrees>),
                lamps::shine,
                shield::guard,
                (wreck::remember, wreck::decay),
            )
                .chain()
                .in_set(VehicleVisuals),
        );
    app.add_systems(Update, own_light::light_own);
}
