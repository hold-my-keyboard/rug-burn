//! Host or join, and the wait for an answer.

use crate::rows::{group, row};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, observe};
use client_base::flow::Go;
use client_base::prefs::{NAME_LENGTH, Profile, clean_name};
use client_ui::{self as ui, *};
use net_sync::{DEFAULT_PORT, NetCommand, NetStatus};

const CARD: f32 = 900.0;
/// Longest address that can be typed: a long host name with a port.
const ADDRESS_LENGTH: usize = 80;

/// What went wrong last time. Empty and out of the way when nothing did.
#[derive(Component)]
pub(super) struct Trouble;

/// The page on the left of the car, with a card of `content` and `footer` below.
fn page(content: impl Bundle, footer: impl Bundle) -> impl Bundle {
    screen(
        "Multiplayer",
        (
            SlideIn::from_left(0.0),
            Node {
                width: px(CARD),
                flex_grow: 1.0,
                min_height: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(space::M),
                ..default()
            },
            Pickable::IGNORE,
            children![
                StickerText::new("MULTIPLAYER", 96.0).style(StickerStyle::Blue),
                content,
                grow(),
                footer,
            ],
        ),
    )
}

fn footer_row() -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// The first page.
pub(super) fn door(profile: &Profile) -> impl Bundle + use<> {
    page(
        (
            card(),
            children![
                trouble(),
                row(
                    "Your name",
                    "",
                    (
                        text_field(
                            FieldSpec::new(profile.name.clone())
                                .most(NAME_LENGTH)
                                .empty_hint("Player")
                                .clean(clean_name)
                        ),
                        observe(|ev: On<FieldEdited>, mut profile: ResMut<Profile>| {
                            if ev.how.is_finished() {
                                profile.name.clone_from(&ev.text);
                            }
                        }),
                    )
                ),
                divider(),
                group("Join a friend"),
                caption("Type the address your friend sees in their lobby."),
                (
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(space::M),
                        ..default()
                    },
                    children![
                        (
                            text_field(
                                FieldSpec::new(profile.last_address.clone())
                                    .wide(580.0)
                                    .most(ADDRESS_LENGTH)
                                    .empty_hint("192.168.1.20")
                                    .allowed(|c| c.is_ascii_graphic())
                            ),
                            FocusFirst,
                            observe(address_typed),
                        ),
                        (
                            button(
                                ButtonSpec::new("Join")
                                    .primary()
                                    .icon(Icon::Play)
                                    .wide(200.0)
                            ),
                            observe(
                                |_: On<Activate>,
                                 profile: Res<Profile>,
                                 toasts: MessageWriter<Toast>,
                                 say: MessageWriter<NetCommand>| {
                                    join(&profile, toasts, say)
                                },
                            ),
                        ),
                    ],
                ),
                divider(),
                group("Open a room"),
                (
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(space::M),
                        ..default()
                    },
                    children![
                        caption(format!(
                            "The game runs on this computer, on UDP port {DEFAULT_PORT}."
                        )),
                        (
                            button(
                                ButtonSpec::new("Host")
                                    .blue()
                                    .icon(Icon::House)
                                    .wide(200.0)
                            ),
                            observe(
                                |_: On<Activate>,
                                 profile: Res<Profile>,
                                 mut say: MessageWriter<NetCommand>| {
                                    say.write(NetCommand::SetName(profile.name.clone()));
                                    say.write(NetCommand::Host { port: DEFAULT_PORT });
                                },
                            ),
                        ),
                    ],
                ),
            ],
        ),
        (
            footer_row(),
            children![
                (
                    button(ButtonSpec::new("Back")),
                    observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                        go.write(Go::Menu);
                    }),
                ),
                (
                    hint_bar(),
                    children![
                        key_hint(HintAction::Navigate, "Move"),
                        key_hint(HintAction::Confirm, "Select"),
                        key_hint(HintAction::Back, "Back"),
                    ],
                ),
            ],
        ),
    )
}

/// Enter in the address joins at once.
fn address_typed(
    ev: On<FieldEdited>,
    mut profile: ResMut<Profile>,
    toasts: MessageWriter<Toast>,
    say: MessageWriter<NetCommand>,
) {
    if profile.last_address != ev.text {
        profile.last_address.clone_from(&ev.text);
    }
    if ev.how == Edited::Entered {
        join(&profile, toasts, say);
    }
}

fn join(profile: &Profile, mut toasts: MessageWriter<Toast>, mut say: MessageWriter<NetCommand>) {
    let address = profile.last_address.trim();
    if address.is_empty() {
        toasts.write(Toast::error("Type an address first"));
        return;
    }
    say.write(NetCommand::SetName(profile.name.clone()));
    say.write(NetCommand::Join {
        address: address.to_owned(),
    });
}

/// A red strip with the reason why the last attempt did not work.
fn trouble() -> impl Bundle {
    (
        Trouble,
        Node {
            display: Display::None,
            align_items: AlignItems::Center,
            column_gap: px(space::M),
            padding: UiRect::axes(px(space::M), px(space::S)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            ..default()
        },
        BackgroundColor(color::RED),
        BorderColor::all(color::INK),
        children![
            icon(Icon::Warning, 40.0, color::WHITE),
            (
                ui::text("", Face::Bold, size::BODY, color::WHITE),
                Node {
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    ..default()
                },
            ),
        ],
    )
}

pub(super) fn show_trouble(
    net: Res<NetStatus>,
    mut strips: Query<(&mut Node, &Children), With<Trouble>>,
    mut texts: Query<&mut Text>,
) {
    let reason = match &*net {
        NetStatus::Failed(reason) => reason.as_str(),
        _ => "",
    };
    for (mut node, children) in &mut strips {
        let display = if reason.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        for child in children.iter() {
            if let Ok(mut text) = texts.get_mut(child)
                && text.0 != reason
            {
                text.0 = reason.to_owned();
            }
        }
    }
}

/// Between "Join" and an answer. `again` when the line broke and the game tries to get back in.
pub(super) fn knocking(address: &str, again: bool) -> impl Bundle + use<> {
    let (title, words) = if again {
        (
            "The line broke",
            format!("Trying to get you back in. Asking {address} once more."),
        )
    } else {
        ("Knocking...", format!("Asking {address} to let you in."))
    };
    page(
        (
            card(),
            children![
                heading(title),
                body(words),
                (
                    button(ButtonSpec::new("Cancel").icon(Icon::Cross)),
                    FocusFirst,
                    observe(|_: On<Activate>, mut say: MessageWriter<NetCommand>| {
                        say.write(NetCommand::Leave);
                    }),
                ),
            ],
        ),
        (
            footer_row(),
            children![(hint_bar(), children![key_hint(HintAction::Back, "Cancel")],)],
        ),
    )
}

/// Shown to somebody who left the podium while the match is still open.
pub(super) fn early() -> impl Bundle {
    page(
        (
            card(),
            children![
                heading("The others are still at the podium"),
                body("The lobby opens again as soon as the host goes back to it."),
            ],
        ),
        (
            footer_row(),
            children![
                (
                    button(ButtonSpec::new("Leave").icon(Icon::Exit)),
                    FocusFirst,
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.spawn(super::leave_dialog(super::Role::default()));
                    }),
                ),
                (hint_bar(), children![key_hint(HintAction::Back, "Leave")]),
            ],
        ),
    )
}
