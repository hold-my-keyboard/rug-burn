//! Messages that are not entity replication: joining, the lobby, effects and prop updates.

use super::car::NetMotion;
use core_sim::prelude::{MatchConfig, MatchResults, Shell, SlotId};
use serde::{Deserialize, Serialize};

/// Everything that is sent over the network changes with this number. Peers with another number
/// are turned away with a readable reason.
pub const PROTOCOL_VERSION: u32 = 4;

/// Longest name a player can have, in characters.
pub const MAX_NAME_CHARS: usize = 20;

/// Lobby traffic and anything else that must arrive, in order.
pub struct LobbyChannel;

/// Effects that matter (wrecks, lost parts, announcements): they must arrive.
pub struct ReliableCueChannel;

/// Effects and prop updates that are worthless a moment later: the newest wins, losses are fine.
pub struct FastChannel;

/// The first thing a client sends. Its shape never changes, so every version can read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version(pub u32);

/// The second message: who is knocking, and with what car.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub name: String,
    /// [`Loadout::encode`](core_sim::prelude::Loadout::encode).
    pub loadout: Vec<u8>,
    /// The [`Welcome::ticket`] of the last visit to this server, if there was one.
    pub ticket: Option<u64>,
}

/// What a player in the lobby may ask for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LobbyCommand {
    SetLoadout(Vec<u8>),
    SetReady(bool),
    /// Leader only: change the rules of the next match.
    SetConfig(MatchConfig),
    /// Leader only.
    Start(MatchConfig),
    /// Leader only: leave the results screen.
    BackToLobby,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RejectReason {
    VersionMismatch {
        server: u32,
    },
    ServerFull,
    /// Too many messages, or messages nobody can read.
    Misbehaving,
    /// The host has closed the server.
    Closing,
}

impl RejectReason {
    pub fn text(&self) -> String {
        match self {
            Self::VersionMismatch { server } => format!(
                "This server runs network version {server}, this game runs {PROTOCOL_VERSION}. Update the game."
            ),
            Self::ServerFull => "The server is full.".into(),
            Self::Misbehaving => "The server could not make sense of this connection.".into(),
            Self::Closing => "The host has left the game.".into(),
        }
    }
}

/// Sent to the player who just got in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    /// The player's number in [`LobbyPlayerInfo::peer`].
    pub peer: u8,
    pub server_name: String,
    /// Only this player knows it. Whoever shows it later in the same match, after a broken line for
    /// example, gets their seat back with its car and score.
    pub ticket: u64,
}

/// Why a client was refused or removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reject(pub RejectReason);

/// Where the server is in its cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerPhase {
    #[default]
    Lobby,
    Match,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LobbyPlayerInfo {
    pub peer: u8,
    pub name: String,
    pub shell: Shell,
    pub ready: bool,
    /// May change the rules and start.
    pub leader: bool,
    /// The seat this player drives in the running match.
    pub slot: Option<SlotId>,
}

/// The whole lobby, sent to everybody whenever something in it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LobbyUpdate {
    pub phase: ServerPhase,
    pub config: MatchConfig,
    pub players: Vec<LobbyPlayerInfo>,
}

/// The end of the match, for the results screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Results(pub MatchResults);

/// The effects of one tick, in the format of [`cues`](super::cues).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CueBatch {
    /// When they happened, on the clock of the server.
    pub tick: u32,
    pub bytes: Vec<u8>,
}

/// Motor and wheels of the cars somebody watches. Sent often; the next one makes up for a lost one,
/// so it is not worth a place among the components, which are repeated until they have arrived.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motions {
    /// The tick of the server that this was true at.
    pub tick: u32,
    pub cars: Vec<(SlotId, NetMotion)>,
}

/// Loose things that moved and pickup pads that changed, in the format of [`props`](super::props).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldDelta {
    pub bytes: Vec<u8>,
}
