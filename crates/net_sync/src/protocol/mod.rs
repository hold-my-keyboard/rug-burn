//! What both sides of the connection agree on: channels, messages, inputs and replicated
//! components. Server and clients add the same [`ProtocolPlugin`] right after the lightyear plugins.

pub mod car;
pub mod components;
pub mod cues;
pub mod input;
pub mod messages;
pub mod pose;
pub mod props;

use bevy::prelude::*;
use input::DriveCmd;
use lightyear::connection::client_of::ClientOf;
use lightyear::connection::direction::NetworkDirection;
use lightyear::prelude::client::Connected;
use lightyear::prelude::*;
use messages::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::time::Duration;

/// Netcode's own protocol id. It never changes: version checks happen inside [`Version`], where
/// a mismatch can be explained to the player.
pub const NETCODE_PROTOCOL_ID: u64 = 0x5243_5236_3400_0001;

/// Key that encrypts connection tokens. Anybody with the game can build a token, so this keeps
/// stray traffic out; it is not a password. Servers and clients can agree on another one with
/// `GAME_NET_KEY` (32 characters).
pub const DEFAULT_PRIVATE_KEY: [u8; 32] = *b"toy-cars-in-a-room-1-to-64-key-1";

/// The key from the environment, or the default.
pub fn private_key() -> [u8; 32] {
    std::env::var("GAME_NET_KEY")
        .ok()
        .and_then(|text| <[u8; 32]>::try_from(text.as_bytes()).ok())
        .unwrap_or(DEFAULT_PRIVATE_KEY)
}

/// Input packets repeat the last few ticks, so a lost packet costs nothing.
const INPUT_REDUNDANCY: u16 = 6;

fn to_server<M: Send + Sync + 'static + Serialize + DeserializeOwned>(app: &mut App) {
    app.register_message::<M>()
        .add_direction(NetworkDirection::ClientToServer);
    app.add_observer(listen::<M, ClientOf>);
}

fn to_client<M: Send + Sync + 'static + Serialize + DeserializeOwned>(app: &mut App) {
    app.register_message::<M>()
        .add_direction(NetworkDirection::ServerToClient);
    app.add_observer(listen::<M, Client>);
}

/// Lightyear adds a receiver when the first message of its kind arrives. Our systems ask for
/// several kinds at once, so all of them are there as soon as there is a connection.
fn listen<M: Send + Sync + 'static, Side: Component>(
    connected: On<Add<Connected>>,
    links: Query<(), With<Side>>,
    mut commands: Commands,
) {
    if links.contains(connected.entity) {
        commands
            .entity(connected.entity)
            .insert_if_new(MessageReceiver::<M>::default());
    }
}

pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        // Channels. Inputs bring their own.
        app.add_channel::<LobbyChannel>(ChannelSettings {
            mode: ChannelMode::OrderedReliable(ReliableSettings::default()),
            priority: 6.0,
            ..default()
        })
        .add_direction(NetworkDirection::Bidirectional);
        app.add_channel::<ReliableCueChannel>(ChannelSettings {
            mode: ChannelMode::UnorderedReliable(ReliableSettings::default()),
            priority: 3.0,
            ..default()
        })
        .add_direction(NetworkDirection::ServerToClient);
        app.add_channel::<FastChannel>(ChannelSettings {
            mode: ChannelMode::SequencedUnreliable,
            send_frequency: Duration::default(),
            priority: 1.0,
            retry_unsent_messages: false,
            ..default()
        })
        .add_direction(NetworkDirection::ServerToClient);

        // The order of these registrations is part of the protocol.
        to_server::<Version>(app);
        to_server::<Hello>(app);
        to_server::<LobbyCommand>(app);
        to_client::<Welcome>(app);
        to_client::<Reject>(app);
        to_client::<LobbyUpdate>(app);
        to_client::<Results>(app);
        to_client::<CueBatch>(app);
        to_client::<WorldDelta>(app);
        to_client::<Motions>(app);

        app.add_plugins(lightyear::input::native::prelude::InputPlugin::<DriveCmd> {
            config: lightyear::input::prelude::InputConfig::<DriveCmd> {
                // Shots are judged where the shooter saw the target.
                lag_compensation: true,
                packet_redundancy: INPUT_REDUNDANCY,
                ..default()
            },
        });

        components::register(app);
    }
}
