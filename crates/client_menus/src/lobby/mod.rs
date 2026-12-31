//! Playing with friends: the door, where a game is hosted or joined, and the room behind it, where
//! everybody waits for the start.
//!
//! What is on the screen follows [`NetStatus`]; the buttons only write [`NetCommand`]s.

mod door;
mod room;

use super::stage::{Stage, View};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use client_base::flow::Go;
use client_base::prefs::Profile;
use client_base::state::AppState;
use client_ui::*;
use core_sim::prelude::{MatchPhase, MatchState};
use net_sync::server::Doors;
use net_sync::{DEFAULT_PORT, NetCommand, NetInfo, NetMode, NetStatus};

/// Which of the pages is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// Host or join.
    Door,
    /// Waiting for an answer. `again` when the line broke and the game tries to get back in.
    Knocking {
        again: bool,
    },
    Room(Role),
    /// Back from the podium before everybody else: the match is still open on the server.
    Early,
}

/// What this player may do in the room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Role {
    /// Picks the rules and starts the match.
    leads: bool,
    /// The server runs in this game, so the room closes when this player leaves.
    hosts: bool,
}

impl Page {
    /// `None` while the match is already being opened.
    fn of(net: &NetStatus, info: &NetInfo, phase: MatchPhase, again: bool) -> Option<Self> {
        match net {
            NetStatus::Offline | NetStatus::Failed(_) => Some(Self::Door),
            NetStatus::Connecting { .. } => Some(Self::Knocking { again }),
            NetStatus::Lobby { is_host, .. } => Some(Self::Room(Role {
                leads: *is_host,
                hosts: info.mode == NetMode::Host,
            })),
            NetStatus::InMatch { .. } => (phase == MatchPhase::Over).then_some(Self::Early),
        }
    }
}

/// On the root of the open page.
#[derive(Component)]
struct Open(Page);

const ASK_LEAVE: u32 = 0x9_02;

/// The line to the server broke, and the game knocks again by itself. Whoever was thrown out of a match
/// wants to read why.
#[derive(Resource, Default)]
struct LineBroke(bool);

/// Runs on every screen: most lines break in the middle of a match. Somebody who knocks for the first
/// time was not inside a moment ago.
fn notice_a_broken_line(
    net: Res<NetStatus>,
    mut broke: ResMut<LineBroke>,
    mut was_inside: Local<bool>,
) {
    let knocking = matches!(*net, NetStatus::Connecting { .. });
    broke.0 = knocking && (broke.0 || *was_inside);
    *was_inside = matches!(*net, NetStatus::Lobby { .. } | NetStatus::InMatch { .. });
}

fn turn_page(
    mut commands: Commands,
    net: Res<NetStatus>,
    broke: Res<LineBroke>,
    info: Res<NetInfo>,
    doors: Option<Res<Doors>>,
    state: Res<MatchState>,
    profile: Res<Profile>,
    open: Query<(Entity, &Open)>,
    over: Query<Entity, Or<(With<room::RulesPanel>, With<UiModal>)>>,
    mut stage: ResMut<Stage>,
    mut say: MessageWriter<NetCommand>,
) {
    let Some(page) = Page::of(&net, &info, state.phase, broke.0) else {
        return;
    };
    let mut there = false;
    for (root, Open(now)) in &open {
        if *now == page {
            there = true;
            continue;
        }
        commands.entity(root).despawn();
        // The rules, or the question whether to leave, belong to the page that goes: the server may
        // have gone away under them.
        for panel in &over {
            commands.entity(panel).try_despawn();
        }
    }
    if there {
        return;
    }
    let mut root = commands.spawn((DespawnOnExit(AppState::Lobby), Open(page)));
    stage.view = View::Car;
    match page {
        Page::Door => {
            root.insert(door::door(&profile));
        }
        Page::Knocking { again } => {
            let NetStatus::Connecting { address } = &*net else {
                return;
            };
            root.insert(door::knocking(address, again));
        }
        Page::Room(role) => {
            stage.view = View::LineUp;
            let port = doors.map_or(DEFAULT_PORT, |doors| doors.port);
            root.insert(room::room(role, port));
            if role.leads {
                say.write(NetCommand::SetConfig(profile.rules.clone()));
                say.write(NetCommand::SetReady(true));
            }
        }
        Page::Early => {
            root.insert(door::early());
        }
    }
}

fn back(
    mut back: BackOf<Open>,
    open: Query<&Open>,
    mut go: MessageWriter<Go>,
    mut say: MessageWriter<NetCommand>,
    mut commands: Commands,
) {
    if !back.pressed() {
        return;
    }
    match open.iter().next().map(|o| o.0) {
        Some(Page::Room(role)) => {
            commands.spawn(leave_dialog(role));
        }
        Some(Page::Early) => {
            commands.spawn(leave_dialog(Role::default()));
        }
        Some(Page::Knocking { .. }) => {
            say.write(NetCommand::Leave);
        }
        Some(Page::Door) | None => {
            go.write(Go::Menu);
        }
    }
}

fn leave_dialog(role: Role) -> impl Bundle {
    let (what, action) = if role.hosts {
        ("The room closes for everybody in it.", "Close the room")
    } else {
        ("The others stay and play.", "Leave")
    };
    confirm("Leave the lobby?", what, action, role.hosts, ASK_LEAVE)
}

fn answer(mut answers: MessageReader<ConfirmAnswer>, mut say: MessageWriter<NetCommand>) {
    if answers.read().any(|a| a.tag == ASK_LEAVE && a.accepted) {
        say.write(NetCommand::Leave);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<LineBroke>()
        .add_plugins(room::plugin)
        .add_systems(
            Update,
            (
                notice_a_broken_line,
                (turn_page, back, answer).run_if(in_state(AppState::Lobby)),
            )
                .chain(),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_falls_out_of_a_match_reads_that_the_line_broke() {
        let mut app = App::new();
        app.init_resource::<LineBroke>()
            .add_systems(Update, notice_a_broken_line);
        let mut broke = |status: NetStatus| {
            app.insert_resource(status);
            app.update();
            app.world().resource::<LineBroke>().0
        };
        let knocking = || NetStatus::Connecting {
            address: "big-pc".into(),
        };
        let playing = || NetStatus::InMatch {
            ping_ms: 20.0,
            rollbacks: 0.0,
        };
        assert!(!broke(knocking()), "the first knock");
        assert!(!broke(playing()));
        assert!(broke(knocking()), "thrown out");
        assert!(broke(knocking()), "still trying");
        assert!(!broke(playing()), "back in");
        assert!(!broke(NetStatus::Offline), "left");
        assert!(!broke(knocking()), "and knocks somewhere else");
    }
}
