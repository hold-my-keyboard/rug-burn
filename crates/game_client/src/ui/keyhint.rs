//! "Press this to do that": key caps that show the keyboard or the gamepad glyph, whichever the
//! person used last ([`InputDevice`]).
//!
//! `ui::key_hint(HintAction::Confirm, "Select")`, in a row, usually at the bottom of a screen.

use super::card::STRIPE;
use super::nav::InputDevice;
use super::theme::{self, Face, color, edge, radius, size};
use bevy::prelude::*;

/// What a hint stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintAction {
    Confirm,
    Back,
    /// Move the focus.
    Navigate,
    /// Change the value under the focus.
    Adjust,
    /// Switch tab.
    Tabs,
    /// Pause or open the menu.
    Menu,
    /// An extra action: X on the pad, Q on the keyboard.
    Extra,
    /// Another extra action: Y on the pad, R on the keyboard.
    Special,
    /// Turn what stands on the stage: drag with the mouse, right stick, letters WASD.
    Look,
}

impl HintAction {
    fn keyboard(self) -> &'static str {
        match self {
            Self::Confirm => "ENTER",
            Self::Back => "ESC",
            Self::Navigate => "ARROWS",
            Self::Adjust => "LEFT RIGHT",
            Self::Tabs => "LEFT RIGHT",
            Self::Menu => "ESC",
            Self::Extra => "Q",
            Self::Special => "R",
            Self::Look => "WASD",
        }
    }

    /// For a hand on the mouse, which has the keyboard beside it.
    fn mouse(self) -> &'static str {
        match self {
            Self::Look => "DRAG",
            other => other.keyboard(),
        }
    }

    /// Letter or word on the pad, and the colour of its button.
    fn pad(self) -> (&'static str, Color) {
        match self {
            Self::Confirm => ("A", color::MINT),
            Self::Back => ("B", color::RED),
            Self::Navigate => ("D-PAD", color::GREY),
            Self::Adjust => ("D-PAD", color::GREY),
            Self::Tabs => ("LB RB", color::GREY),
            Self::Menu => ("START", color::GREY),
            Self::Extra => ("X", color::BLUE_LIT),
            Self::Special => ("Y", color::YELLOW),
            Self::Look => ("R STICK", color::GREY),
        }
    }
}

/// A hint; its glyph follows the input device.
#[derive(Component, Clone, Copy, Debug)]
pub struct KeyHint(pub HintAction);

#[derive(Component)]
struct Cap;

#[derive(Component)]
struct Glyph;

/// One hint: a key cap and what it does. Text is white with an ink outline so it reads over
/// bright and dark scenes alike.
pub fn key_hint(action: HintAction, what: impl Into<String>) -> impl Bundle {
    (
        Name::new("Key hint"),
        KeyHint(action),
        Node {
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        },
        children![
            (
                Cap,
                Node {
                    min_width: px(44),
                    height: px(44),
                    padding: UiRect::horizontal(px(12)),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::all(px(10)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(color::PAPER),
                BorderColor::all(color::INK),
                BoxShadow::new(color::INK, px(0), px(4), px(0), px(0)),
                children![(
                    Glyph,
                    theme::text("", Face::Display, size::CAPTION, color::INK)
                )],
            ),
            (
                theme::text(what, Face::Bold, size::BODY, color::WHITE),
                TextShadow {
                    offset: Vec2::new(0.0, 3.0),
                    color: color::INK,
                },
            ),
        ],
    )
}

/// A row for hints along the bottom edge.
pub fn hint_bar() -> impl Bundle {
    (
        Node {
            column_gap: px(STRIPE + 6.0),
            align_items: AlignItems::Center,
            padding: UiRect::new(px(12), px(24), px(8), px(12)),
            border_radius: BorderRadius::all(px(radius::LARGE)),
            ..default()
        },
        BackgroundColor(color::NIGHT.with_alpha(0.88)),
        Pickable::IGNORE,
    )
}

fn show(
    device: Res<InputDevice>,
    hints: Query<(Ref<KeyHint>, &Children)>,
    mut caps: Query<(&mut Node, &mut BackgroundColor, &Children), With<Cap>>,
    mut glyphs: Query<&mut Text, With<Glyph>>,
) {
    for (hint, children) in &hints {
        if !device.is_changed() && !hint.is_added() {
            continue;
        }
        for child in children.iter() {
            let Ok((mut node, mut fill, inner)) = caps.get_mut(child) else {
                continue;
            };
            let pad = *device == InputDevice::Gamepad;
            let (word, tint) = match *device {
                InputDevice::Gamepad => hint.0.pad(),
                InputDevice::Keyboard => (hint.0.keyboard(), color::PAPER),
                InputDevice::Mouse => (hint.0.mouse(), color::PAPER),
            };
            // A pad's face buttons are round; key caps are squarish.
            let round = pad && word.chars().count() == 1;
            node.border_radius = BorderRadius::all(px(if round { 22 } else { 10 }));
            fill.0 = tint;
            for glyph in inner.iter() {
                if let Ok(mut text) = glyphs.get_mut(glyph) {
                    text.0 = word.to_owned();
                }
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, show);
}
