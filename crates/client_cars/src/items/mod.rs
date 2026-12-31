//! Things that stand around in a match without being a car: pickup pads with what lies on them, and
//! the sentry trailers that big rigs tow and leave behind.
//!
//! The simulation owns the [`Pickup`](core_sim::pickups::Pickup) and
//! [`Sentry`](core_sim::combat::Sentry) entities; this module hangs models on them and moves those.
//! It never writes to the simulation.

mod library;
mod pickups;
mod scrap;
mod sentry;
mod show;
mod tow;

use crate::vehicles::VehicleVisuals;
use avian3d::collider_tree::ColliderTrees;
use bevy::prelude::*;
use client_base::state::LoadPhase;

use library::ItemModels;
pub use library::progress;
pub use tow::Towed;

pub fn plugin(app: &mut App) {
    app.add_plugins(show::plugin)
        .init_resource::<ItemModels>()
        .add_systems(OnEnter(LoadPhase::Assets), library::request)
        .add_systems(
            Update,
            (
                library::collect,
                (pickups::dress, sentry::dress),
                pickups::settle.run_if(resource_exists::<ColliderTrees>),
                (pickups::animate, sentry::animate),
                scrap::scatter,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                tow::hitch,
                tow::pull.run_if(resource_exists::<ColliderTrees>),
            )
                .chain()
                .before(VehicleVisuals),
        );
}
