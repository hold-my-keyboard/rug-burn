//! The way to a server and back: finding it, knocking, introducing ourselves, and leaving without
//! a trace.

use crate::conditions::NetConditions;
use crate::protocol::messages::*;
use crate::protocol::{NETCODE_PROTOCOL_ID, private_key};
use crate::server::Lobby;
use crate::session::{be_strict_again, forgive_errors};
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use core_sim::prelude::*;
use lightyear::prelude::client::*;
use lightyear::prelude::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

/// Seconds without a packet after which the connection counts as lost.
const TIMEOUT_SECS: i32 = 10;
/// How long to wait for somebody to answer the door, in seconds.
const PATIENCE: f32 = 6.0;
/// Lateness we prepare for, in multiples of the measured jitter. Two of them cover 95 % of the
/// packets. The rest costs little: the server goes on with the last input, and other cars drive on
/// by their speed. Every further multiple would put all others further into the past.
const JITTER_MULTIPLE: u8 = 2;
/// How far our clock runs ahead of the server's besides that, in ticks, so that an input is there before
/// its tick. Inputs leave once per frame, which is every 1.3 ticks at 45 frames a second, and half a tick
/// into the frame; and what we take for the server's clock is up to one tick late. With one tick, one
/// input in fifty came too late without any line in between.
const INPUT_MARGIN: f32 = 2.5;
/// A leaving client stays this many frames longer, so that its goodbye gets out.
const GOODBYE_FRAMES: u8 = 3;

/// What this player brings into any lobby.
#[derive(Resource, Clone, Debug)]
pub struct Me {
    pub name: String,
    pub loadout: Loadout,
    /// The [`Welcome::ticket`] of the last server that let us in, and the address of that server.
    ticket: Option<(String, u64)>,
}

impl Me {
    fn ticket_for(&self, address: &str) -> Option<u64> {
        let (place, ticket) = self.ticket.as_ref()?;
        (place == address).then_some(*ticket)
    }
}

impl Default for Me {
    fn default() -> Self {
        Self {
            name: "Player".into(),
            loadout: Loadout::default(),
            ticket: None,
        }
    }
}

/// Our connection.
#[derive(Component, Debug)]
pub struct ServerLink {
    age: f32,
    introduced: bool,
}

/// A connection that is being closed, with the frames it has left.
#[derive(Component, Debug)]
pub(super) struct Closing(u8);

/// The name of a server that is being looked up.
#[derive(Resource)]
struct Lookup {
    road: Road,
    found: Task<Result<SocketAddr, String>>,
}

/// The visit to a server, from knocking to leaving. Exists as long as it lasts.
#[derive(Resource, Clone, Debug)]
pub struct Session {
    pub address: String,
    pub server_name: String,
    /// Our number in the lobby, once we are in.
    pub peer: Option<u8>,
    pub lobby: Option<LobbyUpdate>,
}

impl Session {
    fn me(&self) -> Option<&LobbyPlayerInfo> {
        let peer = self.peer?;
        self.lobby.as_ref()?.players.iter().find(|p| p.peer == peer)
    }

    /// The seat we drive.
    pub fn slot(&self) -> Option<SlotId> {
        self.me()?.slot
    }

    pub fn is_leader(&self) -> bool {
        self.me().is_some_and(|p| p.leader)
    }

    /// A match is running and we have a seat in it.
    pub fn in_match(&self) -> bool {
        self.slot().is_some()
            && self
                .lobby
                .as_ref()
                .is_some_and(|l| l.phase == ServerPhase::Match)
    }
}

/// Why a visit ended, for [`NetStatus::Failed`](crate::NetStatus::Failed). Written when nobody asked
/// to leave.
#[derive(Message, Clone, Debug)]
pub(crate) struct Thrown {
    pub why: String,
    pub end: End,
}

/// How a visit ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The server does not want us, or not any more.
    Refused,
    /// Nobody has answered the door.
    Silence,
    /// We were in, and then the line broke.
    Lost,
}

/// How the packets travel.
#[derive(Clone, Debug, PartialEq)]
enum Road {
    Udp,
    /// For networks that only let web traffic pass. Such a server signs its own certificate, so the
    /// address has to bring the fingerprint along, or anybody could pretend to be that server.
    Web {
        fingerprint: String,
    },
}

/// Takes `wt://host:port#fingerprint` apart. Everything else is an ordinary address.
fn pick_road(address: &str) -> Option<(Road, &str)> {
    let Some(rest) = address.trim().strip_prefix("wt://") else {
        return Some((Road::Udp, address));
    };
    let (place, fingerprint) = rest.split_once('#')?;
    let fingerprint = fingerprint.replace(':', "").to_ascii_lowercase();
    let whole = fingerprint.len() == 64 && fingerprint.chars().all(|c| c.is_ascii_hexdigit());
    whole.then(|| (Road::Web { fingerprint }, place.trim_end_matches('/')))
}

/// Splits `host`, `host:port`, `1.2.3.4:port`, `::1` and `[::1]:port`.
fn split_address(address: &str) -> Option<(String, u16)> {
    let address = address.trim();
    if let Ok(full) = address.parse::<SocketAddr>() {
        return Some((full.ip().to_string(), full.port()));
    }
    let bare = address.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return Some((ip.to_string(), crate::DEFAULT_PORT));
    }
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (address, crate::DEFAULT_PORT),
    };
    let fine = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '_');
    let sensible = !host.is_empty() && host.len() < 254 && host.chars().all(fine);
    sensible.then(|| (host.to_owned(), port))
}

/// Starts a visit. Everything after this happens in the systems below.
pub(crate) fn join(commands: &mut Commands, address: &str) -> Result<(), String> {
    let place = pick_road(address).and_then(|(road, rest)| Some((road, split_address(rest)?)));
    let Some((road, (host, port))) = place else {
        return Err(format!("\"{address}\" is not an address."));
    };
    commands.insert_resource(Session {
        address: address.trim().to_owned(),
        server_name: String::new(),
        peer: None,
        lobby: None,
    });
    commands.queue(forgive_errors);
    // Looking up a name can take seconds, and the game must not stand still for it.
    let found = IoTaskPool::get().spawn(async move {
        let found = (host.as_str(), port).to_socket_addrs();
        let mut all: Vec<SocketAddr> = found
            .map_err(|_| format!("There is no computer called \"{host}\"."))?
            .collect();
        // Home networks answer on IPv4 much more often.
        all.sort_by_key(|a| a.is_ipv6());
        all.first()
            .copied()
            .ok_or_else(|| format!("There is no computer called \"{host}\"."))
    });
    commands.insert_resource(Lookup { road, found });
    Ok(())
}

fn finish_lookup(
    mut commands: Commands,
    mut lookup: ResMut<Lookup>,
    conditions: Res<NetConditions>,
    mut thrown: MessageWriter<Thrown>,
) {
    let Some(result) = block_on(poll_once(&mut lookup.found)) else {
        return;
    };
    let road = lookup.road.clone();
    commands.remove_resource::<Lookup>();
    let knock = result.and_then(|server| {
        let auth = Authentication::Manual {
            server_addr: server,
            client_id: rand::random(),
            private_key: private_key(),
            protocol_id: NETCODE_PROTOCOL_ID,
        };
        let config = NetcodeConfig {
            client_timeout_secs: TIMEOUT_SECS,
            token_expire_secs: -1,
            ..default()
        };
        NetcodeClient::new(auth, config)
            .map(|client| (server, client))
            .map_err(|error| format!("Cannot connect: {error}"))
    });
    let (server, netcode) = match knock {
        Ok(ready) => ready,
        Err(why) => {
            thrown.write(Thrown {
                why,
                end: End::Silence,
            });
            return;
        }
    };
    let any: IpAddr = match server {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    commands.insert_resource(PredictionManager {
        rollback_policy: super::predict::ROLLBACK,
        ..default()
    });
    let mut link = commands.spawn((
        Name::new("Connection to the server"),
        ServerLink {
            age: 0.0,
            introduced: false,
        },
        Client,
        ReplicationReceiver,
        Link::default().with_conditioner(conditions.one_way()),
        LocalAddr(SocketAddr::new(any, 0)),
        PeerAddr(server),
        netcode,
    ));
    match road {
        Road::Udp => link.insert(UdpIo::default()),
        Road::Web { fingerprint } => link.insert(WebTransportClientIo {
            certificate_digest: fingerprint,
            target: None,
        }),
    };
    let entity = link.id();
    commands.trigger(Connect { entity });
}

type Doorway<'a> = (
    &'a mut ServerLink,
    Has<Connected>,
    Has<Disconnected>,
    &'a mut MessageSender<Version>,
    &'a mut MessageSender<Hello>,
    // Only while there is a connection.
    Option<&'a mut MessageReceiver<Reject>>,
    Option<&'a mut MessageReceiver<Welcome>>,
    Option<&'a mut MessageReceiver<LobbyUpdate>>,
);

fn newest<M: Send + Sync + 'static>(receiver: Option<Mut<MessageReceiver<M>>>) -> Option<M> {
    receiver?.receive().last()
}

/// Everything from the first packet to the last, apart from the match itself.
fn converse(
    time: Res<Time<Real>>,
    mut links: Query<Doorway, Without<Closing>>,
    mut session: ResMut<Session>,
    mut me: ResMut<Me>,
    mut role: ResMut<SimRole>,
    mut thrown: MessageWriter<Thrown>,
) {
    let Ok((mut link, connected, gone, mut version, mut hello, reject, welcome, lobby)) =
        links.single_mut()
    else {
        return;
    };
    link.age += time.delta_secs().min(0.25);
    if let Some(Reject(reason)) = newest(reject) {
        thrown.write(Thrown {
            why: reason.text(),
            end: End::Refused,
        });
        return;
    }
    if connected && !link.introduced {
        link.introduced = true;
        link.age = 0.0;
        version.send::<LobbyChannel>(Version(PROTOCOL_VERSION));
        hello.send::<LobbyChannel>(Hello {
            name: me.name.clone(),
            loadout: me.loadout.encode(),
            ticket: me.ticket_for(&session.address),
        });
    }
    if let Some(Welcome {
        peer,
        server_name,
        ticket,
    }) = newest(welcome)
    {
        info!("\"{server_name}\" let us in as player {peer}");
        me.ticket = Some((session.address.clone(), ticket));
        session.peer = Some(peer);
        session.server_name = server_name;
        *role = SimRole::Client;
    }
    if let Some(update) = newest(lobby) {
        session.lobby = Some(update);
    }
    let waited = link.age > PATIENCE;
    if link.introduced && gone {
        let was_in = session.peer.is_some();
        thrown.write(Thrown {
            why: "The connection to the server was lost.".into(),
            end: if was_in { End::Lost } else { End::Refused },
        });
    } else if session.peer.is_none() && (waited || (gone && link.age > 1.0)) {
        thrown.write(Thrown {
            why: format!("No answer from {}.", session.address),
            end: End::Silence,
        });
    }
}

/// Leaves the server, or gives up reaching it.
pub(crate) fn leave(world: &mut World) {
    world.remove_resource::<Session>();
    world.remove_resource::<Lookup>();
    let links: Vec<Entity> = world
        .query_filtered::<Entity, (With<ServerLink>, Without<Closing>)>()
        .iter(world)
        .collect();
    for entity in &links {
        world.trigger(Disconnect { entity: *entity });
        world.entity_mut(*entity).insert(Closing(GOODBYE_FRAMES));
    }
    if links.is_empty() {
        be_strict_again(world);
    }
    tidy_up(world);
}

/// Removes everything that came from the server, so that the next match finds an empty room.
fn tidy_up(world: &mut World) {
    if *world.resource::<SimRole>() != SimRole::Client {
        return;
    }
    *world.resource_mut::<SimRole>() = SimRole::Authority;
    let leftovers: Vec<Entity> = world
        .query_filtered::<Entity, Or<(With<Remote>, With<MatchEntity>)>>()
        .iter(world)
        .collect();
    for entity in leftovers {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    world.insert_resource(MatchState::default());
    world.insert_resource(MatchResults::default());
}

fn close(
    mut commands: Commands,
    mut links: Query<(Entity, &mut Closing)>,
    visit: Option<Res<Session>>,
    lobby: Option<Res<Lobby>>,
) {
    // Whoever knocks somewhere else already, or hosts now, still has entities that come and go.
    let networked = visit.is_some() || lobby.is_some();
    for (entity, mut frames) in &mut links {
        frames.0 = frames.0.saturating_sub(1);
        if frames.0 == 0 {
            commands.entity(entity).despawn();
            commands.remove_resource::<PredictionManager>();
            if !networked {
                commands.queue(be_strict_again);
            }
        }
    }
}

/// How much room our picture of the others leaves for packets that come late.
fn sync() -> SyncConfig {
    SyncConfig {
        jitter_multiple: JITTER_MULTIPLE,
        ..default()
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Me>()
        .add_message::<Thrown>()
        .insert_resource(
            InputTimelineConfig::default()
                .with_input_delay(InputDelayConfig::no_input_delay())
                .with_sync_config(SyncConfig {
                    jitter_margin: INPUT_MARGIN,
                    ..sync()
                }),
        )
        .insert_resource(InterpolationConfig {
            sync: sync(),
            ..default()
        })
        .add_systems(
            PreUpdate,
            (
                // The old connection says goodbye before the new one begins.
                finish_lookup
                    .run_if(resource_exists::<Lookup>)
                    .run_if(not(any_with_component::<Closing>)),
                converse
                    .in_set(super::Converse)
                    .run_if(resource_exists::<Session>),
            )
                .chain()
                .after(MessageSystems::Receive),
        )
        .add_systems(Last, close);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_addresses_bring_a_fingerprint() {
        let print = "AB:".repeat(31) + "CD";
        let address = format!("wt://10.0.0.7:6465/#{print}");
        let (road, rest) = pick_road(&address).unwrap();
        assert_eq!(split_address(rest), Some(("10.0.0.7".into(), 6465)));
        let Road::Web { fingerprint } = road else {
            panic!("not the web road");
        };
        assert_eq!(fingerprint, "ab".repeat(31) + "cd");
        for wrong in ["wt://host:1", "wt://host:1#", "wt://host:1#zz", "wt://#ab"] {
            assert!(pick_road(wrong).is_none(), "{wrong}");
        }
        assert_eq!(pick_road("host").unwrap(), (Road::Udp, "host"));
    }

    #[test]
    fn addresses_people_type() {
        let port = crate::DEFAULT_PORT;
        let cases = [
            ("127.0.0.1", Some(("127.0.0.1", port))),
            (" 10.0.0.7:9000 ", Some(("10.0.0.7", 9000))),
            ("::1", Some(("::1", port))),
            ("[::1]:7000", Some(("::1", 7000))),
            ("[fe80::2]", Some(("fe80::2", port))),
            ("big-pc.local", Some(("big-pc.local", port))),
            ("big-pc:1234", Some(("big-pc", 1234))),
            ("", None),
            ("host:notaport", None),
            ("host:99999", None),
            ("what is this", None),
        ];
        for (typed, wanted) in cases {
            let wanted = wanted.map(|(host, port)| (host.to_owned(), port));
            assert_eq!(split_address(typed), wanted, "{typed:?}");
        }
    }
}
