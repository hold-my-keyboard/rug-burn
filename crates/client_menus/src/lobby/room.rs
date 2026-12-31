//! Everybody who is in, what will be played, and the start.

use super::{Open, Page, Role, leave_dialog};
use crate::rules;
use crate::stage::{Stage, View};
use crate::tags::{name_tag, tag_layer};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui::Selected;
use bevy::ui_widgets::{Activate, ScrollArea, observe};
use client_base::flow::Go;
use client_base::prefs::Profile;
use client_base::state::AppState;
use client_ui::{self as ui, *};
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use net_sync::{DEFAULT_PORT, LobbyPlayer, NetCommand, NetStatus};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

const WIDTH: f32 = 640.0;
const RULES_WIDTH: f32 = 1010.0;

#[derive(Component)]
struct Count;

/// Holds a line for every player.
#[derive(Component)]
struct Players;

#[derive(Component)]
struct ModePicture;

#[derive(Component)]
struct ModeName;

#[derive(Component)]
struct RulesLine;

/// "Waiting for Ada and Bob".
#[derive(Component)]
struct WaitingFor;

#[derive(Component)]
struct ReadyButton;

/// Holds the name tags over the cars.
#[derive(Component)]
struct Tags;

/// The host's panel for the rules.
#[derive(Component)]
pub(super) struct RulesPanel;

/// This computer's address in the local network. Nothing is sent: connecting a UDP socket only
/// asks the system which way it would go.
fn own_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(10, 255, 255, 255), 9)).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_loopback() && !address.is_unspecified()).then_some(address)
}

/// The room for somebody with this role. If it is on this computer, friends come in at `port`.
pub(super) fn room(role: Role, port: u16) -> impl Bundle {
    screen(
        "Lobby",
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
            Children::spawn((
                Spawn(StickerText::new("LOBBY", 96.0).style(StickerStyle::Blue)),
                Spawn((
                    card_with(|node| {
                        node.flex_grow = 1.0;
                        node.min_height = px(0);
                    }),
                    children![who(), divider(), what(role.leads)],
                )),
                Spawn(start(role.leads)),
                SpawnIter(role.hosts.then(|| address(port)).into_iter()),
                Spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![
                        (
                            button(ButtonSpec::new("Leave").icon(Icon::Exit)),
                            observe(
                                |_: On<Activate>, open: Query<&Open>, mut commands: Commands| {
                                    for Open(page) in &open {
                                        if let Page::Room(role) = page {
                                            commands.spawn(leave_dialog(*role));
                                        }
                                    }
                                }
                            ),
                        ),
                        (
                            button(ButtonSpec::new("Garage").icon(Icon::Wrench)),
                            observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                                go.write(Go::Garage);
                            }),
                        ),
                    ],
                )),
            )),
        ),
    )
}

/// The list of players. It takes the height that is left.
fn who() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            min_height: px(0),
            row_gap: px(space::S),
            ..default()
        },
        children![
            (
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(space::M),
                    ..default()
                },
                children![icon(Icon::People, 38.0, color::INK), (Count, label("")),],
            ),
            (
                Players,
                ScrollArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(space::S),
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ),
        ],
    )
}

/// The rules, and for whoever leads the way to change them.
fn what(leads: bool) -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(space::M),
            flex_shrink: 0.0,
            ..default()
        },
        Children::spawn((
            Spawn((ModePicture, Node::default())),
            Spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    ..default()
                },
                children![
                    (ModeName, display("", size::LABEL, color::INK)),
                    (RulesLine, caption("")),
                ],
            )),
            SpawnIter(
                leads
                    .then(|| {
                        (
                            button(ButtonSpec::new("Change").small()),
                            observe(open_rules),
                        )
                    })
                    .into_iter(),
            ),
        )),
    )
}

fn start(leads: bool) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(space::S),
            margin: UiRect::top(px(space::S)),
            ..default()
        },
        Pickable::IGNORE,
        Children::spawn((
            SpawnIter(
                leads
                    .then(|| {
                        (
                        button(ButtonSpec::new("Start").primary().big().icon(Icon::Flag)),
                        FocusFirst,
                        observe(
                            |_: On<Activate>,
                             profile: Res<Profile>,
                             mut say: MessageWriter<NetCommand>| {
                                say.write(NetCommand::Start(profile.rules.clone()));
                            },
                        ),
                    )
                    })
                    .into_iter(),
            ),
            SpawnIter(
                (!leads)
                    .then(|| {
                        (
                            ReadyButton,
                            button(ButtonSpec::new("Ready").primary().big().icon(Icon::Tick)),
                            FocusFirst,
                            observe(
                                |_: On<Activate>,
                                 net: Res<NetStatus>,
                                 mut say: MessageWriter<NetCommand>| {
                                    say.write(NetCommand::SetReady(!you_are_ready(&net)));
                                },
                            ),
                        )
                    })
                    .into_iter(),
            ),
            Spawn((
                WaitingFor,
                ui::text("", Face::Bold, size::BODY, color::WHITE),
                // Clear of the shadow and the focus ring of the big button above.
                Node {
                    margin: UiRect::top(px(space::M)),
                    ..default()
                },
                TextShadow {
                    offset: Vec2::new(0.0, 3.0),
                    color: color::INK,
                },
            )),
        )),
    )
}

/// What friends have to type. The usual port goes without saying.
fn to_type(ip: IpAddr, port: u16) -> String {
    if port == DEFAULT_PORT {
        ip.to_string()
    } else {
        SocketAddr::new(ip, port).to_string()
    }
}

/// Where the room is, and a button that copies it for a message to the friends.
fn address(port: u16) -> impl Bundle {
    let place = own_address().map(|ip| to_type(ip, port));
    let words = match &place {
        Some(place) => format!("Friends join at {place}"),
        None => format!("No network found. The port is {port}"),
    };
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(space::M),
            ..default()
        },
        Pickable::IGNORE,
        Children::spawn((
            Spawn(price_tag(words)),
            SpawnIter(place.map(copy_button).into_iter()),
        )),
    )
}

fn copy_button(place: String) -> impl Bundle {
    (
        button(ButtonSpec::new("Copy").small().icon(Icon::Copy)),
        observe(
            move |_: On<Activate>,
                  mut clipboard: ClipboardAccess,
                  mut toasts: MessageWriter<Toast>| {
                toasts.write(if clipboard.copy(&place) {
                    Toast::good("Address copied")
                } else {
                    Toast::error("The clipboard is not available")
                });
            },
        ),
    )
}

fn you_are_ready(net: &NetStatus) -> bool {
    match net {
        NetStatus::Lobby { players, .. } => players.iter().any(|p| p.is_you && p.ready),
        _ => false,
    }
}

fn player_line(player: &LobbyPlayer) -> impl Bundle + use<> {
    let (sign, tint) = if player.ready {
        (Icon::Tick, color::MINT)
    } else {
        (Icon::Clock, color::PAPER_DIM)
    };
    (
        Node {
            height: px(52),
            align_items: AlignItems::Center,
            column_gap: px(space::M),
            padding: UiRect::horizontal(px(space::S + space::XS)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(if player.is_you {
            color::YELLOW
        } else {
            color::PAPER_DIM.with_alpha(0.45)
        }),
        children![
            (
                Node {
                    width: px(36),
                    height: px(36),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(edge::THIN)),
                    border_radius: BorderRadius::all(px(18)),
                    ..default()
                },
                BackgroundColor(tint),
                BorderColor::all(color::INK),
                children![icon(sign, 24.0, color::INK)],
            ),
            (
                Node {
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    min_width: px(0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                children![label(player.name.clone())],
            ),
            caption(player.shell.spec().name),
        ],
    )
}

/// "Ada", "Ada and Bob", "Ada, Bob and 3 more".
fn names(waiting: &[&str]) -> String {
    match waiting {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [one, two] => format!("{one} and {two}"),
        [one, two, more @ ..] => format!("{one}, {two} and {} more", more.len()),
    }
}

/// "3 of 12 players". Nothing while the server has not told who is there.
fn head_count(players: &[LobbyPlayer]) -> String {
    if players.is_empty() {
        String::new()
    } else {
        format!("{} of {MAX_SLOTS} players", players.len())
    }
}

/// Whom the start waits for. Nothing while the server has not told who is there.
fn missing(players: &[LobbyPlayer], is_host: bool) -> String {
    let waiting: Vec<&str> = players
        .iter()
        .filter(|p| !p.ready)
        .map(|p| if p.is_you { "you" } else { p.name.as_str() })
        .collect();
    if players.is_empty() {
        String::new()
    } else if !waiting.is_empty() {
        format!("Waiting for {}", names(&waiting))
    } else if is_host {
        "Everybody is ready".to_owned()
    } else {
        "The host can start now".to_owned()
    }
}

/// Writes what the server says about the room onto the screen.
fn follow(
    net: Res<NetStatus>,
    profile: Res<Profile>,
    mut shown: Local<Option<(Vec<LobbyPlayer>, MatchConfig)>>,
    lists: Query<Entity, With<Players>>,
    added: Query<(), Added<Players>>,
    tags: Query<Entity, With<Tags>>,
    pictures: Query<Entity, With<ModePicture>>,
    ready: Query<Entity, With<ReadyButton>>,
    mut texts: Query<(
        &mut Text,
        Has<Count>,
        Has<ModeName>,
        Has<RulesLine>,
        Has<WaitingFor>,
    )>,
    mut commands: Commands,
) {
    let NetStatus::Lobby {
        is_host,
        config,
        players,
    } = &*net
    else {
        return;
    };
    // The host sees their own choice at once, not when it comes back from the server.
    let rules = if *is_host { &profile.rules } else { config };
    let now = (players.clone(), rules.clone());
    if added.is_empty() && shown.as_ref() == Some(&now) {
        return;
    }
    *shown = Some(now);

    for list in &lists {
        commands
            .entity(list)
            .despawn_related::<Children>()
            .with_children(|rows| {
                for player in players {
                    rows.spawn(player_line(player));
                }
            });
    }
    for picture in &pictures {
        commands
            .entity(picture)
            .despawn_related::<Children>()
            .with_child(icon(rules::mode_icon(rules.mode), 56.0, color::INK));
    }
    for button in &ready {
        if you_are_ready(&net) {
            commands.entity(button).insert(Selected);
        } else {
            commands.entity(button).remove::<Selected>();
        }
    }
    for root in &tags {
        commands.entity(root).despawn();
    }
    commands
        .spawn((Tags, DespawnOnExit(AppState::Lobby), tag_layer()))
        .with_children(|tags| {
            for (i, player) in players.iter().enumerate() {
                let tint = if player.ready {
                    color::MINT
                } else {
                    color::PAPER
                };
                tags.spawn(name_tag(i, &player.name, player.shell.spec().name, tint));
            }
        });

    let count = head_count(players);
    let line = rules::summary(rules);
    for (mut text, is_count, is_mode, is_rules, is_waiting) in &mut texts {
        let words = if is_count {
            count.clone()
        } else if is_mode {
            rules.mode.label().to_owned()
        } else if is_rules {
            line.clone()
        } else if is_waiting {
            missing(players, *is_host)
        } else {
            continue;
        };
        if text.0 != words {
            text.0 = words;
        }
    }
}

fn open_rules(
    _: On<Activate>,
    profile: Res<Profile>,
    panels: Query<(), With<RulesPanel>>,
    mut stage: ResMut<Stage>,
    mut commands: Commands,
) {
    if !panels.is_empty() {
        return;
    }
    stage.view = View::Room(profile.rules.mode);
    commands
        .spawn((
            RulesPanel,
            DespawnOnExit(AppState::Lobby),
            GlobalZIndex(60),
            screen(
                "Rules",
                (
                    SlideIn::from_left(0.0),
                    Node {
                        width: px(RULES_WIDTH),
                        flex_grow: 1.0,
                        min_height: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(space::M),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![
                        StickerText::new("THE RULES", 84.0),
                        (
                            card_with(|node| {
                                node.flex_grow = 1.0;
                                node.min_height = px(0);
                            }),
                            children![rules::panel(&profile.rules)],
                        ),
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
                                         panels: Query<Entity, With<RulesPanel>>,
                                         mut stage: ResMut<Stage>,
                                         mut commands: Commands| {
                                            close(&panels, &mut stage, &mut commands);
                                        }
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ),
        ))
        .insert(NavScope::PANEL);
}

fn close(panels: &Query<Entity, With<RulesPanel>>, stage: &mut Stage, commands: &mut Commands) {
    for panel in panels {
        commands.entity(panel).despawn();
    }
    stage.view = View::LineUp;
}

/// Tells the server about new rules and shows the place they are about.
fn send_rules(
    profile: Res<Profile>,
    mut last: Local<Option<MatchConfig>>,
    mut back: BackOf<RulesPanel>,
    panels: Query<Entity, With<RulesPanel>>,
    mut stage: ResMut<Stage>,
    mut say: MessageWriter<NetCommand>,
    mut commands: Commands,
) {
    if panels.is_empty() {
        *last = Some(profile.rules.clone());
        return;
    }
    if back.pressed() {
        close(&panels, &mut stage, &mut commands);
        return;
    }
    if last.as_ref() != Some(&profile.rules) {
        *last = Some(profile.rules.clone());
        stage.view = View::Room(profile.rules.mode);
        say.write(NetCommand::SetConfig(profile.rules.clone()));
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (follow, send_rules, super::door::show_trouble).run_if(in_state(AppState::Lobby)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friends_only_type_a_port_that_is_not_the_usual_one() {
        let home = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
        assert_eq!(to_type(home, DEFAULT_PORT), "192.168.1.20");
        assert_eq!(to_type(home, 7000), "192.168.1.20:7000");
        let six = IpAddr::V6(std::net::Ipv6Addr::LOCALHOST);
        assert_eq!(to_type(six, 7000), "[::1]:7000");
    }

    #[test]
    fn nothing_is_claimed_before_the_server_has_spoken() {
        assert_eq!(head_count(&[]), "");
        assert_eq!(missing(&[], true), "");
        assert_eq!(missing(&[], false), "");
        let player = |name: &str, ready, is_you| LobbyPlayer {
            name: name.into(),
            shell: Shell::Skiff,
            ready,
            is_you,
        };
        let mut room = vec![player("Ada", true, false), player("Bob", false, true)];
        assert_eq!(head_count(&room), format!("2 of {MAX_SLOTS} players"));
        assert_eq!(missing(&room, false), "Waiting for you");
        room[1].ready = true;
        assert_eq!(missing(&room, false), "The host can start now");
        assert_eq!(missing(&room, true), "Everybody is ready");
    }

    #[test]
    fn names_read_like_a_sentence() {
        assert_eq!(names(&["Ada"]), "Ada");
        assert_eq!(names(&["Ada", "Bob"]), "Ada and Bob");
        assert_eq!(names(&["Ada", "Bob", "Eve", "Max"]), "Ada, Bob and 2 more");
    }
}
