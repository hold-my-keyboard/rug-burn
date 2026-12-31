//! After the match: the first three on a podium, everybody's numbers, and prizes nobody asked for.
//!
//! The numbers are copied into a [`Report`] of our own when the match ends. After that the match
//! itself can go away, and it does (`flow::session`): the room behind the podium is empty.

mod board;
mod podium;

use super::stage::{Stage, View};
use super::tags::{name_tag, tag_layer};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui_widgets::{Activate, observe};
use client_base::flow::{Go, Playing};
use client_base::state::MatchView;
use client_ui::*;
use core_sim::modes::TEAM_NAMES;
use core_sim::prelude::*;
use net_sync::NetCommand;

pub use podium::PODIUM;

/// How dark the ribbon under the line below the headline is.
const RIBBON: f32 = 0.78;

/// What the last match came to, and which seat was the player's.
#[derive(Resource, Clone, Debug, Default)]
pub struct Report(pub MatchResults, pub Option<SlotId>);

/// Keeps the numbers as soon as the match is decided.
fn take_down(
    results: Res<MatchResults>,
    me: Query<&Combatant, With<LocalPlayer>>,
    mut report: ResMut<Report>,
) {
    if results.is_changed() && !results.is_empty() {
        *report = Report(results.clone(), me.iter().next().map(|c| c.slot));
    }
}

/// How it went for the player, in one or two words.
fn verdict(report: &Report) -> (String, StickerStyle) {
    let Report(results, me) = report;
    let Some(seat) = me.and_then(|slot| results.seat(slot)) else {
        return ("FINISH".into(), StickerStyle::Title);
    };
    if results.has_teams {
        return match results.winning_team {
            Some(team) if team == seat.team => ("VICTORY".into(), StickerStyle::Title),
            Some(_) => ("DEFEAT".into(), StickerStyle::Alarm),
            None => ("A DRAW".into(), StickerStyle::Blue),
        };
    }
    match seat.place {
        1 => ("VICTORY".into(), StickerStyle::Title),
        2 => ("2ND PLACE".into(), StickerStyle::Blue),
        3 => ("3RD PLACE".into(), StickerStyle::Blue),
        place => (format!("{place}TH PLACE"), StickerStyle::Alarm),
    }
}

fn subtitle(results: &MatchResults) -> String {
    let time = format!(
        "{}:{:02}",
        results.seconds as u32 / 60,
        results.seconds as u32 % 60
    );
    let mut line = format!("{}, {time}", results.mode.label());
    if results.has_teams {
        let [a, b] = results.team_score;
        line += &format!("   {} {a} : {b} {}", TEAM_NAMES[0], TEAM_NAMES[1]);
    }
    if results.sudden_death {
        line += "   Sudden death";
    }
    line
}

fn build(
    mut commands: Commands,
    report: Res<Report>,
    playing: Res<Playing>,
    mut stage: ResMut<Stage>,
) {
    stage.view = View::Podium;
    let (word, style) = verdict(&report);
    let results = &report.0;

    commands
        .spawn((DespawnOnExit(MatchView::Results), tag_layer()))
        .with_children(|tags| {
            for (i, seat) in results.podium().iter().enumerate() {
                let shell = seat.loadout.shell.spec().name;
                let tint = if Some(seat.slot) == report.1 {
                    color::YELLOW
                } else {
                    color::PAPER
                };
                tags.spawn(name_tag(i, &seat.name, shell, tint));
            }
        });

    let online = !playing.is_offline();
    commands.spawn((
        DespawnOnExit(MatchView::Results),
        screen(
            "Results",
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    min_height: px(0),
                    row_gap: px(space::M),
                    ..default()
                },
                Pickable::IGNORE,
                children![
                    (
                        Node {
                            flex_grow: 1.0,
                            min_height: px(0),
                            column_gap: px(space::L),
                            ..default()
                        },
                        Pickable::IGNORE,
                        children![
                            (
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::SpaceBetween,
                                    ..default()
                                },
                                Pickable::IGNORE,
                                children![
                                    header(&word, style, subtitle(results)),
                                    board::awards(&report),
                                ],
                            ),
                            board::table(&report),
                        ],
                    ),
                    footer(online),
                ],
            ),
        ),
    ));
}

fn header(word: &str, style: StickerStyle, line: String) -> impl Bundle + use<> {
    (
        SlideIn::from_above(0.0),
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(space::S),
            ..default()
        },
        Pickable::IGNORE,
        children![
            StickerText::new(word, 128.0).style(style),
            // On a ribbon of its own: the letter blocks behind it would swallow the words.
            (
                Node {
                    padding: UiRect::axes(px(space::M), px(space::XS)),
                    border_radius: BorderRadius::all(px(radius::SMALL)),
                    ..default()
                },
                BackgroundColor(color::NIGHT.with_alpha(RIBBON)),
                Pickable::IGNORE,
                children![display(line, size::LABEL, color::WHITE)],
            ),
        ],
    )
}

fn footer(online: bool) -> impl Bundle {
    let (again, away) = if online {
        ("Back to the lobby", "Leave")
    } else {
        ("Rematch", "Main menu")
    };
    (
        SlideIn::from_below(0.2),
        Node {
            justify_content: JustifyContent::Center,
            column_gap: px(space::L),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                button(ButtonSpec::new(again).primary().big().icon(Icon::Flag)),
                FocusFirst,
                observe(
                    |_: On<Activate>,
                     playing: Res<Playing>,
                     mut say: MessageWriter<NetCommand>,
                     mut go: MessageWriter<Go>| {
                        let Playing::Solo(config) = &*playing else {
                            // Opens the room again. The server only listens to the host.
                            say.write(NetCommand::BackToLobby);
                            go.write(Go::Lobby);
                            return;
                        };
                        // The same rules, another shuffle.
                        go.write(Go::Match(MatchConfig {
                            seed: config.seed.wrapping_add(1),
                            ..config.clone()
                        }));
                    },
                ),
            ),
            (
                button(ButtonSpec::new(away).big().icon(Icon::House)),
                observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                    go.write(Go::Menu);
                }),
            ),
        ],
    )
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Report>()
        .add_systems(
            OnEnter(MatchView::Results),
            (build, podium::build, podium::paint),
        )
        .add_systems(Update, take_down.run_if(in_state(MatchView::Driving)));
}
