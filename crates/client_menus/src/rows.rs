//! The rows that settings and match rules are made of: a label, a widget, and a sentence that
//! explains it.

use bevy::ecs::system::{IntoObserverSystem, SystemParam};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui_widgets::{ValueChange, observe};
use client_ui::{self as ui, *};
use std::borrow::Cow;

/// Explains a row while it has the focus.
#[derive(Component, Clone, Debug)]
pub struct Help(pub Cow<'static, str>);

/// Where the focus belongs once a list has its new rows: the list and the position in it.
#[derive(Resource, Clone, Copy, Debug, Default)]
struct KeepFocus(Option<(Entity, usize)>);

/// Takes the rows out of a list so that new ones can go in. The focus comes back to the row at the
/// same position.
#[derive(SystemParam)]
pub struct Refill<'w, 's> {
    focus: Res<'w, InputFocus>,
    parents: Query<'w, 's, &'static ChildOf>,
    children: Query<'w, 's, &'static Children>,
    keep: ResMut<'w, KeepFocus>,
}

impl Refill<'_, '_> {
    pub fn empty(&mut self, list: Entity, commands: &mut Commands) {
        let position = self.focus.get().and_then(|now| {
            let old = self.children.get(list).ok()?;
            std::iter::once(now)
                .chain(self.parents.iter_ancestors(now))
                .find_map(|e| old.iter().position(|row| row == e))
        });
        self.keep.0 = position.map(|i| (list, i));
        commands.entity(list).despawn_related::<Children>();
    }
}

/// A line with a label at the left and `widget` at the right.
pub fn row(
    label: &'static str,
    help: impl Into<Cow<'static, str>>,
    widget: impl Bundle,
) -> impl Bundle {
    (
        Help(help.into()),
        Labelled,
        Node {
            min_height: px(66),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(space::L),
            flex_shrink: 0.0,
            ..default()
        },
        children![ui::label(label), widget],
    )
}

/// A title between groups of rows.
pub fn group(title: &'static str) -> impl Bundle {
    (
        Node {
            margin: UiRect::top(px(space::M)),
            flex_shrink: 0.0,
            ..default()
        },
        children![display(title, size::LABEL + 4.0, color::ORANGE_DEEP)],
    )
}

/// On or off.
pub fn switch<M: Send + Sync + 'static>(
    label: &'static str,
    help: impl Into<Cow<'static, str>>,
    on: bool,
    change: impl IntoObserverSystem<ValueChange<bool>, M> + Sync,
) -> impl Bundle {
    row(label, help, (toggle(on), observe(change)))
}

/// A number.
pub fn number<M: Send + Sync + 'static>(
    label: &'static str,
    help: impl Into<Cow<'static, str>>,
    spec: SliderSpec,
    change: impl IntoObserverSystem<ValueChange<f32>, M> + Sync,
) -> impl Bundle {
    row(label, help, (slider(spec), observe(change)))
}

/// One of a few words.
pub fn choice<M: Send + Sync + 'static>(
    label: &'static str,
    help: impl Into<Cow<'static, str>>,
    options: Vec<String>,
    now: usize,
    change: impl IntoObserverSystem<StepperChanged, M> + Sync,
) -> impl Bundle {
    row(label, help, (stepper_from(options, now), observe(change)))
}

/// The entry closest to `value`.
pub fn nearest(values: &[u32], value: u32) -> usize {
    values
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| v.abs_diff(value))
        .map_or(0, |(i, _)| i)
}

/// Gives the focus back after the rows were built again.
fn restore_focus(
    mut keep: ResMut<KeepFocus>,
    children: Query<&Children>,
    focusable: Query<(), With<Focusable>>,
    mut focus: ResMut<InputFocus>,
) {
    let Some((list, index)) = keep.0 else { return };
    let Ok(rows) = children.get(list) else {
        return;
    };
    keep.0 = None;
    // The list may have become shorter.
    let Some(row) = rows.get(index.min(rows.len().saturating_sub(1))) else {
        return;
    };
    if let Some(widget) = children
        .iter_descendants(*row)
        .find(|e| focusable.contains(*e))
    {
        focus.set(widget, FocusCause::Navigated);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<KeepFocus>()
        .add_systems(Update, restore_focus);
}
