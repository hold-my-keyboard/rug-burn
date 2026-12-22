//! From "somebody opened a connection" to "a player is in the lobby".
//!
//! A new connection may only introduce itself. It hears nothing about the match until it has sent
//! the right version and a name, because only then it gets the component that makes the world flow to
//! it. Everything a client sends is counted, and whoever sends too much is shown the door.

use super::ServerSystems;
use super::lobby::Lobby;
use crate::protocol::messages::*;
use crate::traffic::Traffic;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::connection::client_of::ClientOf;
use lightyear::prelude::client::{Connected, Disconnect, Disconnected};
use lightyear::prelude::*;

/// Seconds a new connection has to introduce itself.
const PATIENCE: f32 = 5.0;
/// Seconds between telling somebody why they have to leave and closing the connection.
const GOODBYE: f32 = 0.6;
/// Lobby messages somebody may send per second, on average and in one burst. Clicking through the
/// garage as fast as a person can stays far below.
const MESSAGES_PER_SECOND: f32 = 8.0;
const BURST: f32 = 40.0;
/// Bytes a client may send per second. The input of a car takes about two kilobytes.
const BYTES_PER_SECOND: f32 = 48_000.0;

/// A connection that has not introduced itself yet.
#[derive(Component, Default)]
struct Greeting {
    age: f32,
    version_ok: bool,
}

/// A connection that belongs to a player in the lobby.
#[derive(Component, Clone, Copy, Debug)]
pub struct Accepted {
    /// Their number in [`Lobby::members`].
    pub peer: u8,
}

/// Room for more messages; see [`MESSAGES_PER_SECOND`].
#[derive(Component)]
struct Allowance {
    messages: f32,
    bytes: f32,
    /// What of [`Traffic::received`] has been charged already.
    counted: u64,
}

/// Has been told to go.
#[derive(Component)]
struct Leaving(f32);

fn on_connected(
    trigger: On<Add<Connected>>,
    links: Query<(), With<ClientOf>>,
    mut commands: Commands,
) {
    if links.contains(trigger.entity) {
        commands.entity(trigger.entity).insert((
            Greeting::default(),
            Allowance {
                messages: BURST,
                bytes: BYTES_PER_SECOND,
                counted: 0,
            },
        ));
    }
}

fn turn_away(
    commands: &mut Commands,
    link: Entity,
    sender: &mut MessageSender<Reject>,
    reason: RejectReason,
) {
    info!("turning {link} away: {}", reason.text());
    sender.send::<LobbyChannel>(Reject(reason));
    commands
        .entity(link)
        .remove::<(Greeting, Accepted, ReplicationSender)>()
        .insert(Leaving(GOODBYE));
}

type Newcomer<'a> = (
    Entity,
    &'a RemoteId,
    &'a mut Greeting,
    &'a mut MessageReceiver<Version>,
    &'a mut MessageReceiver<Hello>,
    &'a mut MessageSender<Reject>,
    &'a mut MessageSender<Welcome>,
);

fn greet(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut lobby: ResMut<Lobby>,
    mut newcomers: Query<Newcomer>,
) {
    for (link, id, mut greeting, mut versions, mut hellos, mut reject, mut welcome) in
        &mut newcomers
    {
        greeting.age += time.delta_secs();
        if let Some(Version(version)) = versions.receive().last() {
            if version != PROTOCOL_VERSION {
                let reason = RejectReason::VersionMismatch {
                    server: PROTOCOL_VERSION,
                };
                turn_away(&mut commands, link, &mut reject, reason);
                continue;
            }
            greeting.version_ok = true;
        }
        if greeting.version_ok
            && let Some(hello) = hellos.receive().last()
        {
            let loadout = Loadout::decode(&hello.loadout).unwrap_or_default();
            match lobby.join(link, id.0, &hello.name, loadout, hello.ticket) {
                Ok(peer) => {
                    let Some(member) = lobby.member(peer) else {
                        continue;
                    };
                    info!("{} joined as player {peer}", member.name);
                    welcome.send::<LobbyChannel>(Welcome {
                        peer,
                        server_name: lobby.server_name.clone(),
                        ticket: member.ticket,
                    });
                    commands
                        .entity(link)
                        .remove::<Greeting>()
                        .insert((Accepted { peer }, ReplicationSender));
                }
                Err(reason) => turn_away(&mut commands, link, &mut reject, reason),
            }
        } else if greeting.age > PATIENCE {
            turn_away(&mut commands, link, &mut reject, RejectReason::Misbehaving);
        }
    }
}

/// Counts what comes in. Whoever floods the server is dropped before it gets expensive.
fn ration(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut links: Query<
        (
            Entity,
            &mut Allowance,
            &Traffic,
            &MessageReceiver<LobbyCommand>,
            &mut MessageSender<Reject>,
        ),
        Without<Leaving>,
    >,
) {
    let dt = time.delta_secs();
    for (link, mut allowance, traffic, lobby_messages, mut reject) in &mut links {
        allowance.messages = (allowance.messages + MESSAGES_PER_SECOND * dt).min(BURST);
        allowance.bytes = (allowance.bytes + BYTES_PER_SECOND * dt).min(BYTES_PER_SECOND * 2.0);
        allowance.messages -= lobby_messages.num_messages() as f32;
        allowance.bytes -= (traffic.received - allowance.counted) as f32;
        allowance.counted = traffic.received;
        if allowance.messages < 0.0 || allowance.bytes < 0.0 {
            turn_away(&mut commands, link, &mut reject, RejectReason::Misbehaving);
        }
    }
}

fn show_out(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut leaving: Query<(Entity, &mut Leaving)>,
) {
    for (link, mut seconds) in &mut leaving {
        seconds.0 -= time.delta_secs();
        if seconds.0 <= 0.0 {
            commands.entity(link).remove::<Leaving>();
            commands.trigger(Disconnect { entity: link });
        }
    }
}

/// Gone, for whatever reason: said goodbye, timed out, or was shown out.
fn on_gone(
    trigger: On<Add<Disconnected>>,
    links: Query<(), With<ClientOf>>,
    lobby: Option<ResMut<Lobby>>,
    mut left: MessageWriter<LeaveMatch>,
) {
    let (true, Some(mut lobby)) = (links.contains(trigger.entity), lobby) else {
        return;
    };
    let name = lobby
        .members
        .iter()
        .find(|m| m.link.is_some_and(|(l, _)| l == trigger.entity))
        .map(|m| m.name.clone());
    if let Some(name) = name {
        info!("{name} left");
    }
    if let Some(slot) = lobby.leave(trigger.entity) {
        left.write(LeaveMatch { slot });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_connected)
        .add_observer(on_gone)
        .add_systems(
            PreUpdate,
            (ration, greet, show_out)
                .chain()
                .in_set(ServerSystems::Handshake),
        );
}
