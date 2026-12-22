//! What the user interface asks for and what it is told: [`NetCommand`] in, [`NetStatus`] out.
//!
//! When the line to a server breaks, the game knocks again a few times by itself before it says so
//! ([`WayBack`]). What the player wants from the lobby is collected for a moment ([`Wishes`]).

use crate::client::connect::{End, Me, Thrown, join, leave};
use crate::client::{ServerLink, Session};
use crate::protocol::messages::*;
use crate::server::{
    Doors, Lobby, ServerSettings, ServerSystems, close_at_once, start_server, stop_server,
};
use crate::session::{NetInfo, NetMode, be_strict_again, forgive_errors};
use crate::{LobbyPlayer, NetCommand, NetStatus};
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// How often the game knocks again after a broken line, and the seconds from one knock to the next. An
/// unanswered knock takes about as long. One that fails at once, because the name of the server cannot
/// be looked up while the line is down, must not use up the others in the same moment.
const TRIES: u8 = 3;
const BETWEEN_TRIES: f32 = 6.0;
/// Seconds between two parcels of wishes. A slider that is being dragged has a new wish in every
/// frame, and a server does not listen to somebody who talks that much.
const LOBBY_PAUSE: f32 = 0.25;

/// The line broke while we were in, and we are knocking again.
#[derive(Resource, Clone, Debug)]
struct WayBack {
    address: String,
    /// Tries that are left.
    tries: u8,
    /// Seconds until the next one.
    pause: f32,
    /// What went wrong first. The player hears it when nobody answers any more.
    why: String,
}

impl WayBack {
    fn new(address: String, why: String) -> Self {
        Self {
            address,
            tries: TRIES,
            pause: 0.0,
            why,
        }
    }

    /// Whether to knock now, `dt` seconds after the last question. Not while somebody might still open
    /// (`knocking`), but that time counts. The try is taken from those that are left.
    fn is_time(&mut self, dt: f32, knocking: bool) -> bool {
        self.pause = (self.pause - dt).max(0.0);
        if knocking || self.pause > 0.0 || self.tries == 0 {
            return false;
        }
        self.tries -= 1;
        self.pause = BETWEEN_TRIES;
        true
    }
}

/// What the player wants from the lobby of somebody else and has not been sent, oldest first.
#[derive(Resource, Debug, Default)]
struct Wishes {
    waiting: Vec<LobbyCommand>,
    /// Seconds until the next parcel.
    pause: f32,
}

impl Wishes {
    /// Of two wishes of the same kind only the newer one counts.
    fn add(&mut self, wish: LobbyCommand) {
        let kind = std::mem::discriminant(&wish);
        self.waiting.retain(|w| std::mem::discriminant(w) != kind);
        self.waiting.push(wish);
    }

    /// What goes out now. The first wish after a while does, and so does the start of a match.
    fn due(&mut self, dt: f32) -> Vec<LobbyCommand> {
        self.pause = (self.pause - dt).max(0.0);
        let urgent =
            |w: &LobbyCommand| matches!(w, LobbyCommand::Start(_) | LobbyCommand::BackToLobby);
        if self.waiting.is_empty() || (self.pause > 0.0 && !self.waiting.iter().any(urgent)) {
            return Vec::new();
        }
        self.pause = LOBBY_PAUSE;
        std::mem::take(&mut self.waiting)
    }
}

/// The number of the person who hosts, in their own lobby.
fn host_peer(lobby: &Lobby) -> Option<u8> {
    lobby
        .members
        .iter()
        .find(|m| m.link.is_none())
        .map(|m| m.peer)
}

/// Passes a wish on to the lobby, wherever that is.
fn ask_lobby(world: &mut World, command: LobbyCommand) {
    if let Some(mut lobby) = world.get_resource_mut::<Lobby>() {
        if let Some(peer) = host_peer(&lobby) {
            lobby.obey(peer, command);
        }
        return;
    }
    if world.contains_resource::<Session>() {
        world.resource_mut::<Wishes>().add(command);
    }
}

/// Sends the wishes to the server, once it has let us in.
fn tell_lobby(
    time: Res<Time<Real>>,
    session: Option<Res<Session>>,
    mut wishes: ResMut<Wishes>,
    mut links: Query<&mut MessageSender<LobbyCommand>, With<ServerLink>>,
) {
    if session.is_none_or(|s| s.peer.is_none()) {
        return;
    }
    let Ok(mut link) = links.single_mut() else {
        return;
    };
    for wish in wishes.due(time.delta_secs()) {
        link.send::<LobbyChannel>(wish);
    }
}

fn obey(world: &mut World) {
    let commands: Vec<NetCommand> = world
        .resource_mut::<Messages<NetCommand>>()
        .drain()
        .collect();
    for command in commands {
        match command {
            NetCommand::Host { port } => {
                go_offline(world);
                host(world, port);
            }
            NetCommand::Join { address } => {
                go_offline(world);
                visit(world, address);
            }
            NetCommand::Leave => {
                go_offline(world);
                world.insert_resource(NetStatus::Offline);
            }
            NetCommand::SetName(name) => world.resource_mut::<Me>().name = name,
            NetCommand::SetLoadout(loadout) => {
                let bytes = loadout.encode();
                world.resource_mut::<Me>().loadout = *loadout;
                ask_lobby(world, LobbyCommand::SetLoadout(bytes));
            }
            NetCommand::SetReady(ready) => ask_lobby(world, LobbyCommand::SetReady(ready)),
            NetCommand::Start(config) => ask_lobby(world, LobbyCommand::Start(config)),
            NetCommand::SetConfig(config) => ask_lobby(world, LobbyCommand::SetConfig(config)),
            NetCommand::BackToLobby => ask_lobby(world, LobbyCommand::BackToLobby),
        }
    }
}

/// Sets out for a server. Returns whether the address makes sense.
fn visit(world: &mut World, address: String) -> bool {
    let result = join(&mut world.commands(), &address);
    world.flush();
    match result {
        Ok(()) => {
            world.resource_mut::<NetInfo>().mode = NetMode::Client;
            world.insert_resource(NetStatus::Connecting { address });
            true
        }
        Err(why) => {
            world.insert_resource(NetStatus::Failed(why));
            false
        }
    }
}

fn host(world: &mut World, port: u16) {
    // Whoever has just left their own room may want the same door again.
    close_at_once(world);
    let me = world.resource::<Me>().clone();
    let settings = ServerSettings {
        name: format!("{}'s room", crate::server::clean_name(&me.name)),
        port,
        ..world.resource::<ServerSettings>().clone()
    };
    let result = start_server(
        &mut world.commands(),
        &settings,
        Some((me.name, me.loadout)),
    );
    world.flush();
    match result {
        Ok(()) => {
            forgive_errors(world);
            world.resource_mut::<NetInfo>().mode = NetMode::Host;
        }
        Err(error) => {
            world.insert_resource(NetStatus::Failed(error.to_string()));
        }
    }
}

/// Ends whatever is going on, on either side.
fn go_offline(world: &mut World) {
    world.remove_resource::<WayBack>();
    world.insert_resource(Wishes::default());
    let mode = world.resource::<NetInfo>().mode;
    match mode {
        NetMode::Host => {
            world.resource_scope(|world, doors: Mut<Doors>| {
                stop_server(&mut world.commands(), &doors);
            });
            world.flush();
            world.write_message(EndMatch);
            be_strict_again(world);
        }
        NetMode::Client => leave(world),
        NetMode::Offline | NetMode::Dedicated => return,
    }
    *world.resource_mut::<NetInfo>() = NetInfo::default();
}

/// The server has shown us the door, or is gone. After a broken line we will go back and knock.
fn thrown_out(world: &mut World) {
    let last = world.resource_mut::<Messages<Thrown>>().drain().last();
    let Some(Thrown { why, end }) = last else {
        return;
    };
    warn!("{why}");
    let address = world.get_resource::<Session>().map(|s| s.address.clone());
    let before = world.remove_resource::<WayBack>();
    go_offline(world);
    let way = match (end, before, address) {
        (End::Lost, _, Some(address)) => WayBack::new(address, why),
        (End::Silence, Some(way), _) if way.tries > 0 => way,
        (End::Silence, Some(way), _) => {
            world.insert_resource(NetStatus::Failed(way.why));
            return;
        }
        _ => {
            world.insert_resource(NetStatus::Failed(why));
            return;
        }
    };
    let address = way.address.clone();
    world.insert_resource(NetStatus::Connecting { address });
    world.insert_resource(way);
}

/// Tries to get back in, one knock after the other.
fn knock_again(world: &mut World) {
    let session = world.get_resource::<Session>();
    if session.is_some_and(|s| s.peer.is_some()) {
        world.remove_resource::<WayBack>();
        return;
    }
    let knocking = session.is_some();
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.25);
    let mut way = world.resource_mut::<WayBack>();
    if !way.is_time(dt, knocking) {
        return;
    }
    let address = way.address.clone();
    if !visit(world, address) {
        world.remove_resource::<WayBack>();
    }
}

fn report(
    mut status: ResMut<NetStatus>,
    mut info: ResMut<NetInfo>,
    lobby: Option<Res<Lobby>>,
    session: Option<Res<Session>>,
) {
    let (update, us, leads, playing) = match (info.mode, lobby, session) {
        (NetMode::Host, Some(lobby), _) => {
            let playing = lobby.phase == ServerPhase::Match;
            (lobby.snapshot(), host_peer(&lobby), true, playing)
        }
        (NetMode::Client, _, Some(session)) => {
            let Some(update) = session.lobby.clone() else {
                return;
            };
            (
                update,
                session.peer,
                session.is_leader(),
                session.in_match(),
            )
        }
        _ => return,
    };
    if info.players != update.players.len() {
        info.players = update.players.len();
    }
    status.set_if_neq(if playing {
        NetStatus::InMatch {
            ping_ms: info.ping_ms.round(),
            rollbacks: info.rollbacks_per_second,
        }
    } else {
        NetStatus::Lobby {
            is_host: leads,
            config: update.config,
            players: update
                .players
                .into_iter()
                .map(|p| LobbyPlayer {
                    is_you: Some(p.peer) == us,
                    name: p.name,
                    shell: p.shell,
                    ready: p.ready,
                })
                .collect(),
        }
    });
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Wishes>().add_systems(
        PreUpdate,
        (
            thrown_out.run_if(on_message::<Thrown>),
            obey.run_if(on_message::<NetCommand>),
            knock_again.run_if(resource_exists::<WayBack>),
            tell_lobby,
            report,
        )
            .chain()
            .after(MessageSystems::Receive)
            // The server's systems ask once, before the first of them, whether there is a lobby. It must
            // not go away between them.
            .before(ServerSystems::Handshake),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_slider_is_one_wish() {
        let rules = |minutes: f32| {
            LobbyCommand::SetConfig(MatchConfig {
                minutes,
                ..default()
            })
        };
        let ready = LobbyCommand::SetReady(true);
        let mut wishes = Wishes::default();
        wishes.add(ready.clone());
        for step in 1..100 {
            wishes.add(rules(step as f32));
        }
        assert_eq!(wishes.due(0.0), [ready, rules(99.0)]);
        // The next ones wait a moment.
        wishes.add(rules(3.0));
        assert!(wishes.due(LOBBY_PAUSE / 2.0).is_empty());
        assert_eq!(wishes.due(LOBBY_PAUSE), [rules(3.0)]);
        // Pressing start does not, and the rules still come first.
        let start = LobbyCommand::Start(MatchConfig::default());
        wishes.add(rules(4.0));
        wishes.add(start.clone());
        assert_eq!(wishes.due(0.0), [rules(4.0), start]);
        assert!(wishes.due(10.0).is_empty());
    }

    #[test]
    fn a_knock_that_fails_at_once_does_not_use_up_the_others() {
        let way_back = || WayBack::new("big-pc".into(), "The line broke.".into());
        // The name of the server cannot be looked up, so nobody is ever waiting at the door.
        let mut way = way_back();
        let knocks: Vec<usize> = (0..60 * 60).filter(|_| way.is_time(TICK, false)).collect();
        assert_eq!((knocks.len(), knocks[0]), (usize::from(TRIES), 0));
        for two in knocks.windows(2) {
            let seconds = (two[1] - two[0]) as f32 * TICK;
            assert!((seconds - BETWEEN_TRIES).abs() < 0.1, "{seconds}");
        }
        // Somebody might still open. When they do not, the next knock follows at once.
        let mut way = way_back();
        assert!(way.is_time(TICK, false));
        assert!((0..60 * 7).all(|_| !way.is_time(TICK, true)));
        assert!(way.is_time(TICK, false));
    }
}
