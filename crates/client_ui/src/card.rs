//! Paper cards, hazard tape, price tags and the little shapes drawn from plain nodes.

use super::nav::Focusable;
use super::skin::Skin;
use super::theme::{self, Face, color, edge, radius, size, space};
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, LinearGradient};
use bevy::ui_widgets::Button;

/// A paper panel: cream, thick ink edge, hard shadow like a cut-out sticker. Add `children![]`.
/// Lays its content out as a column with the usual padding.
pub fn card() -> impl Bundle {
    card_with(|_| {})
}

/// A [`card`] whose layout is adjusted first: `card_with(|node| node.width = px(520))`.
pub fn card_with(adjust: impl FnOnce(&mut Node)) -> impl Bundle {
    let mut node = Node {
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(px(space::L)),
        row_gap: px(space::M),
        border: UiRect::all(px(edge::HEAVY)),
        border_radius: BorderRadius::all(px(radius::LARGE)),
        ..default()
    };
    adjust(&mut node);
    (
        node,
        BackgroundColor(color::PAPER),
        BorderColor::all(color::INK),
        BoxShadow::new(color::INK, px(0), px(10), px(0), px(0)),
    )
}

/// Like [`card`], on a dark ground: for areas that sit on bright scenery.
pub fn night_card() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(space::L)),
            row_gap: px(space::M),
            border: UiRect::all(px(edge::HEAVY)),
            border_radius: BorderRadius::all(px(radius::LARGE)),
            ..default()
        },
        BackgroundColor(color::NIGHT),
        BorderColor::all(color::INK),
        BoxShadow::new(color::INK, px(0), px(10), px(0), px(0)),
    )
}

/// A card that can be picked: a button, so it takes focus, hover and the selection colour.
/// Mark the chosen one with [`bevy::ui::Selected`].
pub fn card_button() -> impl Bundle {
    card_button_with(|_| {})
}

/// A [`card_button`] whose layout is adjusted first.
pub fn card_button_with(adjust: impl FnOnce(&mut Node)) -> impl Bundle {
    let mut node = Node {
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(px(space::M)),
        row_gap: px(space::S),
        border: UiRect::all(px(edge::NORMAL)),
        border_radius: BorderRadius::all(px(radius::LARGE)),
        ..default()
    };
    adjust(&mut node);
    (Button, Focusable, Skin::CARD, node)
}

/// Diagonal yellow and ink stripes, as on a roll of warning tape. `length` is the longest the
/// strip will be, in design pixels; the stripes are always [`STRIPE`] wide.
pub fn hazard_tape(height: f32, length: f32) -> impl Bundle {
    (
        Node {
            height: px(height),
            width: percent(100),
            border: UiRect::vertical(px(edge::NORMAL)),
            ..default()
        },
        BorderColor::all(color::INK),
        BackgroundGradient::from(LinearGradient::degrees(
            60.0,
            stripes(length + height * 2.0),
        )),
        Pickable::IGNORE,
    )
}

/// Width of one stripe along the gradient line, in design pixels.
pub const STRIPE: f32 = 26.0;

pub(super) fn stripes(length: f32) -> Vec<ColorStop> {
    let count = (length / STRIPE).ceil().max(2.0) as usize;
    let mut stops = Vec::with_capacity(count * 2);
    for i in 0..count {
        let tint = if i % 2 == 0 {
            color::YELLOW
        } else {
            color::INK
        };
        stops.push(ColorStop::px(tint, i as f32 * STRIPE));
        stops.push(ColorStop::px(tint, (i + 1) as f32 * STRIPE));
    }
    stops
}

/// A price tag with a string hole, tilted a little: "NEW", "x2", "64:1".
pub fn price_tag(label: impl Into<String>) -> impl Bundle {
    (
        Name::new("Price tag"),
        Node {
            padding: UiRect::new(px(34), px(14), px(4), px(4)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::new(px(22), px(8), px(8), px(22)),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(color::YELLOW),
        BorderColor::all(color::INK),
        BoxShadow::new(color::INK, px(0), px(5), px(0), px(0)),
        UiTransform::from_rotation(Rot2::degrees(-4.0)),
        Pickable::IGNORE,
        children![
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: px(10),
                    width: px(14),
                    height: px(14),
                    border: UiRect::all(px(edge::THIN)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(color::PAPER),
                BorderColor::all(color::INK),
            ),
            theme::text(label, Face::Display, size::CAPTION, color::INK),
        ],
    )
}

/// A thin ink line between the parts of a card.
pub fn divider() -> impl Bundle {
    (
        Node {
            height: px(edge::THIN),
            width: percent(100),
            ..default()
        },
        BackgroundColor(color::INK.with_alpha(0.25)),
    )
}

/// Direction of a [`chevron`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointing {
    Left,
    Right,
    Up,
    Down,
}

/// An arrow head made of two bars: `<`, `>`, `^` or `v`. `unit` is its size in design pixels.
pub fn chevron(pointing: Pointing, unit: f32, tint: Color) -> impl Bundle {
    let turn = match pointing {
        Pointing::Right => 0.0,
        Pointing::Down => 90.0,
        Pointing::Left => 180.0,
        Pointing::Up => 270.0,
    };
    // Drawn pointing right: both bars end at the tip and fan out to the left.
    let length = unit * 0.62;
    let reach = length * 0.5 * std::f32::consts::FRAC_1_SQRT_2;
    let bar = |side: f32| {
        (
            Node {
                position_type: PositionType::Absolute,
                width: px(length),
                height: px(unit * 0.24),
                border_radius: BorderRadius::all(px(unit * 0.12)),
                ..default()
            },
            BackgroundColor(tint),
            UiTransform {
                translation: Val2::px(unit * 0.16 - reach, side * reach),
                rotation: Rot2::degrees(-side * 45.0),
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    (
        Node {
            width: px(unit),
            height: px(unit),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        UiTransform::from_rotation(Rot2::degrees(turn)),
        Pickable::IGNORE,
        children![bar(-1.0), bar(1.0)],
    )
}

/// A tick mark made of two bars.
pub fn tick(unit: f32, tint: Color) -> impl Bundle {
    let bar = |length: f32, x: f32, y: f32, angle: f32| {
        (
            Node {
                position_type: PositionType::Absolute,
                width: px(unit * length),
                height: px(unit * 0.24),
                border_radius: BorderRadius::all(px(unit * 0.12)),
                ..default()
            },
            BackgroundColor(tint),
            UiTransform {
                translation: Val2::px(unit * x, unit * y),
                rotation: Rot2::degrees(angle),
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    (
        Node {
            width: px(unit),
            height: px(unit),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
        children![bar(0.42, -0.20, 0.08, 45.0), bar(0.86, 0.10, -0.02, -50.0)],
    )
}
