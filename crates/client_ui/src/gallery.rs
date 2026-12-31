//! Every widget of the kit on one screen: `rug_burn --scene ui`.
//!
//! It is the reference for how things look and the test bed for focus, keys and the gamepad.

use super::*;
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use client_base::state::AppState;

const CONFIRM_QUIT: u32 = 1;
/// A little smaller than a real headline, so that one of every colour and a tag fit into the row.
const HEADLINE: f32 = 76.0;

fn row_of(label: &str, widget: impl Bundle) -> impl Bundle {
    (
        Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(space::L),
            ..default()
        },
        children![self::label(label.to_owned()), widget],
    )
}

fn build(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(AppState::UiKit),
        screen(
            "UI kit",
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(space::L),
                    flex_grow: 1.0,
                    ..default()
                },
                children![header(), icons(), columns(), footer()],
            ),
        ),
    ));
}

fn header() -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(space::L),
            ..default()
        },
        children![
            StickerText::new("UI KIT", HEADLINE),
            StickerText::new("VICTORY", HEADLINE).style(StickerStyle::Mint),
            StickerText::new("WRECKED", HEADLINE).style(StickerStyle::Alarm),
            StickerText::new("ROUND 2", HEADLINE).style(StickerStyle::Blue),
            price_tag("TOY PACKAGE"),
        ],
    )
}

/// Every icon on paper.
fn icons() -> impl Bundle {
    (
        card_with(|node| {
            node.flex_direction = FlexDirection::Row;
            node.column_gap = px(space::S + space::XS);
        }),
        Children::spawn(SpawnIter(
            Icon::ALL
                .into_iter()
                .map(|which| icon(which, 34.0, color::INK)),
        )),
    )
}

fn columns() -> impl Bundle {
    (
        Node {
            column_gap: px(space::L),
            flex_grow: 1.0,
            align_items: AlignItems::Stretch,
            ..default()
        },
        children![buttons_card(), controls_card(), pages_card()],
    )
}

fn buttons_card() -> impl Bundle {
    (
        card_with(|node| {
            node.width = px(460);
            node.align_items = AlignItems::Stretch;
        }),
        children![
            heading("Buttons"),
            (
                button(ButtonSpec::new("Play").primary().big()),
                FocusFirst,
                observe(|_: On<Activate>, mut toasts: MessageWriter<Toast>| {
                    toasts.write(Toast::good("Primary pressed"));
                }),
            ),
            (
                button(ButtonSpec::new("Garage")),
                Tooltip::new("Paper buttons are the ordinary kind"),
                observe(|_: On<Activate>, mut toasts: MessageWriter<Toast>| {
                    toasts.write(Toast::info("Garage pressed"));
                }),
            ),
            button(ButtonSpec::new("Multiplayer").blue()),
            (
                button(ButtonSpec::new("Delete build").danger()),
                observe(|_: On<Activate>, mut commands: Commands| {
                    commands.spawn(confirm(
                        "Delete this build?",
                        "It will be gone for good. Stock builds cannot be deleted.",
                        "Delete",
                        true,
                        CONFIRM_QUIT,
                    ));
                }),
            ),
            (
                button(ButtonSpec::new("Not available")),
                InteractionDisabled,
                Tooltip::new("Needs two players"),
            ),
            (
                Node {
                    column_gap: px(space::M),
                    ..default()
                },
                children![
                    button(ButtonSpec::new("Small").small()),
                    button(ButtonSpec::new("Small").small().blue()),
                    button(ButtonSpec::new("Small").small().primary()),
                ],
            ),
        ],
    )
}

fn controls_card() -> impl Bundle {
    (
        card_with(|node| node.width = px(760)),
        children![
            heading("Controls"),
            row_of("Ray tracing", toggle(true)),
            row_of("Motion blur", toggle(false)),
            row_of(
                "Master volume",
                slider(
                    SliderSpec::new(0.0, 1.0, 0.8)
                        .percent()
                        .step(0.05)
                        .width(340.0)
                )
            ),
            row_of(
                "Frame limit",
                slider(SliderSpec::new(30.0, 240.0, 144.0).step(1.0).width(340.0))
            ),
            row_of(
                "Quality tier",
                stepper(&["Raster", "Baseline", "Recommended", "Extreme"], 2)
            ),
            row_of(
                "Bot skill",
                stepper(&["Rookie", "Regular", "Veteran", "Nightmare"], 1)
            ),
            divider(),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(space::S),
                    ..default()
                },
                children![label("Loading: Unfolding the rug"), progress_bar_demo()],
            ),
        ],
    )
}

fn progress_bar_demo() -> impl Bundle {
    (progress_bar(0.0), Demo)
}

/// The demo progress bar fills up, then starts over.
#[derive(Component)]
struct Demo;

fn fill_demo(time: Res<Time>, mut bars: Query<&mut Progress, With<Demo>>) {
    for mut bar in &mut bars {
        bar.value = (time.elapsed_secs() * 0.25).fract();
    }
}

fn pages_card() -> impl Bundle {
    (
        card_with(|node| node.flex_grow = 1.0),
        children![
            heading("Tabs and lists"),
            tabs(&["Weapons", "Paint", "Stats"], 0),
            (
                list_with(|node| node.height = px(330)),
                children![
                    list_row("Brickhouse", "Heavy hauler"),
                    list_row("Dustmite", "Light buggy"),
                    list_row("Zipline", "Street tuner"),
                    list_row("Mudpuppy", "Monster crawler"),
                    list_row("Gumball", "Medium tank"),
                    list_row("Forklift Fred", "Loader"),
                    list_row("Nightlight", "Hover skimmer"),
                    list_row("Paperweight", "Super heavy"),
                ],
            ),
            hazard_tape(30.0, 1200.0),
        ],
    )
}

fn footer() -> impl Bundle {
    (
        hint_bar(),
        children![
            key_hint(HintAction::Navigate, "Move"),
            key_hint(HintAction::Confirm, "Select"),
            key_hint(HintAction::Back, "Back"),
            key_hint(HintAction::Tabs, "Tabs"),
        ],
    )
}

fn answers(mut answers: MessageReader<ConfirmAnswer>, mut toasts: MessageWriter<Toast>) {
    for answer in answers.read() {
        if answer.tag == CONFIRM_QUIT {
            toasts.write(if answer.accepted {
                Toast::good("Deleted")
            } else {
                Toast::error("Cancelled: nothing was deleted")
            });
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::UiKit), build)
        .add_systems(
            Update,
            (fill_demo, answers).run_if(in_state(AppState::UiKit)),
        );
}
