//! Match setup: the rules on the left, a photo of the place on the right.
//!
//! The photo is a paper frame with nothing in it: the live scene behind shows through, filmed from
//! a spot that fits the mode (see [`View::Room`]).

use super::rules;
use super::stage::{Stage, View};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui_widgets::{Activate, observe};
use client_base::flow::Go;
use client_base::prefs::Profile;
use client_base::state::MenuPage;
use client_ui::{self as ui, *};

/// Width of the rules card.
const CARD: f32 = 960.0;
/// How dark the room is around the photo.
const DIM: f32 = 0.55;

#[derive(Component)]
struct Setup;

#[derive(Component)]
struct PhotoTitle;

#[derive(Component)]
struct PhotoLine;

fn build(mut commands: Commands, profile: Res<Profile>, mut stage: ResMut<Stage>) {
    stage.view = View::Room(profile.rules.mode);
    commands.spawn((
        DespawnOnExit(MenuPage::Setup),
        Setup,
        screen(
            "Match setup",
            (
                Node {
                    // The photo comes first, so that the card covers the shade around it.
                    flex_direction: FlexDirection::RowReverse,
                    column_gap: px(space::XL),
                    flex_grow: 1.0,
                    min_height: px(0),
                    ..default()
                },
                Pickable::IGNORE,
                children![right_side(&profile), left_side(&profile)],
            ),
        ),
    ));
}

fn left_side(profile: &Profile) -> impl Bundle + use<> {
    (
        SlideIn::from_left(0.0),
        Node {
            width: px(CARD),
            flex_direction: FlexDirection::Column,
            row_gap: px(space::M),
            min_height: px(0),
            ..default()
        },
        Pickable::IGNORE,
        children![
            StickerText::new("SET UP A MATCH", 84.0),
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
                        button(ButtonSpec::new("Back")),
                        observe(|_: On<Activate>, mut page: ResMut<NextState<MenuPage>>| {
                            page.set(MenuPage::Home);
                        }),
                    ),
                    (
                        hint_bar(),
                        children![
                            key_hint(HintAction::Navigate, "Move"),
                            key_hint(HintAction::Adjust, "Change"),
                            key_hint(HintAction::Back, "Back"),
                        ],
                    ),
                ],
            ),
        ],
    )
}

fn right_side(profile: &Profile) -> impl Bundle + use<> {
    (
        SlideIn::from_right(0.05),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(space::L),
            padding: UiRect::top(px(space::XL)),
            ..default()
        },
        Pickable::IGNORE,
        children![
            photo(profile),
            (
                button(ButtonSpec::new("Start").primary().big().icon(Icon::Flag)),
                FocusFirst,
                observe(
                    |_: On<Activate>, profile: Res<Profile>, mut go: MessageWriter<Go>| {
                        go.write(Go::Match(profile.rules.clone()));
                    },
                ),
            ),
        ],
    )
}

fn photo(profile: &Profile) -> impl Bundle + use<> {
    (
        Name::new("Photo"),
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(edge::HEAVY)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            ..default()
        },
        BorderColor::all(color::INK),
        // One very wide outline darkens everything around the photo.
        Outline::new(px(4200), px(0), color::DIM.with_alpha(DIM)),
        UiTransform::from_rotation(Rot2::degrees(1.2)),
        Pickable::IGNORE,
        children![
            (
                Node {
                    flex_grow: 1.0,
                    border: UiRect::new(px(26), px(26), px(26), px(0)),
                    ..default()
                },
                BorderColor::all(color::WHITE),
                Pickable::IGNORE,
            ),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(px(34), px(34), px(16), px(22)),
                    row_gap: px(space::XS),
                    ..default()
                },
                BackgroundColor(color::WHITE),
                Pickable::IGNORE,
                children![
                    (
                        PhotoTitle,
                        display(profile.rules.mode.label(), size::HEADING, color::INK)
                    ),
                    (
                        PhotoLine,
                        ui::text(
                            rules::summary(&profile.rules),
                            Face::Regular,
                            size::BODY,
                            color::INK_SOFT
                        )
                    ),
                ],
            ),
        ],
    )
}

/// The photo and its caption follow the rules.
fn follow_rules(
    profile: Res<Profile>,
    mut stage: ResMut<Stage>,
    mut title: Query<&mut Text, (With<PhotoTitle>, Without<PhotoLine>)>,
    mut line: Query<&mut Text, (With<PhotoLine>, Without<PhotoTitle>)>,
) {
    if !profile.is_changed() {
        return;
    }
    stage.view = View::Room(profile.rules.mode);
    for mut text in &mut title {
        text.0 = profile.rules.mode.label().to_owned();
    }
    for mut text in &mut line {
        text.0 = rules::summary(&profile.rules);
    }
}

fn leave(mut back: BackOf<Setup>, mut page: ResMut<NextState<MenuPage>>) {
    if back.pressed() {
        page.set(MenuPage::Home);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuPage::Setup), build)
        .add_systems(
            Update,
            (follow_rules, leave).run_if(in_state(MenuPage::Setup)),
        );
}
