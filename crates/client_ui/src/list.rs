//! A scrolling list with one chosen row: saves, maps, players, the 12 vehicle shells.
//!
//! `ui::list()` is the scrolling column; rows are `ui::list_row("Name", "detail")` children.
//! Each row is a headless button, so focus, hover and gamepad all work; pressing one marks it
//! [`Selected`] and sends [`ListSelected`] to the list.
//!
//! A list without a frame of its own gets [`more_below`] as its lower edge.

use super::nav::Focusable;
use super::skin::{Skin, SkinText};
use super::theme::{self, Face, color, edge, radius, size, space};
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, ComputedNode, LinearGradient, Selected};
use bevy::ui_widgets::{Activate, Button, ScrollArea};

/// Height of the soft lower edge of a scrolling list, in design pixels.
const FADE: f32 = 44.0;

/// A row was chosen.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct ListSelected {
    /// The list.
    pub entity: Entity,
    pub row: Entity,
    /// Position of the row in the list, from 0.
    pub index: usize,
}

#[derive(Component)]
pub struct List;

#[derive(Component)]
pub struct ListRow;

/// The container: a paper-coloured, scrolling column. Give it a height (or let a flex parent do).
pub fn list() -> impl Bundle {
    list_with(|_| {})
}

/// A [`list`] whose layout is adjusted first: `list_with(|node| node.height = px(330))`.
pub fn list_with(adjust: impl FnOnce(&mut Node)) -> impl Bundle {
    let mut node = Node {
        flex_direction: FlexDirection::Column,
        overflow: Overflow::scroll_y(),
        padding: UiRect::all(px(8)),
        row_gap: px(6),
        border: UiRect::all(px(edge::NORMAL)),
        border_radius: BorderRadius::all(px(radius::MEDIUM)),
        ..default()
    };
    adjust(&mut node);
    (
        Name::new("List"),
        List,
        ScrollArea,
        node,
        BackgroundColor(color::PAPER_DIM),
        BorderColor::all(color::INK),
    )
}

/// One row: a name on the left and, if not empty, a small detail on the right.
pub fn list_row(name: impl Into<String>, detail: impl Into<String>) -> impl Bundle {
    let detail = detail.into();
    (
        Name::new("List row"),
        ListRow,
        Button,
        Focusable,
        Skin::ROW,
        Node {
            min_height: px(56),
            padding: UiRect::axes(px(20), px(6)),
            border: UiRect::all(px(edge::THIN)),
            border_radius: BorderRadius::all(px(10)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(24),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            (
                SkinText,
                Pickable::IGNORE,
                theme::text(name, Face::Bold, size::BODY, color::INK)
            ),
            (
                SkinText,
                Pickable::IGNORE,
                theme::text(detail, Face::Regular, size::CAPTION, color::INK_SOFT)
            ),
        ],
    )
}

/// The soft lower edge of a scrolling list, see [`more_below`].
#[derive(Component)]
pub struct MoreBelow;

/// Lets the rows of a [`ScrollArea`] fade into the paper while more of them wait below, so that the
/// list does not end in the middle of a button. Belongs right behind the list, in a column of the
/// usual `row_gap: px(space::M)` on a `ui::card()`, and takes no room of its own.
pub fn more_below() -> impl Bundle {
    (
        MoreBelow,
        Node {
            height: px(FADE),
            margin: UiRect::top(px(-FADE - space::M)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(color::PAPER.with_alpha(0.0)),
            ColorStop::auto(color::PAPER),
        ])),
        Visibility::Hidden,
        Pickable::IGNORE,
    )
}

/// The soft edge is there until the list is at its end: the last row must be easy to read.
fn show_more_below(
    mut edges: Query<(&ChildOf, &mut Visibility), With<MoreBelow>>,
    children: Query<&Children>,
    lists: Query<(&ComputedNode, &ScrollPosition), With<ScrollArea>>,
) {
    /// Less than this many design pixels are not worth a hint.
    const REST: f32 = 6.0;
    for (parent, mut shown) in &mut edges {
        let more = children.get(parent.parent()).is_ok_and(|siblings| {
            siblings
                .iter()
                .filter_map(|e| lists.get(e).ok())
                .any(|(node, at)| {
                    let hidden =
                        (node.content_size().y - node.size().y) * node.inverse_scale_factor;
                    hidden - at.y > REST
                })
        });
        shown.set_if_neq(if more {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn pressed(
    ev: On<Activate>,
    rows: Query<&ChildOf, With<ListRow>>,
    lists: Query<&Children, With<List>>,
    selected: Query<(), With<Selected>>,
    mut commands: Commands,
) {
    let Ok(parent) = rows.get(ev.entity) else {
        return;
    };
    let Ok(siblings) = lists.get(parent.parent()) else {
        return;
    };
    for row in siblings.iter() {
        if row != ev.entity && selected.contains(row) {
            commands.entity(row).remove::<Selected>();
        }
    }
    commands.entity(ev.entity).insert(Selected);
    let index = siblings.iter().position(|r| r == ev.entity).unwrap_or(0);
    commands.trigger(ListSelected {
        entity: parent.parent(),
        row: ev.entity,
        index,
    });
}

/// Chooses the row at `index` as if it had been pressed.
pub fn select_row(commands: &mut Commands, list_rows: &Children, index: usize) {
    if let Some(row) = list_rows.get(index) {
        commands.trigger(Activate { entity: *row });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(pressed)
        .add_systems(Update, show_more_below);
}
