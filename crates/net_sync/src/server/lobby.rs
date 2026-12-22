//! Who is here, who is ready, what will be played, and who drives which seat.
//!
//! [`Lobby`] is plain bookkeeping without a network in it. The systems below it carry messages in,
//! start and end matches, and tell everybody when something changed.

use super::handshake::Accepted;
use super::listen::ServerSettings;
use crate::protocol::messages::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use lightyear::prelude::*;

/// A match without people goes on for so many seconds. When the line of the server itself breaks,
/// everybody is gone at once, and their games are knocking again already.
const EMPTY_SECONDS: f32 = 20.0;

/// Somebody at a keyboard.
#[derive(Clone, Debug)]
pub struct Member {
    /// Their number in this lobby. Never used twice while the server runs, as far as 255 allows.
    pub peer: u8,
    /// Their connection. `None` is the person at this computer.
    pub link: Option<(Entity, PeerId)>,
    pub name: String,
    pub loadout: Loadout,
    pub ready: bool,
    /// The seat they drive in the running match.
    pub slot: Option<SlotId>,
    /// A seat has been asked for and the answer is not here yet.
    pub(super) waiting: bool,
    /// See [`Welcome::ticket`].
    pub(super) ticket: u64,
    /// The seat they had in this match before they were gone.
    pub(super) returns_to: Option<SlotId>,
}

/// Something that takes more than bookkeeping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Start,
    End,
}

/// The state of the server between and during matches. Exists while the server runs.
#[derive(Resource, Clone, Debug)]
pub struct Lobby {
    pub phase: ServerPhase,
    pub config: MatchConfig,
    pub members: Vec<Member>,
    pub server_name: String,
    max_players: usize,
    /// Starts by itself and plays by the rules it was started with, so nobody leads.
    automatic: bool,
    next_peer: u8,
    /// Seats of the running match whose drivers are gone, with the tickets that bring them back.
    vacated: Vec<(u64, SlotId)>,
    order: Option<Order>,
    /// Seconds the results have been up.
    results_shown: f32,
    results_sent: bool,
}

impl Lobby {
    /// `host` is the name and car of the person at this computer, if there is one.
    pub fn new(settings: &ServerSettings, host: Option<(String, Loadout)>) -> Self {
        let mut lobby = Self {
            phase: ServerPhase::Lobby,
            config: settings.config.clone(),
            members: Vec::new(),
            server_name: settings.name.clone(),
            max_players: settings.max_players.clamp(1, MAX_SLOTS),
            automatic: settings.autostart_players > 0 && host.is_none(),
            next_peer: 0,
            vacated: Vec::new(),
            order: None,
            results_shown: 0.0,
            results_sent: false,
        };
        if let Some((name, loadout)) = host {
            lobby.add(None, &name, loadout);
        }
        lobby
    }

    fn add(&mut self, link: Option<(Entity, PeerId)>, name: &str, loadout: Loadout) -> u8 {
        while self.members.iter().any(|m| m.peer == self.next_peer) {
            self.next_peer = self.next_peer.wrapping_add(1);
        }
        let peer = self.next_peer;
        self.next_peer = self.next_peer.wrapping_add(1);
        let name = self.free_name(name);
        self.members.push(Member {
            peer,
            link,
            name,
            loadout,
            ready: false,
            slot: None,
            waiting: false,
            ticket: rand::random(),
            returns_to: None,
        });
        peer
    }

    /// Lets somebody in who came over the network. `ticket` is what they got on their last visit.
    pub fn join(
        &mut self,
        link: Entity,
        id: PeerId,
        name: &str,
        loadout: Loadout,
        ticket: Option<u64>,
    ) -> Result<u8, RejectReason> {
        let known = |m: &&mut Member| m.link.is_some() && Some(m.ticket) == ticket;
        if let Some(member) = self.members.iter_mut().find(known) {
            // Their game has noticed the broken line before we did: the same person on a new one.
            member.link = Some((link, id));
            return Ok(member.peer);
        }
        if self.members.len() >= self.max_players {
            return Err(RejectReason::ServerFull);
        }
        let peer = self.add(Some((link, id)), name, loadout);
        let seat = self.vacated.iter().find(|(t, _)| Some(*t) == ticket);
        if let (Some((_, slot)), Some(member)) = (seat, self.members.last_mut()) {
            member.returns_to = Some(*slot);
        }
        Ok(peer)
    }

    /// Takes somebody out whose connection is gone. Returns the seat they leave behind.
    pub fn leave(&mut self, link: Entity) -> Option<SlotId> {
        let at = self
            .members
            .iter()
            .position(|m| m.link.is_some_and(|(l, _)| l == link))?;
        let member = self.members.remove(at);
        if let Some(slot) = member.slot {
            // Whoever drove it last may have it back.
            self.vacated.retain(|(_, seat)| *seat != slot);
            self.vacated.push((member.ticket, slot));
        }
        member.slot
    }

    /// The host, or whoever has been here longest. Nobody on a server that starts by itself.
    pub fn leader(&self) -> Option<u8> {
        let first = self.members.first().filter(|_| !self.automatic);
        first.map(|m| m.peer)
    }

    pub fn member(&self, peer: u8) -> Option<&Member> {
        self.members.iter().find(|m| m.peer == peer)
    }

    /// The connection of whoever drives this seat over the network.
    pub fn driver(&self, slot: SlotId) -> Option<(Entity, PeerId)> {
        self.members
            .iter()
            .find(|m| m.slot == Some(slot))
            .and_then(|m| m.link)
    }

    /// Does what a member asks for, as far as they may. Everything in it came over the network and
    /// is made harmless first.
    pub fn obey(&mut self, peer: u8, command: LobbyCommand) {
        let leads = self.leader() == Some(peer);
        let Some(member) = self.members.iter_mut().find(|m| m.peer == peer) else {
            return;
        };
        match command {
            LobbyCommand::SetLoadout(bytes) => {
                if let Some(loadout) = Loadout::decode(&bytes) {
                    member.loadout = loadout;
                }
            }
            LobbyCommand::SetReady(ready) => member.ready = ready,
            LobbyCommand::SetConfig(config) if leads => self.config = config.normalized(),
            LobbyCommand::Start(config) if leads && self.phase == ServerPhase::Lobby => {
                self.config = config.normalized();
                self.order = Some(Order::Start);
            }
            LobbyCommand::BackToLobby if leads && self.phase == ServerPhase::Match => {
                self.order = Some(Order::End);
            }
            // Pressed too late, or by somebody who may not.
            LobbyCommand::SetConfig(_) | LobbyCommand::Start(_) | LobbyCommand::BackToLobby => {}
        }
    }

    /// Everybody takes a seat, in the order in which they came.
    fn seat_everybody(&mut self) -> StartMatch {
        self.phase = ServerPhase::Match;
        self.results_shown = 0.0;
        self.results_sent = false;
        self.vacated.clear();
        let mut seats = Vec::new();
        for (index, member) in self.members.iter_mut().enumerate().take(MAX_SLOTS) {
            member.slot = Some(SlotId(index as u8));
            member.waiting = false;
            member.returns_to = None;
            seats.push(member.seat());
        }
        // Nobody stays outside because somebody asked for a smaller match.
        self.config.combatants = self.config.combatants.max(seats.len() as u8);
        StartMatch {
            config: self.config.clone(),
            seats,
        }
    }

    fn clear_seats(&mut self) {
        self.phase = ServerPhase::Lobby;
        self.vacated.clear();
        for member in &mut self.members {
            member.slot = None;
            member.waiting = false;
            member.returns_to = None;
            member.ready = false;
        }
    }

    /// Two people of the same name would be hard to tell apart in the kill feed.
    fn free_name(&self, wanted: &str) -> String {
        let clean = clean_name(wanted);
        if !self.members.iter().any(|m| m.name == clean) {
            return clean;
        }
        let short: String = clean.chars().take(MAX_NAME_CHARS - 3).collect();
        (2..100)
            .map(|n| format!("{} {n}", short.trim_end()))
            .find(|name| !self.members.iter().any(|m| m.name == *name))
            .unwrap_or(clean)
    }

    pub fn snapshot(&self) -> LobbyUpdate {
        let leader = self.leader();
        LobbyUpdate {
            phase: self.phase,
            config: self.config.clone(),
            players: self
                .members
                .iter()
                .map(|m| LobbyPlayerInfo {
                    peer: m.peer,
                    name: m.name.clone(),
                    shell: m.loadout.shell,
                    ready: m.ready,
                    leader: Some(m.peer) == leader,
                    slot: m.slot,
                })
                .collect(),
        }
    }
}

impl Member {
    pub fn seat(&self) -> Seat {
        Seat {
            name: self.name.clone(),
            loadout: self.loadout.clone(),
            bot: None,
            local: self.link.is_none(),
        }
    }
}

/// Makes a name out of whatever was sent: visible characters, single spaces, not too long, never
/// empty.
pub fn clean_name(raw: &str) -> String {
    let visible: String = raw
        .chars()
        .take(MAX_NAME_CHARS * 8)
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !is_invisible(*c))
        .collect();
    let mut name = String::new();
    for word in visible.split(' ').filter(|w| !w.is_empty()) {
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
    }
    let name: String = name.chars().take(MAX_NAME_CHARS).collect();
    let name = name.trim_end();
    if name.is_empty() {
        "Nobody".to_owned()
    } else {
        name.to_owned()
    }
}

/// Characters that take no room, or turn the direction of the text around them.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
            | '\u{ad}'
            | '\u{fff0}'..='\u{ffff}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

fn receive(
    mut lobby: ResMut<Lobby>,
    mut links: Query<(&Accepted, &mut MessageReceiver<LobbyCommand>)>,
) {
    for (accepted, mut receiver) in &mut links {
        for command in receiver.receive() {
            lobby.obey(accepted.peer, command);
        }
    }
}

/// A dedicated server without anybody pressing start can start by itself.
fn autostart(settings: Res<ServerSettings>, mut lobby: ResMut<Lobby>) {
    if settings.autostart_players == 0 || lobby.phase != ServerPhase::Lobby {
        return;
    }
    let ready = lobby.members.iter().filter(|m| m.ready).count();
    if ready >= settings.autostart_players {
        lobby.order = Some(Order::Start);
    }
}

fn carry_out(
    mut lobby: ResMut<Lobby>,
    mut start: MessageWriter<StartMatch>,
    mut end: MessageWriter<EndMatch>,
) {
    let Some(order) = lobby.order.take() else {
        return;
    };
    match order {
        Order::Start => {
            let request = lobby.seat_everybody();
            info!(
                "starting {} with {} people",
                request.config.mode.label(),
                request.seats.len()
            );
            start.write(request);
        }
        Order::End => {
            lobby.clear_seats();
            end.write(EndMatch);
        }
    }
}

/// Sends the final numbers once, and closes the results by itself when nobody hosts.
fn watch_the_end(
    time: Res<Time<Real>>,
    settings: Res<ServerSettings>,
    mut lobby: ResMut<Lobby>,
    state: Res<MatchState>,
    results: Res<MatchResults>,
    mut links: Query<&mut MessageSender<Results>, With<Accepted>>,
) {
    if lobby.phase != ServerPhase::Match || state.phase != MatchPhase::Over {
        return;
    }
    let hosted = lobby.members.iter().any(|m| m.link.is_none());
    let lobby = &mut *lobby;
    if !lobby.results_sent && !results.is_empty() {
        lobby.results_sent = true;
        for mut link in &mut links {
            link.send::<LobbyChannel>(Results(results.clone()));
        }
    }
    lobby.results_shown += time.delta_secs();
    if !hosted && lobby.results_shown > settings.results_seconds {
        lobby.order = Some(Order::End);
    }
}

/// Nobody left to play for: after a while a dedicated server ends the match instead of letting bots
/// play on.
fn close_empty_match(time: Res<Time<Real>>, mut lobby: ResMut<Lobby>, mut alone: Local<f32>) {
    if lobby.phase != ServerPhase::Match || !lobby.members.is_empty() {
        *alone = 0.0;
        return;
    }
    // A computer that stood still has not waited.
    *alone += time.delta_secs().min(0.25);
    if *alone > EMPTY_SECONDS {
        lobby.order = Some(Order::End);
    }
}

fn broadcast(
    lobby: Res<Lobby>,
    mut last: Local<Option<LobbyUpdate>>,
    mut links: Query<(&mut MessageSender<LobbyUpdate>, Ref<Accepted>)>,
) {
    let now = lobby.snapshot();
    let changed = last.as_ref() != Some(&now);
    for (mut link, accepted) in &mut links {
        if changed || accepted.is_added() {
            link.send::<LobbyChannel>(now.clone());
        }
    }
    if changed {
        *last = Some(now);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        (
            receive,
            autostart,
            watch_the_end,
            close_empty_match,
            carry_out,
        )
            .chain()
            .in_set(super::ServerSystems::Lobby),
    )
    .add_systems(
        PostUpdate,
        broadcast
            .before(MessageSystems::Send)
            .run_if(super::serving),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lobby(host: bool) -> Lobby {
        Lobby::new(
            &ServerSettings {
                max_players: 3,
                ..default()
            },
            host.then(|| ("Ann".to_owned(), Loadout::default())),
        )
    }

    fn link(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap()
    }

    fn enter(lobby: &mut Lobby, n: u32, name: &str) -> Result<u8, RejectReason> {
        let id = PeerId::Netcode(u64::from(n));
        lobby.join(link(n), id, name, Loadout::default(), None)
    }

    #[test]
    fn names_are_made_presentable() {
        assert_eq!(clean_name("  Bob \n the\tBuilder "), "Bob the Builder");
        assert_eq!(clean_name("\u{202e}\u{200b}"), "Nobody");
        assert_eq!(clean_name(""), "Nobody");
        assert_eq!(
            clean_name(&"x".repeat(10_000)).chars().count(),
            MAX_NAME_CHARS
        );
        assert_eq!(clean_name("Zoë 🚗"), "Zoë 🚗");
    }

    #[test]
    fn the_same_name_twice_gets_a_number() {
        let mut lobby = lobby(true);
        enter(&mut lobby, 1, "Ann").unwrap();
        enter(&mut lobby, 2, "Ann").unwrap();
        let names: Vec<_> = lobby.members.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Ann", "Ann 2", "Ann 3"]);
        let mut long = self::lobby(false);
        enter(&mut long, 1, &"y".repeat(MAX_NAME_CHARS)).unwrap();
        enter(&mut long, 2, &"y".repeat(MAX_NAME_CHARS)).unwrap();
        assert!(long.members[1].name.chars().count() <= MAX_NAME_CHARS);
    }

    #[test]
    fn a_full_server_turns_people_away() {
        let mut lobby = lobby(true);
        assert!(enter(&mut lobby, 1, "B").is_ok() && enter(&mut lobby, 2, "C").is_ok());
        assert_eq!(enter(&mut lobby, 3, "D"), Err(RejectReason::ServerFull));
        assert_eq!(lobby.leave(link(1)), None);
        assert!(enter(&mut lobby, 3, "D").is_ok());
    }

    #[test]
    fn only_the_leader_starts_and_everybody_gets_a_seat() {
        let mut lobby = lobby(true);
        let guest = enter(&mut lobby, 1, "Bea").unwrap();
        lobby.obey(guest, LobbyCommand::Start(MatchConfig::default()));
        assert_eq!(lobby.order, None);
        let host = lobby.leader().unwrap();
        lobby.obey(host, LobbyCommand::Start(MatchConfig::default()));
        assert_eq!(lobby.order, Some(Order::Start));
        let request = lobby.seat_everybody();
        assert_eq!(request.seats.len(), 2);
        assert!(request.seats[0].local && !request.seats[1].local);
        assert_eq!(lobby.driver(SlotId(1)).unwrap().0, link(1));
        assert_eq!(lobby.driver(SlotId(0)), None, "the host has no connection");
        assert_eq!(lobby.leave(link(1)), Some(SlotId(1)));
    }

    #[test]
    fn a_ticket_leads_back_to_the_own_seat() {
        let mut lobby = lobby(true);
        let back = |lobby: &mut Lobby, n: u32, ticket: u64| {
            let id = PeerId::Netcode(u64::from(n));
            let peer = lobby.join(link(n), id, "Bea", Loadout::default(), Some(ticket));
            lobby.member(peer.unwrap()).unwrap().clone()
        };
        let guest = enter(&mut lobby, 1, "Bea").unwrap();
        let ticket = lobby.member(guest).unwrap().ticket;
        lobby.seat_everybody();
        // The server has not noticed that the line is broken: nothing changes but the line.
        let same = back(&mut lobby, 2, ticket);
        assert_eq!((same.peer, same.slot), (guest, Some(SlotId(1))));
        assert_eq!(lobby.members.len(), 2);
        assert_eq!(lobby.driver(SlotId(1)).unwrap().0, link(2));
        assert_eq!(lobby.leave(link(1)), None, "the old line means nobody");
        // It has noticed.
        assert_eq!(lobby.leave(link(2)), Some(SlotId(1)));
        assert_eq!(back(&mut lobby, 3, ticket ^ 1).returns_to, None);
        assert_eq!(back(&mut lobby, 4, ticket).returns_to, Some(SlotId(1)));
        // The next match is a new one.
        lobby.leave(link(3));
        lobby.leave(link(4));
        lobby.clear_seats();
        assert_eq!(back(&mut lobby, 5, ticket).returns_to, None);
    }

    #[test]
    fn whoever_stays_becomes_the_leader_of_a_dedicated_server() {
        let mut lobby = lobby(false);
        let a = enter(&mut lobby, 1, "A").unwrap();
        let b = enter(&mut lobby, 2, "B").unwrap();
        assert_eq!(lobby.leader(), Some(a));
        lobby.leave(link(1));
        assert_eq!(lobby.leader(), Some(b));
        assert_ne!(
            enter(&mut lobby, 3, "C").unwrap(),
            a,
            "numbers are not used again at once"
        );
    }

    #[test]
    fn a_server_that_starts_by_itself_keeps_its_rules() {
        let settings = ServerSettings {
            autostart_players: 2,
            config: MatchConfig {
                seed: 7,
                ..default()
            },
            ..default()
        };
        let mut alone = Lobby::new(&settings, None);
        let first = enter(&mut alone, 1, "A").unwrap();
        alone.obey(first, LobbyCommand::SetConfig(MatchConfig::default()));
        alone.obey(first, LobbyCommand::Start(MatchConfig::default()));
        assert_eq!((alone.leader(), alone.order), (None, None));
        assert_eq!(alone.config.seed, 7);
        // In the game the host still leads.
        let hosted = Lobby::new(&settings, Some(("Ann".to_owned(), Loadout::default())));
        assert_eq!(hosted.leader(), Some(0));
    }

    #[test]
    fn nonsense_from_the_network_changes_nothing() {
        let mut lobby = lobby(true);
        let before = lobby.members[0].loadout.clone();
        lobby.obey(0, LobbyCommand::SetLoadout(vec![0xff; 300]));
        assert_eq!(lobby.members[0].loadout, before);
        lobby.obey(77, LobbyCommand::SetReady(true));
        assert!(!lobby.members[0].ready);
        lobby.obey(
            0,
            LobbyCommand::SetConfig(MatchConfig {
                minutes: f32::NAN,
                combatants: 255,
                ..default()
            }),
        );
        assert!(lobby.config.minutes.is_finite());
        assert!(usize::from(lobby.config.combatants) <= MAX_SLOTS);
    }
}
