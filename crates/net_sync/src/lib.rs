//! Playing with other people: an authoritative server, prediction for your own car, interpolation
//! for everyone else, and a lobby.
//!
//! * The **game** adds [`NetPlugin`] and talks to it with [`NetCommand`] messages and the
//!   [`NetStatus`] resource. Offline play never notices it is there.
//! * The **dedicated server** (`rug_burn_server`) adds [`DedicatedServerPlugin`] to an app without a
//!   window or a graphics card.
//! * A **host** runs the same server code inside the game; the host's own car is driven like an
//!   offline one, and only the other players are remote.
//!
//! In a match that somebody else runs, the world of a client holds the same components, resources
//! and [`FxCue`]s as an offline one: `Vehicle`, `Wheels`, `Health`, `Combatant`, `MatchState` and so
//! on. Code that draws, sounds or shows numbers does not have to know which it is.
//!
//! Everything networked is built on `lightyear`. How the pieces fit is described in
//! `docs/notes/net.md`.

pub mod client;
mod commands;
mod conditions;
pub mod protocol;
pub mod server;
mod session;
pub mod traffic;
pub mod wire;

use bevy::prelude::*;
use core_sim::prelude::*;
use std::time::Duration;

pub use conditions::NetConditions;
pub use protocol::messages::{MAX_NAME_CHARS, PROTOCOL_VERSION};
pub use session::{NetInfo, NetMode, replaying};

/// UDP port the game listens on by default.
pub const DEFAULT_PORT: u16 = 6464;

/// Replication updates per second: the pose of every car goes out this often.
pub const SEND_HZ: f64 = 30.0;

/// Belongs into the log filter of every program with a network in it. Lightyear calls an input that comes
/// too late an error and writes down everything it knows about it; on a bad line that is everyday life.
/// `rug_burn_server --report` counts them instead.
pub const LOG_FILTER: &str = "lightyear_debug=off";

/// The system sets of the driver's input. A system that writes the local car's [`DriveInput`] in
/// `FixedPreUpdate`, in [`LocalInputSystems::WriteClientInputs`], reaches the server one tick sooner
/// than one that does it in `FixedUpdate`. Offline there is no difference.
pub use lightyear::input::prelude::client::InputSystems as LocalInputSystems;

/// What the user interface asks the network layer to do.
#[derive(Message, Clone, Debug)]
pub enum NetCommand {
    /// Run a server inside this app and join it.
    Host {
        port: u16,
    },
    /// `host` or `host:port`.
    Join {
        address: String,
    },
    /// Out of the lobby or match, and close the server if this app runs it. Ends the match.
    Leave,
    /// Tell the lobby which build this player drives. Remembered while offline.
    SetLoadout(Box<Loadout>),
    SetReady(bool),
    /// Host only.
    Start(MatchConfig),
    /// Host only: change the rules shown to everybody in the lobby.
    SetConfig(MatchConfig),
    /// Host only: after the results, everybody goes back to the lobby.
    BackToLobby,
    /// The name other players see. Takes effect the next time this player joins or hosts.
    SetName(String),
}

/// What the network layer reports back.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum NetStatus {
    #[default]
    Offline,
    /// Knocking. Also after a line broke in the middle of a match: the game then tries to get back in
    /// before it gives up.
    Connecting { address: String },
    Lobby {
        /// This player may start the match and change the rules.
        is_host: bool,
        config: MatchConfig,
        players: Vec<LobbyPlayer>,
    },
    /// From the countdown until somebody presses "back to the lobby" after the results.
    InMatch {
        ping_ms: f32,
        /// Rollbacks per second, for the telemetry overlay. More in [`NetInfo`].
        rollbacks: f32,
    },
    /// Why the connection ended or never came to be, in words for the player.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LobbyPlayer {
    pub name: String,
    pub shell: Shell,
    pub ready: bool,
    pub is_you: bool,
}

/// The client side, and the built-in server for hosting. Add it after Avian, `CoreSimPlugin` and
/// `BotPlugin`.
pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetStatus>()
            .add_message::<NetCommand>()
            .add_plugins((
                session::SessionPlugin,
                server::ServerPlugin,
                client::ClientPlugin,
                commands::plugin,
            ));
    }
}

/// The server of a dedicated machine: no window, no graphics card, no local player.
pub struct DedicatedServerPlugin {
    pub settings: server::ServerSettings,
}

impl Plugin for DedicatedServerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.settings.clone())
            .add_plugins((session::SessionPlugin, server::ServerPlugin))
            .insert_resource(NetInfo {
                mode: NetMode::Dedicated,
                ..default()
            });
        session::forgive_errors(app.world_mut());
    }
}

/// The length of one replication interval.
pub fn send_interval() -> Duration {
    Duration::from_secs_f64(1.0 / SEND_HZ)
}
