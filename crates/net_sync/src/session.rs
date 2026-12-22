//! What every networked app needs, whether it hosts, joins or serves: lightyear, the protocol, and
//! the answer to "what am I right now".

use crate::protocol::ProtocolPlugin;
use bevy::ecs::error::{FallbackErrorHandler, warn};
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// The role of this process in a networked game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum NetMode {
    /// No network: single player.
    #[default]
    Offline,
    /// Running the match for others and driving a car of its own.
    Host,
    /// Joined somebody else's match.
    Client,
    /// Only the server, no player at this computer.
    Dedicated,
}

/// Facts about the connection for overlays and tests.
#[derive(Resource, Clone, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct NetInfo {
    pub mode: NetMode,
    /// Round trip to the server.
    pub ping_ms: f32,
    /// How much the round trip varies.
    pub jitter_ms: f32,
    /// How often in the last second the car had to be put back because the server saw it elsewhere.
    pub rollbacks_per_second: f32,
    /// Ticks simulated again because of that, in the last second.
    pub replayed_ticks_per_second: f32,
    /// The largest correction of the last second, in units, before it is smoothed out.
    pub correction: f32,
    /// How far in the past everybody else is shown, in milliseconds.
    pub view_delay_ms: f32,
    /// Traffic of the last second, both counted at this computer.
    pub received_kbit: f32,
    pub sent_kbit: f32,
    /// People in the lobby or match, the host included.
    pub players: usize,
}

/// Run condition: the simulation repeats ticks that the player has already seen, because the server
/// corrected the car. Systems in the `Fixed` schedules that make a sound, spawn something or keep
/// state outside of components want `run_if(not(net_sync::replaying))`.
pub fn replaying(rollback: Option<Res<Rollback>>) -> bool {
    rollback.is_some()
}

/// Entities come and go at the server's command, so a command for one that is already gone is no
/// reason to crash while a network game is running. Offline the strict handler stays.
pub(crate) fn forgive_errors(world: &mut World) {
    world.insert_resource(FallbackErrorHandler(warn));
}

pub(crate) fn be_strict_again(world: &mut World) {
    world.remove_resource::<FallbackErrorHandler>();
}

/// Lightyear and the protocol.
pub(crate) struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        let tick_duration = std::time::Duration::from_secs_f64(1.0 / TICK_HZ);
        app.add_plugins((
            lightyear::prelude::client::ClientPlugins { tick_duration },
            lightyear::prelude::server::ServerPlugins { tick_duration },
        ));
        app.add_plugins((
            ProtocolPlugin,
            crate::traffic::plugin,
            crate::conditions::plugin,
        ))
        .insert_resource(ReplicationMetadata::new(crate::send_interval()))
        .init_resource::<NetInfo>()
        .register_type::<NetInfo>()
        .add_message::<JoinMatch>()
        .add_message::<SeatAssigned>()
        .add_message::<LeaveMatch>();
    }
}
