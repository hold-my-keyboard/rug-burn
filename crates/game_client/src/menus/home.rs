//! The main menu.

use super::stage::{Stage, View};
use crate::flow::Go;
use crate::prefs::{PlayerBuild, Profile};
use crate::state::MenuPage;
use crate::ui::*;
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui_widgets::{Activate, observe};
use core_sim::brand;

const ASK_QUIT: u32 = 0x9_01;
/// Width of the buttons.
const WIDTH: f32 = 440.0;
/// Height of the letters in the logo.
const LETTERS: f32 = 184.0;

#[derive(Component)]
struct Home;

fn build(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    build: Res<PlayerBuild>,
    profile: Res<Profile>,
) {
    stage.view = View::Car;
    let ride = format!("{}'s {}", profile.name, build.0.shell.spec().name);
    commands.spawn((
        DespawnOnExit(MenuPage::Home),
        Home,
        screen(
            "Main menu",
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    ..default()
                },
                Pickable::IGNORE,
                children![
                    logo(),
                    grow(),
                    buttons(),
                    grow(),
                    (
                        Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                        children![
                            (
                                hint_bar(),
                                children![
                                    key_hint(HintAction::Navigate, "Move"),
                                    key_hint(HintAction::Confirm, "Select"),
                                ],
                            ),
                            (
                                SlideIn::from_right(0.35),
                                Node::default(),
                                children![price_tag(ride)]
                            ),
                        ],
                    ),
                ],
            ),
        ),
    ));
}

fn logo() -> impl Bundle {
    let [above, below] = brand::LOGO;
    (
        SlideIn::from_above(0.0),
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                Node {
                    margin: UiRect::left(px(16)),
                    ..default()
                },
                children![StickerText::new(brand::TAGLINE, 54.0).style(StickerStyle::Blue)],
            ),
            StickerText::new(above, LETTERS),
            (
                Node {
                    margin: UiRect::new(px(LETTERS * 0.3), px(0), px(LETTERS * -0.31), px(0)),
                    ..default()
                },
                children![StickerText::new(below, LETTERS)],
            ),
        ],
    )
}

fn buttons() -> impl Bundle {
    let entry = |delay: f32| {
        (
            SlideIn::from_left(delay),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    (
        Node {
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(space::M),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                entry(0.06),
                children![(
                    button(
                        ButtonSpec::new("Play")
                            .primary()
                            .big()
                            .icon(Icon::Flag)
                            .left()
                    ),
                    FocusFirst,
                    observe(|_: On<Activate>, mut page: ResMut<NextState<MenuPage>>| {
                        page.set(MenuPage::Setup);
                    }),
                )],
            ),
            (
                entry(0.12),
                children![(
                    button(
                        ButtonSpec::new("Multiplayer")
                            .blue()
                            .icon(Icon::People)
                            .left()
                    ),
                    observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                        go.write(Go::Lobby);
                    }),
                )],
            ),
            (
                entry(0.18),
                children![(
                    button(ButtonSpec::new("Garage").icon(Icon::Wrench).left()),
                    observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                        go.write(Go::Garage);
                    }),
                )],
            ),
            (
                entry(0.24),
                children![(
                    button(ButtonSpec::new("Settings").icon(Icon::Gear).left()),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.trigger(super::settings::Open);
                    }),
                )],
            ),
            (
                entry(0.30),
                children![(
                    button(ButtonSpec::new("Quit").icon(Icon::Exit).left()),
                    observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                        go.write(Go::Quit);
                    }),
                )],
            ),
        ],
    )
}

/// Escape could be a slip, so it asks; the button does not.
fn escape(mut commands: Commands, mut back: BackOf<Home>) {
    if back.pressed() {
        commands.spawn(confirm(
            "Leave the bedroom?",
            "The cars stay where they are.",
            "Quit",
            false,
            ASK_QUIT,
        ));
    }
}

fn answer(mut answers: MessageReader<ConfirmAnswer>, mut go: MessageWriter<Go>) {
    if answers.read().any(|a| a.tag == ASK_QUIT && a.accepted) {
        go.write(Go::Quit);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuPage::Home), build)
        .add_systems(Update, (escape, answer).run_if(in_state(MenuPage::Home)));
}
