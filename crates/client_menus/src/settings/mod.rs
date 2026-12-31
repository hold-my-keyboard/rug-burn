//! The settings: a panel over the main menu or the pause screen.
//!
//! Trigger [`Open`] to show it. It covers the left side only, so that the scene on the right shows
//! what a change does while it is made. Every row writes straight into its resource in
//! [`prefs`](crate::prefs), which applies and saves it; there is nothing to confirm.

mod controls;
mod driving;
mod picture;
mod player;
mod screen_page;
mod sound;

use super::rows::{Help, Refill};
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ScrollArea, observe};
use client_base::flow::Curtain;
use client_base::input::Listening;
use client_base::state::{AppState, PauseState};
use client_ui::{self as ui, *};

/// Opens the settings.
#[derive(Event, Clone, Copy, Debug)]
pub struct Open;

/// Width of the panel in design pixels. The tabs need 1036 of them, and the card has its padding.
const WIDTH: f32 = 1120.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Driving,
    Picture,
    Screen,
    Sound,
    Controls,
    Player,
}

impl Page {
    const ALL: [Self; 6] = [
        Self::Driving,
        Self::Picture,
        Self::Screen,
        Self::Sound,
        Self::Controls,
        Self::Player,
    ];

    /// The page with that label, in capitals or not.
    pub(super) fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|page| page.label().eq_ignore_ascii_case(name))
    }

    fn label(self) -> &'static str {
        match self {
            Self::Driving => "Driving",
            Self::Picture => "Picture",
            Self::Screen => "Screen",
            Self::Sound => "Sound",
            Self::Controls => "Controls",
            Self::Player => "Player",
        }
    }

    /// Stands in the line at the bottom until a row has the focus.
    fn about(self) -> &'static str {
        match self {
            Self::Driving => {
                "How every car drives, how much the game helps you, and where the camera sits. \
                 Online all cars drive the usual way."
            }
            Self::Picture => {
                "How good the room looks, and how hard the graphics card works for it."
            }
            Self::Screen => "The window, and how many pictures it shows in a second.",
            Self::Sound => "How loud everything is. You hear a change at once.",
            Self::Controls => "How mouse and gamepad answer, and which key does what.",
            Self::Player => "Your name, and what is on the screen while you drive.",
        }
    }
}

/// The page that was open last.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct OpenPage(pub(super) Page);

#[derive(Component)]
struct Panel;

/// Holds the rows of the open page.
#[derive(Component)]
struct Rows;

#[derive(Component)]
struct HelpLine;

#[derive(Component)]
struct Speed;

/// Builds the rows of the open page again: something else on it depends on what changed.
#[derive(Event, Clone, Copy, Debug)]
struct Rebuild;

fn open(
    _: On<Open>,
    mut commands: Commands,
    page: Res<OpenPage>,
    panels: Query<(), With<Panel>>,
    curtain: Res<Curtain>,
) {
    if !panels.is_empty() || !curtain.lets_see() {
        return;
    }
    let labels: Vec<&str> = Page::ALL.iter().map(|p| p.label()).collect();
    let index = Page::ALL.iter().position(|p| *p == page.0).unwrap_or(0);
    commands
        .spawn((
            Panel,
            screen(
                "Settings",
                (
                    SlideIn::from_left(0.0),
                    Node {
                        width: px(WIDTH),
                        flex_grow: 1.0,
                        min_height: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(space::M),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![
                        header(),
                        (
                            card_with(|node| {
                                node.flex_grow = 1.0;
                                node.min_height = px(0);
                            }),
                            children![
                                (tabs(&labels, index), observe(turn_page)),
                                (
                                    Rows,
                                    ScrollArea,
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(space::M),
                                        flex_grow: 1.0,
                                        min_height: px(0),
                                        overflow: Overflow::scroll_y(),
                                        padding: UiRect::new(px(8), px(20), px(8), px(12)),
                                        ..default()
                                    },
                                ),
                                more_below(),
                                divider(),
                                (
                                    HelpLine,
                                    ui::text(
                                        "",
                                        Face::Regular,
                                        size::CAPTION + 2.0,
                                        color::INK_SOFT
                                    ),
                                    Node {
                                        min_height: px(56),
                                        ..default()
                                    },
                                ),
                            ],
                        ),
                        footer(),
                    ],
                ),
            ),
            GlobalZIndex(60),
        ))
        .insert(NavScope::PANEL);
}

fn header() -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        Pickable::IGNORE,
        children![
            StickerText::new("SETTINGS", 84.0),
            (
                Speed,
                display("", size::LABEL, color::WHITE),
                TextShadow {
                    offset: Vec2::new(0.0, 3.0),
                    color: color::INK,
                },
            ),
        ],
    )
}

fn footer() -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            margin: UiRect::top(px(space::S)),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                hint_bar(),
                children![
                    key_hint(HintAction::Navigate, "Move"),
                    key_hint(HintAction::Adjust, "Change"),
                    key_hint(HintAction::Back, "Done"),
                ],
            ),
            (
                button(ButtonSpec::new("Done").primary().icon(Icon::Tick)),
                observe(
                    |_: On<Activate>,
                     mut commands: Commands,
                     panels: Query<Entity, With<Panel>>| {
                        for panel in &panels {
                            commands.entity(panel).despawn();
                        }
                    }
                ),
            ),
        ],
    )
}

fn turn_page(ev: On<TabChanged>, mut page: ResMut<OpenPage>, mut commands: Commands) {
    if let Some(chosen) = Page::ALL.get(ev.index) {
        page.0 = *chosen;
        commands.trigger(Rebuild);
    }
}

/// Takes the old rows away and asks the open page for new ones.
fn rebuild(
    _: On<Rebuild>,
    mut commands: Commands,
    rows: Query<Entity, With<Rows>>,
    page: Res<OpenPage>,
    mut refill: Refill,
) {
    let Ok(list) = rows.single() else {
        return;
    };
    refill.empty(list, &mut commands);
    match page.0 {
        Page::Driving => commands.run_system_cached_with(driving::build, list),
        Page::Picture => commands.run_system_cached_with(picture::build, list),
        Page::Screen => commands.run_system_cached_with(screen_page::build, list),
        Page::Sound => commands.run_system_cached_with(sound::build, list),
        Page::Controls => commands.run_system_cached_with(controls::build, list),
        Page::Player => commands.run_system_cached_with(player::build, list),
    }
}

/// The line at the bottom explains the row that has the focus, or else the page.
fn explain(
    focus: Res<bevy::input_focus::InputFocus>,
    page: Res<OpenPage>,
    help: Query<&Help>,
    parents: Query<&ChildOf>,
    mut line: Query<&mut Text, With<HelpLine>>,
) {
    let Ok(mut text) = line.single_mut() else {
        return;
    };
    let words = focus
        .get()
        .and_then(|now| {
            std::iter::once(now)
                .chain(parents.iter_ancestors(now))
                .find_map(|e| help.get(e).ok())
        })
        .map_or(page.0.about(), |help| help.0.as_ref());
    if text.0 != words {
        text.0 = words.to_owned();
    }
}

/// What the settings cost: frames per second, averaged.
fn show_speed(diagnostics: Res<DiagnosticsStore>, mut line: Query<&mut Text, With<Speed>>) {
    let Ok(mut text) = line.single_mut() else {
        return;
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.average());
    let words = fps.map_or(String::new(), |fps| format!("{fps:.0} FPS"));
    if text.0 != words {
        text.0 = words;
    }
}

fn close(mut commands: Commands, mut back: BackOf<Panel>, panels: Query<Entity, With<Panel>>) {
    if back.pressed() {
        for panel in &panels {
            commands.entity(panel).despawn();
        }
    }
}

/// The scene behind is going away, and the panel with it.
fn leave(
    mut commands: Commands,
    mut listening: ResMut<Listening>,
    panels: Query<Entity, With<Panel>>,
) {
    listening.cancel();
    for panel in &panels {
        commands.entity(panel).despawn();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<OpenPage>()
        .add_plugins(controls::plugin)
        .add_observer(open)
        .add_observer(rebuild)
        .add_systems(
            Update,
            (explain, show_speed, close).run_if(any_with_component::<Panel>),
        )
        .add_systems(OnExit(AppState::Menu), leave)
        .add_systems(OnExit(PauseState::Paused), leave)
        .add_systems(OnExit(AppState::Match), leave);
}
