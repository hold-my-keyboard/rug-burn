//! Tab strip on the headless [`TabList`]: folder tabs that turn yellow when open.
//!
//! `ui::tabs(&["Weapons", "Paint", "Stats"], 0)`; show the page for each [`TabChanged`]. The
//! event also fires once at the start so the first page gets shown. Shoulder buttons on a
//! gamepad step through the tabs of the open screen.

use super::nav::{Focusable, Scopes, UiAdjust, UiConfirm, UiTabStep};
use super::skin::{Skin, SkinText};
use super::theme::{self, Face, color, edge, radius, size};
use bevy::ecs::spawn::SpawnIter;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui_widgets::{
    ControlOrientation, SelectedTab, Tab, TabActivation, TabList, ValueChange, observe,
    tablist_self_update,
};

/// The open tab of a strip changed, or was set for the first time.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct TabChanged {
    /// The strip.
    pub entity: Entity,
    /// Position of the open tab, from 0.
    pub index: usize,
}

/// Which tab opens first. Consumed on the first frame.
#[derive(Component)]
struct OpenFirst(usize);

/// A strip of tabs with these labels.
pub fn tabs(labels: &[&str], open: usize) -> impl Bundle {
    let strip: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
    (
        Name::new("Tabs"),
        TabList {
            orientation: ControlOrientation::Horizontal,
            activation: TabActivation::Automatic,
        },
        OpenFirst(open),
        Node {
            column_gap: px(8),
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        observe(tablist_self_update),
        Children::spawn(SpawnIter(strip.into_iter().map(tab))),
    )
}

fn tab(label: String) -> impl Bundle {
    (
        Tab,
        Focusable,
        TabIndex(-1),
        Skin::TAB,
        Node {
            min_width: px(150),
            min_height: px(58),
            padding: UiRect::axes(px(26), px(6)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::new(px(radius::MEDIUM), px(radius::MEDIUM), px(0), px(0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            SkinText,
            Pickable::IGNORE,
            theme::text(label.to_uppercase(), Face::Display, size::BODY, color::INK)
        )],
    )
}

fn open_first(lists: Query<(Entity, &OpenFirst, &Children)>, mut commands: Commands) {
    for (list, first, kids) in &lists {
        if let Some(tab) = kids.get(first.0).or_else(|| kids.first()) {
            commands
                .entity(list)
                .insert(SelectedTab(Some(*tab)))
                .remove::<OpenFirst>();
        }
    }
}

fn announce(
    lists: Query<(Entity, &SelectedTab, &Children), Changed<SelectedTab>>,
    mut commands: Commands,
) {
    for (list, selected, kids) in &lists {
        if let Some(index) = selected
            .0
            .and_then(|tab| kids.iter().position(|k| k == tab))
        {
            commands.trigger(TabChanged {
                entity: list,
                index,
            });
        }
    }
}

fn select(list: Entity, tab: Entity, commands: &mut Commands) {
    commands.trigger(ValueChange::<Option<Entity>> {
        source: list,
        value: Some(tab),
        is_final: true,
    });
}

fn confirm(ev: On<UiConfirm>, tabs: Query<&ChildOf, With<Tab>>, mut commands: Commands) {
    if let Ok(parent) = tabs.get(ev.entity) {
        select(parent.parent(), ev.entity, &mut commands);
    }
}

fn adjust(
    ev: On<UiAdjust>,
    tabs: Query<&ChildOf, With<Tab>>,
    lists: Query<(&SelectedTab, &Children)>,
    mut commands: Commands,
) {
    if let Ok(parent) = tabs.get(ev.entity) {
        step_list(parent.parent(), ev.delta, &lists, &mut commands);
    }
}

fn step_list(
    list: Entity,
    delta: i32,
    lists: &Query<(&SelectedTab, &Children)>,
    commands: &mut Commands,
) {
    let Ok((selected, kids)) = lists.get(list) else {
        return;
    };
    let now = selected
        .0
        .and_then(|t| kids.iter().position(|k| k == t))
        .unwrap_or(0) as i32;
    let next = (now + delta).rem_euclid(kids.len().max(1) as i32) as usize;
    if let Some(tab) = kids.get(next) {
        select(list, *tab, commands);
    }
}

/// Shoulder buttons step through the first tab strip of the open screen.
fn shoulders(
    mut steps: MessageReader<UiTabStep>,
    scopes: Res<Scopes>,
    parents: Query<&ChildOf>,
    lists: Query<(&SelectedTab, &Children)>,
    strips: Query<Entity, With<TabList>>,
    mut commands: Commands,
) {
    let Some(top) = scopes.top() else {
        steps.clear();
        return;
    };
    let strip = strips
        .iter()
        .find(|s| *s == top || parents.iter_ancestors(*s).any(|a| a == top));
    for UiTabStep(delta) in steps.read() {
        if let Some(strip) = strip {
            step_list(strip, *delta, &lists, &mut commands);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(confirm)
        .add_observer(adjust)
        .add_systems(Update, (open_first, announce, shoulders));
}
