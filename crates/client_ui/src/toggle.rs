//! On/off switch on the headless [`Checkbox`]: a pill with a sliding knob.
//!
//! `ui::toggle(true)`; react with an observer for [`ValueChange<bool>`] on the entity. The switch
//! flips itself; the observer applies the new value to the game.

use super::nav::{Focusable, UiAdjust, UiConfirm};
use super::skin::{Motion, Skin};
use super::theme::{self, Face, color, edge, size};
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled};
use bevy::ui_widgets::{Checkbox, SetChecked, ToggleChecked, checkbox_self_update, observe};

const WIDTH: f32 = 112.0;
const HEIGHT: f32 = 54.0;
const KNOB: f32 = 38.0;
/// Space between the knob and the inside of the pill.
const GAP: f32 = 4.0;

#[derive(Component)]
struct Knob;

/// The state the switch was made in. Applied on the first frame, before anything is drawn.
#[derive(Component)]
struct StartOn(bool);

/// The word on the side the knob has left: `true` is "ON".
#[derive(Component)]
struct Word(bool);

/// A switch. The caller listens for `ValueChange<bool>` on it.
pub fn toggle(on: bool) -> impl Bundle {
    let skin = Skin {
        fill: color::PAPER_DIM,
        lit: color::PAPER,
        on: color::MINT,
        depth: 5.0,
        grow: 0.03,
        tilt: 0.0,
        ..Skin::PAPER
    };
    (
        Name::new("Toggle"),
        Checkbox,
        Focusable,
        skin,
        StartOn(on),
        Node {
            width: px(WIDTH),
            height: px(HEIGHT),
            flex_shrink: 0.0,
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        observe(checkbox_self_update),
        children![
            (
                Knob,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(GAP),
                    top: px(GAP - edge::NORMAL * 0.0),
                    width: px(KNOB),
                    height: px(KNOB),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(color::PAPER),
                BorderColor::all(color::INK),
            ),
            word(true),
            word(false),
        ],
    )
}

fn word(on: bool) -> impl Bundle {
    let mut node = Node {
        position_type: PositionType::Absolute,
        top: px(0),
        bottom: px(0),
        align_items: AlignItems::Center,
        ..default()
    };
    if on {
        node.left = px(16);
    } else {
        node.right = px(14);
    }
    (
        Word(on),
        Pickable::IGNORE,
        node,
        children![theme::text(
            if on { "ON" } else { "OFF" },
            Face::Display,
            size::CAPTION - 2.0,
            color::INK
        )],
    )
}

fn start_on(switches: Query<(Entity, &StartOn)>, mut commands: Commands) {
    for (entity, StartOn(on)) in &switches {
        let mut switch = commands.entity(entity);
        switch.remove::<StartOn>();
        if *on {
            switch.insert(Checked);
        }
    }
}

/// Slides the knob and fades the words with the switch.
fn place(
    toggles: Query<(&Motion, &Children), (With<Checkbox>, Changed<Motion>)>,
    mut knobs: Query<&mut Node, With<Knob>>,
    words: Query<(&Word, &Children)>,
    mut texts: Query<&mut TextColor>,
) {
    for (motion, kids) in &toggles {
        for kid in kids.iter() {
            if let Ok(mut node) = knobs.get_mut(kid) {
                let travel = WIDTH - 2.0 * edge::NORMAL - KNOB - 2.0 * GAP;
                node.left = px(GAP + travel * motion.on);
            }
            if let Ok((Word(on), inner)) = words.get(kid) {
                let shown = if *on { motion.on } else { 1.0 - motion.on };
                for text in inner.iter() {
                    if let Ok(mut colour) = texts.get_mut(text) {
                        colour.0 = color::INK.with_alpha(shown * (1.0 - motion.disabled * 0.5));
                    }
                }
            }
        }
    }
}

fn confirm(
    ev: On<UiConfirm>,
    switches: Query<Has<InteractionDisabled>, With<Checkbox>>,
    mut commands: Commands,
) {
    if let Ok(false) = switches.get(ev.entity) {
        commands.trigger(ToggleChecked { entity: ev.entity });
    }
}

fn adjust(ev: On<UiAdjust>, switches: Query<(), With<Checkbox>>, mut commands: Commands) {
    if switches.contains(ev.entity) {
        commands.trigger(SetChecked {
            entity: ev.entity,
            checked: ev.delta > 0,
        });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(confirm)
        .add_observer(adjust)
        .add_systems(Update, start_on.before(super::skin::animate))
        .add_systems(Update, place.after(super::skin::animate));
}
