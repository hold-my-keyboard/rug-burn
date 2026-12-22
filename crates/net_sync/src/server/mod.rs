//! The authoritative side: listens for players, runs the lobby and the match, and tells everybody
//! what happened.
//!
//! The server is the same code in two places. `rug_burn_server` runs it alone. In the game it runs next to
//! the host's own car, which is driven like an offline one: the host has a seat but no connection.
//!
//! Nothing here decides a rule. Damage, scores and spawns belong to `core_sim`; this module feeds it
//! input, seats and settings, and copies what it produces onto the wire.

mod cues;
mod handshake;
mod input;
mod listen;
mod lobby;
mod mirror;
mod seats;
mod things;
mod world;

pub use handshake::Accepted;
pub(crate) use listen::close_at_once;
pub use listen::{Doors, ListenError, ServerSettings, start_server, stop_server};
pub use lobby::{Lobby, Member, Order, clean_name};

use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// The steps of the server outside of the simulation, in `PreUpdate` and in this order, after the
/// messages of this frame are in.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ServerSystems {
    Handshake,
    Lobby,
    Seats,
}

/// The steps that copy the simulation onto the wire, at the end of every tick.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Publish {
    /// Network entities appear and disappear with what they stand for.
    Presence,
    /// Their numbers follow.
    State,
}

pub struct ServerPlugin;

impl Plugin for ServerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ServerSettings>()
            .configure_sets(
                PreUpdate,
                (
                    ServerSystems::Handshake,
                    ServerSystems::Lobby,
                    ServerSystems::Seats,
                )
                    .chain()
                    .after(MessageSystems::Receive)
                    .run_if(serving),
            )
            .configure_sets(
                FixedPostUpdate,
                (Publish::Presence, Publish::State)
                    .chain()
                    .after(SimPostSet::Cleanup)
                    .run_if(serving),
            )
            .add_plugins((
                listen::plugin,
                handshake::plugin,
                lobby::plugin,
                seats::plugin,
                input::plugin,
                mirror::plugin,
                things::plugin,
                cues::plugin,
                world::plugin,
            ));
    }
}

/// Run condition: this app is listening for other players.
pub fn serving(lobby: Option<Res<Lobby>>) -> bool {
    lobby.is_some()
}
