//! The screens that need other players or a finished match, filled with made-up ones, so that they
//! can be looked at and photographed alone: `--page room` and `--page results`. Not in the game
//! people get.

use super::results::Report;
use bevy::prelude::*;
use client_base::flow::Go;
use client_base::prefs::PlayerBuild;
use client_base::state::MatchView;
use core_sim::modes::{Award, AwardKind, SeatStats};
use core_sim::prelude::*;
use net_sync::{LobbyPlayer, NetStatus};

const NAMES: [&str; 12] = [
    "Ada",
    "Bob",
    "Turbo Toni",
    "Mister Wobble",
    "Eve",
    "Sock Thief",
    "Captain Carpet",
    "Zed",
    "Lefty Loosey",
    "Nana",
    "Dust Bunny",
    "Max",
];

/// Five people are waiting, one of them not ready. The first is the player with the own car.
pub(super) fn show_room(world: &mut World) {
    let own = world.resource::<PlayerBuild>().0.shell;
    let players = Shell::ALL
        .into_iter()
        .zip(NAMES)
        .take(5)
        .enumerate()
        .map(|(i, (shell, name))| LobbyPlayer {
            name: name.to_owned(),
            shell: if i == 0 { own } else { shell },
            ready: i % 3 != 2,
            is_you: i == 0,
        })
        .collect();
    world.insert_resource(NetStatus::Lobby {
        is_host: true,
        config: MatchConfig::default(),
        players,
    });
}

/// A full match with everything in it, won by somebody else.
fn report(config: &MatchConfig) -> Report {
    let seats: Vec<SeatResult> = Shell::ALL
        .into_iter()
        .zip(NAMES)
        .enumerate()
        .map(|(i, (shell, name))| {
            let left = 12 - i as u16;
            SeatResult {
                place: i as u8 + 1,
                slot: SlotId(i as u8),
                name: name.to_owned(),
                team: (i % 2) as u8,
                is_bot: i != 1,
                loadout: Loadout::stock(shell),
                score: Score {
                    points: u32::from(left) * 12,
                    wrecks: left,
                    deaths: i as u16 / 2 + 2,
                    lap: 3,
                    finish: if i < 8 { i as u8 + 1 } else { 0 },
                    finish_time: 184.3 + i as f32 * 3.1,
                    best_lap: 58.2 + i as f32,
                    ..default()
                },
                stats: SeatStats {
                    damage_dealt: f32::from(left) * 131.0,
                    shots: 400,
                    hits: 30 + u32::from(left) * 9,
                    ..default()
                },
            }
        })
        .collect();
    let award = |kind, slot, line: &str| Award {
        kind,
        slot: SlotId(slot),
        line: line.to_owned(),
    };
    Report(
        MatchResults {
            mode: config.mode,
            has_teams: config.has_teams(),
            team_score: [31, 47],
            winner: (!config.has_teams()).then_some(SlotId(0)),
            winning_team: config.has_teams().then_some(1),
            sudden_death: false,
            seconds: 361.0,
            awards: vec![
                award(AwardKind::Nap, 9, "stood still for 48 seconds"),
                award(AwardKind::Flying, 1, "12.5 seconds in the air"),
                award(AwardKind::WorstAim, 7, "one shot in 23 hit something"),
                award(AwardKind::Carpet, 3, "2.1 km on carpet"),
                award(AwardKind::Grudge, 4, "wrecked Bob seven times"),
                award(AwardKind::Fire, 5, "burnt for 31 seconds"),
            ],
            seats,
        },
        Some(SlotId(1)),
    )
}

/// The results are waiting for the match to be there.
#[derive(Resource)]
struct Waiting(Report);

pub(super) fn show_results(
    config: MatchConfig,
    commands: &mut Commands,
    go: &mut MessageWriter<Go>,
) {
    commands.insert_resource(Waiting(report(&config)));
    go.write(Go::Match(config));
}

fn swap(
    waiting: Res<Waiting>,
    mut report: ResMut<Report>,
    mut next: ResMut<NextState<MatchView>>,
    mut commands: Commands,
) {
    *report = waiting.0.clone();
    next.set(MatchView::Results);
    commands.remove_resource::<Waiting>();
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        swap.run_if(resource_exists::<Waiting>.and_then(in_state(MatchView::Driving))),
    );
}
