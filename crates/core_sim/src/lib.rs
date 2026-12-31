//! The rules of Rug Burn.
//!
//! Vehicles, weapons, damage, pickups and match modes on top of Avian physics, stepped at 60 Hz.
//! Nothing in here draws, plays sound, reads a keyboard or talks to a network: the game client, the
//! dedicated server, the bots and the tests all run this same code.

pub mod arena;
mod bounce;
pub mod brand;
pub mod combat;
pub mod feel;
pub mod fx;
pub mod lanes;
pub mod layers;
pub mod loadout;
pub mod modes;
pub mod nav;
pub mod pickups;
pub mod rng;
pub mod schedule;
pub mod shells;
pub mod space;
pub mod stats;
pub mod surface;
pub mod units;
pub mod vehicle;

/// The types nearly every other crate needs.
pub mod prelude {
    pub use crate::CoreSimPlugin;
    pub use crate::arena::{
        ArenaClock, ArenaInfo, Destructible, PropId, PropKind, Volume, VolumeEffect,
    };
    pub use crate::combat::{
        DamageSource, DealDamage, GroundPatch, Health, PartId, Parts, PrimarySpec, PrimaryState,
        Projectile, ProjectileKind, SecondarySpec, SecondaryState, Sentry, Status,
    };
    pub use crate::feel::Feel;
    pub use crate::fx::{Announcement, FxCue, HitMaterial, ToolAct};
    pub use crate::lanes::{Going, Lane, LaneHelp};
    pub use crate::loadout::{
        Drivetrain, Loadout, PaintJob, PowerCore, PrimaryWeapon, SecondaryWeapon,
    };
    pub use crate::modes::{
        BotSkill, Combatant, EndMatch, GameMode, Ghost, JoinMatch, LeaveMatch, LocalPlayer,
        MatchConfig, MatchEntity, MatchPhase, MatchResults, MatchState, RespawnTimer, Score, Seat,
        SeatAssigned, SeatResult, StartMatch,
    };
    pub use crate::nav::{LinkKind, NavGraph, NavLink, NavNode, NavZone, NodeId};
    pub use crate::pickups::{Pickup, PickupKind};
    pub use crate::rng::SimRng;
    pub use crate::schedule::{SimActive, SimPostSet, SimRole, SimSet, is_authority, sim_active};
    pub use crate::shells::{DriveKind, Shell, ShellSpec, VehicleClass};
    pub use crate::space::Space;
    pub use crate::stats::VehicleStats;
    pub use crate::surface::GroundSurface;
    pub use crate::units::*;
    pub use crate::vehicle::{
        Cargo, DriveInput, Leap, LocalVehicle, Simulated, SlotId, Tool, Turret, Vehicle,
        VehicleState, WheelState, Wheels,
    };
}

use avian3d::prelude::*;
use bevy::prelude::*;

/// The whole simulation. Add Avian's `PhysicsPlugins` yourself: networked and offline apps set it up
/// differently.
pub struct CoreSimPlugin;

impl Plugin for CoreSimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(units::TICK_HZ))
            .insert_resource(Gravity(Vec3::NEG_Y * units::GRAVITY))
            .insert_resource(PhysicsLengthUnit(units::LENGTH_UNIT))
            .insert_resource(SubstepCount(4))
            .init_resource::<rng::SimRng>()
            .add_plugins((
                schedule::plugin,
                feel::plugin,
                vehicle::plugin,
                combat::plugin,
                pickups::plugin,
                arena::plugin,
                bounce::plugin,
                modes::plugin,
            ));
    }
}
