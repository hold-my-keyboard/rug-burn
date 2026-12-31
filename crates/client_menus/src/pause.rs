//! The pause screen. Offline the match stands still behind it, see `flow::session`.

use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui_widgets::{Activate, observe};
use client_base::flow::{Curtain, Go, Playing};
use client_base::input::{Action, Controls};
use client_base::state::{MatchView, PauseState};
use client_ui::{self as ui, *};
use core_sim::prelude::*;
use leafwing_input_manager::prelude::ActionState;
use net_sync::{NetCommand, NetInfo, NetMode};

/// Wide enough for "Back to the lobby" with its icon.
const WIDTH: f32 = 510.0;
/// The instruments at the lower edge can still be read: the menu stands in the middle of what this
/// much of the height leaves.
const INSTRUMENTS: f32 = 160.0;

const ASK_CALL_OFF: u32 = 0x9_03;
const ASK_CLOSE: u32 = 0x9_04;

#[derive(Component)]
struct PauseScreen;

fn build(
    mut commands: Commands,
    playing: Res<Playing>,
    config: Res<MatchConfig>,
    net: Res<NetInfo>,
) {
    let online = !playing.is_offline();
    let hosts = online && net.mode == NetMode::Host;
    let (what, leave) = match &*playing {
        Playing::TestDrive => ("Test drive".to_owned(), "Back to the garage"),
        Playing::Online => (
            format!("{}: the others drive on", config.mode.label()),
            if hosts {
                "Close the room"
            } else {
                "Leave the match"
            },
        ),
        _ => (config.mode.label().to_owned(), "Leave the match"),
    };
    commands
        .spawn((
            DespawnOnExit(PauseState::Paused),
            PauseScreen,
            GlobalZIndex(50),
            screen(
                "Pause",
                (
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        justify_content: JustifyContent::Center,
                        row_gap: px(space::L),
                        padding: UiRect::bottom(px(INSTRUMENTS)),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![
                        (
                            SlideIn::from_left(0.0),
                            Node::default(),
                            Pickable::IGNORE,
                            children![StickerText::new(
                                if online { "MENU" } else { "PAUSED" },
                                130.0
                            )],
                        ),
                        (
                            Node {
                                margin: UiRect::bottom(px(space::M)),
                                ..default()
                            },
                            children![(
                                ui::text(what, Face::Bold, size::LABEL, color::WHITE),
                                TextShadow {
                                    offset: Vec2::new(0.0, 3.0),
                                    color: color::INK,
                                },
                            )],
                        ),
                        buttons(&playing, hosts, leave),
                    ],
                ),
            ),
        ))
        .insert(BackgroundColor(color::DIM.with_alpha(0.55)));
}

fn buttons(playing: &Playing, hosts: bool, leave: &'static str) -> impl Bundle + use<> {
    let again = matches!(playing, Playing::Solo(_));
    let test_drive = *playing == Playing::TestDrive;
    (
        SlideIn::from_left(0.05),
        Node {
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(space::M),
            ..default()
        },
        Pickable::IGNORE,
        Children::spawn((
            Spawn((
                button(
                    ButtonSpec::new("Resume")
                        .primary()
                        .big()
                        .icon(Icon::Play)
                        .left(),
                ),
                FocusFirst,
                observe(
                    |_: On<Activate>, mut pause: ResMut<NextState<PauseState>>| {
                        pause.set(PauseState::Running);
                    },
                ),
            )),
            Spawn((
                button(ButtonSpec::new("Settings").icon(Icon::Gear).left()),
                observe(|_: On<Activate>, mut commands: Commands| {
                    commands.trigger(super::settings::Open);
                }),
            )),
            SpawnIter(
                again
                    .then(|| {
                        (
                            button(ButtonSpec::new("Start over").icon(Icon::Flag).left()),
                            observe(
                                |_: On<Activate>,
                                 playing: Res<Playing>,
                                 mut go: MessageWriter<Go>| {
                                    if let Playing::Solo(config) = &*playing {
                                        go.write(Go::Match(config.clone()));
                                    }
                                },
                            ),
                        )
                    })
                    .into_iter(),
            ),
            SpawnIter(
                hosts
                    .then(|| {
                        (
                            button(
                                ButtonSpec::new("Back to the lobby")
                                    .icon(Icon::People)
                                    .left(),
                            ),
                            observe(|_: On<Activate>, mut commands: Commands| {
                                commands.spawn(confirm(
                                    "End the match?",
                                    "Everybody goes back to the lobby.",
                                    "End the match",
                                    false,
                                    ASK_CALL_OFF,
                                ));
                            }),
                        )
                    })
                    .into_iter(),
            ),
            Spawn((
                button(ButtonSpec::new(leave).icon(Icon::Exit).left()),
                observe(
                    move |_: On<Activate>, mut commands: Commands, mut go: MessageWriter<Go>| {
                        if hosts {
                            commands.spawn(confirm(
                                "Close the room?",
                                "The match ends for everybody in it.",
                                "Close the room",
                                true,
                                ASK_CLOSE,
                            ));
                        } else {
                            go.write(if test_drive { Go::Garage } else { Go::Menu });
                        }
                    },
                ),
            )),
        )),
    )
}

/// What the host decided for everybody.
fn answer(
    mut answers: MessageReader<ConfirmAnswer>,
    mut say: MessageWriter<NetCommand>,
    mut go: MessageWriter<Go>,
) {
    for answer in answers.read().filter(|a| a.accepted) {
        match answer.tag {
            ASK_CALL_OFF => {
                say.write(NetCommand::BackToLobby);
            }
            ASK_CLOSE => {
                go.write(Go::Menu);
            }
            _ => {}
        }
    }
}

fn pause_key(controls: &Query<&ActionState<Action>, With<Controls>>) -> bool {
    controls
        .single()
        .is_ok_and(|actions| actions.just_pressed(&Action::Pause))
}

fn open(
    controls: Query<&ActionState<Action>, With<Controls>>,
    curtain: Res<Curtain>,
    mut next: ResMut<NextState<PauseState>>,
) {
    if curtain.is_open() && pause_key(&controls) {
        next.set(PauseState::Paused);
    }
}

fn close(
    controls: Query<&ActionState<Action>, With<Controls>>,
    mut back: BackOf<PauseScreen>,
    mut next: ResMut<NextState<PauseState>>,
) {
    let start = back.is_top() && pause_key(&controls);
    if back.pressed() || start {
        next.set(PauseState::Running);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(PauseState::Paused), build)
        .add_systems(
            Update,
            (
                open.run_if(in_state(PauseState::Running).and_then(in_state(MatchView::Driving))),
                (close, answer).run_if(in_state(PauseState::Paused)),
            ),
        );
}
