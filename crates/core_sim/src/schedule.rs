//! When things happen inside one 60 Hz tick.
//!
//! `FixedUpdate` runs [`SimSet`] in order, Avian steps the physics in `FixedPostUpdate`, and
//! [`SimPostSet`] reacts to the result.

use avian3d::prelude::PhysicsSystems;
use bevy::prelude::*;

/// Gameplay before the physics step, in this order.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimSet {
    /// Match flow: countdowns, respawns, spawning vehicles.
    Flow,
    /// Players, the network and bots write [`DriveInput`](crate::vehicle::DriveInput).
    Input,
    /// Status effects, heat, boost and cooldowns tick.
    Status,
    /// Vehicle controllers turn input into forces.
    Control,
    /// Weapons fire.
    Weapons,
    /// Projectiles move and hit.
    Projectiles,
    /// Moving arena parts, wind, sticky puddles, boosters.
    Hazards,
}

/// Reactions after the physics step, in this order.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimPostSet {
    /// Collisions become ramming, crush and knockback.
    Impacts,
    /// [`DealDamage`](crate::combat::DealDamage) messages lower health and part integrity.
    Damage,
    /// Wrecks, kill credit, dropped parts.
    Death,
    /// Mode rules and scores.
    Scoring,
    /// Expired entities are removed.
    Cleanup,
}

/// Which copy of the simulation this app runs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub enum SimRole {
    /// Offline play and the server: this app decides everything.
    #[default]
    Authority,
    /// A network client: predicts its own vehicle and shows what the server says about the rest.
    Client,
}

/// Run condition: this app decides damage, scores, spawns and bots.
pub fn is_authority(role: Res<SimRole>) -> bool {
    *role == SimRole::Authority
}

/// Set to `false` to freeze gameplay (menus, garage). Physics is paused with it.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub struct SimActive(pub bool);

impl Default for SimActive {
    fn default() -> Self {
        Self(true)
    }
}

/// Run condition: the match is not frozen.
pub fn sim_active(active: Res<SimActive>) -> bool {
    active.0
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<SimRole>()
        .init_resource::<SimActive>()
        .configure_sets(
            FixedUpdate,
            (
                SimSet::Flow,
                SimSet::Input,
                SimSet::Status,
                SimSet::Control,
                SimSet::Weapons,
                SimSet::Projectiles,
                SimSet::Hazards,
            )
                .chain()
                .run_if(sim_active),
        )
        .configure_sets(
            FixedPostUpdate,
            (
                SimPostSet::Impacts,
                SimPostSet::Damage,
                SimPostSet::Death,
                SimPostSet::Scoring,
                SimPostSet::Cleanup,
            )
                .chain()
                .after(PhysicsSystems::Last)
                .run_if(sim_active),
        );
}
