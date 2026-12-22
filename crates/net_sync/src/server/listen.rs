//! Opening and closing the doors: UDP (and WebTransport) endpoints with netcode on top.

use super::handshake::Accepted;
use super::lobby::Lobby;
use crate::protocol::messages::*;
use crate::protocol::{NETCODE_PROTOCOL_ID, private_key};
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use lightyear::webtransport::prelude::Identity;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// Seconds without a packet after which netcode drops a player. A slow computer may stand still for a
/// few seconds while it loads the room.
pub const CLIENT_TIMEOUT_SECS: i32 = 10;
/// A closing server first tells everybody why, for so many seconds, then hangs up, and is gone a
/// moment later.
const LAST_WORDS: f32 = 0.15;
const GOODBYE_SECONDS: f32 = 1.5;

/// How the server presents itself and behaves.
#[derive(Resource, Clone, Debug)]
pub struct ServerSettings {
    pub name: String,
    pub bind: IpAddr,
    pub port: u16,
    /// A second door for WebTransport clients, if wanted.
    pub webtransport_port: Option<u16>,
    /// Humans at most, bots excluded. The host counts.
    pub max_players: usize,
    /// How long the results stay up before a server without a host returns to the lobby.
    pub results_seconds: f32,
    /// The rules of the first match.
    pub config: MatchConfig,
    /// A dedicated server starts a match by itself when this many players are ready. 0: never.
    pub autostart_players: usize,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            name: core_sim::brand::NAME.into(),
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: crate::DEFAULT_PORT,
            webtransport_port: None,
            max_players: MAX_SLOTS,
            results_seconds: 20.0,
            config: MatchConfig::default(),
            autostart_players: 0,
        }
    }
}

/// The doors of the running server.
#[derive(Resource, Debug)]
pub struct Doors {
    pub servers: Vec<Entity>,
    /// The port the first door got. Differs from the setting when that was 0.
    pub port: u16,
    /// What WebTransport players put in front of and behind the name of this computer: the port of
    /// the second door and the fingerprint of its certificate.
    pub web: Option<(u16, String)>,
}

/// Seconds since the server closed, and whether it has hung up.
#[derive(Component, Default)]
struct Closing {
    age: f32,
    silent: bool,
}

/// What went wrong when opening the doors.
#[derive(Debug)]
pub enum ListenError {
    PortInUse(SocketAddr),
    /// The certificate for WebTransport could not be made.
    NoCertificate,
}

impl std::fmt::Display for ListenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PortInUse(addr) => write!(
                f,
                "Cannot listen on {addr}: the port is in use, or you may not use it."
            ),
            Self::NoCertificate => write!(f, "Cannot make a certificate for WebTransport."),
        }
    }
}

/// The bottom layer lets a few more in than there are seats, so that whoever comes too late can be
/// told why they cannot stay.
const SPARE_CONNECTIONS: usize = 8;

fn netcode() -> NetcodeConfig {
    let mut config = NetcodeConfig::default()
        .with_protocol_id(NETCODE_PROTOCOL_ID)
        .with_key(private_key())
        .with_max_clients(MAX_SLOTS + SPARE_CONNECTIONS)
        .with_client_timeout_secs(CLIENT_TIMEOUT_SECS);
    // Clients come to whatever address leads here: through a router, by name, by IPv6. A server
    // that listens on all of its addresses cannot know which one that was.
    config.server_addr_check = false;
    config
}

/// Makes sure that an address can be used, and picks a port if it is 0. Binding twice would only
/// show up as a silent failure inside the transport.
fn free_address(ip: IpAddr, port: u16) -> Result<SocketAddr, ListenError> {
    let wanted = SocketAddr::new(ip, port);
    let probe = UdpSocket::bind(wanted).map_err(|_| ListenError::PortInUse(wanted))?;
    Ok(probe.local_addr().unwrap_or(wanted))
}

/// What the second door needs: an address, a certificate, and its fingerprint for the players.
fn web_door(ip: IpAddr, port: u16) -> Result<(SocketAddr, Identity, String), ListenError> {
    let addr = free_address(ip, port)?;
    let names = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    let identity = Identity::self_signed(names).map_err(|_| ListenError::NoCertificate)?;
    let fingerprint = identity
        .certificate_chain()
        .as_slice()
        .first()
        .ok_or(ListenError::NoCertificate)?
        .hash()
        .to_string()
        .replace(':', "");
    Ok((addr, identity, fingerprint))
}

/// Opens the doors and creates the lobby. `host` is the name and car of the person at this
/// computer, if there is one.
pub fn start_server(
    commands: &mut Commands,
    settings: &ServerSettings,
    host: Option<(String, Loadout)>,
) -> Result<(), ListenError> {
    // Whatever can go wrong goes wrong before the first door is open.
    let bound = free_address(settings.bind, settings.port)?;
    let second = settings
        .webtransport_port
        .map(|port| web_door(settings.bind, port))
        .transpose()?;
    let mut web = None;
    let mut servers = Vec::new();
    let udp = commands
        .spawn((
            Name::new("Server (UDP)"),
            NetcodeServer::new(netcode()),
            LocalAddr(bound),
            ServerUdpIo,
        ))
        .id();
    servers.push(udp);
    if let Some((addr, identity, fingerprint)) = second {
        info!(
            "WebTransport players join with wt://HOST:{}#{fingerprint}",
            addr.port()
        );
        web = Some((addr.port(), fingerprint));
        let wt = commands
            .spawn((
                Name::new("Server (WebTransport)"),
                NetcodeServer::new(netcode()),
                LocalAddr(addr),
                WebTransportEndpoint {
                    certificate: identity,
                },
                Server,
            ))
            .id();
        servers.push(wt);
    }
    for server in &servers {
        commands.trigger(Start { entity: *server });
    }
    commands.insert_resource(Doors {
        servers,
        port: bound.port(),
        web,
    });
    commands.insert_resource(Lobby::new(settings, host));
    info!("listening on {bound}");
    Ok(())
}

/// Says goodbye to everybody, then closes.
pub fn stop_server(commands: &mut Commands, doors: &Doors) {
    commands.queue(|world: &mut World| {
        let mut players = world.query_filtered::<&mut MessageSender<Reject>, With<Accepted>>();
        for mut player in players.iter_mut(world) {
            player.send::<LobbyChannel>(Reject(RejectReason::Closing));
        }
    });
    for server in &doors.servers {
        commands.entity(*server).insert(Closing::default());
    }
    commands.remove_resource::<Doors>();
    commands.remove_resource::<Lobby>();
    info!("server closed");
}

/// Drops the doors that are still saying goodbye, so that their ports are free again.
pub(crate) fn close_at_once(world: &mut World) {
    let doors: Vec<Entity> = world
        .query_filtered::<Entity, With<Closing>>()
        .iter(world)
        .collect();
    for door in doors {
        if let Ok(door) = world.get_entity_mut(door) {
            door.despawn();
        }
    }
}

fn finish_closing(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut closing: Query<(Entity, &mut Closing, Has<Stopped>)>,
) {
    for (entity, mut closing, stopped) in &mut closing {
        closing.age += time.delta_secs().min(0.1);
        if !closing.silent && closing.age > LAST_WORDS {
            closing.silent = true;
            commands.trigger(Stop { entity });
        } else if closing.silent && (stopped || closing.age > GOODBYE_SECONDS) {
            commands.entity(entity).despawn();
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, finish_closing);
}
