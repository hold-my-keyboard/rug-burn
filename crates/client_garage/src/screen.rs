//! Lays out the garage: sections along the top, the panels at both sides, the car between them.

use super::draft::{Draft, over_budget};
use super::icons::{Icon, Icons};
use super::paint::{self, PaintArt};
use super::{Cue, Pointed, Section, cards, dash, saves, stage};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::ui_widgets::Button;
use client_base::flow::Go;
use client_base::state::AppState;
use client_ui::*;

/// The root of the garage's interface.
#[derive(Component)]
struct Screen;

/// Widths of the two panels in design pixels.
pub const LEFT: f32 = 492.0;
pub const RIGHT: f32 = 448.0;

#[derive(Component)]
struct LeftPanel;

/// The right panel, and whether it shows the stickers instead of the dashboard.
#[derive(Component)]
struct RightPanel {
    stickers: Option<bool>,
}

/// The key hints at the bottom left.
#[derive(Component)]
struct Hints;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Step {
    Undo,
    Redo,
}

/// The banner that says why this build cannot drive.
#[derive(Component)]
struct Blocked;

#[derive(Component)]
struct TestDrive;

fn build(mut commands: Commands, icons: Res<Icons>, section: Res<Section>) {
    commands
        .spawn((
            Name::new("Garage"),
            Screen,
            DespawnOnExit(AppState::Garage),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            NavScope::SCREEN,
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn(stage::touch_area());
            root.spawn(safe_area()).with_children(|area| {
                area.spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::FlexEnd,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|top| header(top, *section));
                area.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_height: px(0),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|middle| {
                    middle.spawn((
                        LeftPanel,
                        card_with(|node| {
                            node.width = px(LEFT);
                            node.padding = UiRect::all(px(4));
                            node.border_radius.top_left = px(0).into();
                        }),
                    ));
                    middle.spawn((
                        RightPanel { stickers: None },
                        card_with(|node| {
                            node.width = px(RIGHT);
                            node.padding = UiRect::new(px(20), px(20), px(12), px(8));
                            node.row_gap = px(12);
                        }),
                    ));
                });
                area.spawn((
                    Node {
                        margin: UiRect::top(px(28)),
                        height: px(72),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|bottom| footer(bottom, &icons));
            });
        });
}

fn header(top: &mut ChildSpawnerCommands, section: Section) {
    let labels = Section::ALL.map(Section::label);
    let open = Section::ALL.iter().position(|s| *s == section).unwrap_or(0);
    top.spawn((
        tabs(&labels, open),
        observe(|ev: On<TabChanged>, mut section: ResMut<Section>| {
            if let Some(next) = Section::ALL.get(ev.index) {
                section.set_if_neq(*next);
            }
        }),
    ));
    top.spawn((
        display("GARAGE", 64.0, color::YELLOW),
        TextShadow {
            offset: Vec2::new(0.0, 5.0),
            color: color::INK,
        },
        Pickable::IGNORE,
    ));
}

fn footer(bottom: &mut ChildSpawnerCommands, icons: &Icons) {
    bottom.spawn((Hints, hint_bar()));
    bottom
        .spawn((
            Blocked,
            Node {
                position_type: PositionType::Absolute,
                left: px(LEFT + space::L),
                right: px(RIGHT + space::L),
                bottom: px(96),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|line| {
            line.spawn((
                Node {
                    padding: UiRect::axes(px(22), px(8)),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::all(px(radius::MEDIUM)),
                    ..row(12.0)
                },
                BackgroundColor(color::RED),
                BorderColor::all(color::INK),
                BoxShadow::new(color::INK, px(0), px(6), px(0), px(0)),
                Pickable::IGNORE,
            ))
            .with_children(|sign| {
                sign.spawn(icons.node(Icon::Warning, 34.0, color::YELLOW));
                sign.spawn((
                    BlockedReason,
                    display("", size::BODY, color::WHITE),
                    Pickable::IGNORE,
                ));
            });
        });
    bottom
        .spawn((
            Node {
                column_gap: px(space::M),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|actions| {
            for (step, icon, words) in [
                (Step::Undo, Icon::Undo, "Take back the last change"),
                (Step::Redo, Icon::Redo, "Do it again after all"),
            ] {
                actions
                    .spawn((
                        step,
                        icon_button(),
                        Tooltip::new(words),
                        InteractionDisabled,
                    ))
                    .with_children(|b| {
                        b.spawn(icons.node(icon, 32.0, color::INK));
                    })
                    .observe(take_step);
            }
            actions
                .spawn((
                    TestDrive,
                    button(ButtonSpec::new("Test drive").blue()),
                    Tooltip::new("Alone in the room with this car"),
                ))
                .observe(|_: On<Activate>, mut go: MessageWriter<Go>| {
                    go.write(Go::TestDrive);
                });
            actions
                .spawn(button(ButtonSpec::new("Done").primary().wide(170.0)))
                .observe(|_: On<Activate>, mut back: MessageWriter<UiBack>| {
                    back.write(UiBack);
                });
        });
}

#[derive(Component)]
struct BlockedReason;

/// A square button for an icon.
fn icon_button() -> impl Bundle {
    (
        Button,
        Focusable,
        Skin::PAPER,
        Node {
            width: px(64),
            height: px(64),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    )
}

fn take_step(ev: On<Activate>, steps: Query<&Step>, mut draft: ResMut<Draft>) {
    match steps.get(ev.entity) {
        Ok(Step::Undo) => draft.undo(),
        Ok(Step::Redo) => draft.redo(),
        Err(_) => false,
    };
}

fn undo_keys(keys: Res<ButtonInput<KeyCode>>, mut draft: ResMut<Draft>) {
    let control = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if control && keys.just_pressed(KeyCode::KeyZ) && !shift && draft.can_undo() {
        draft.undo();
    }
    let again = keys.just_pressed(KeyCode::KeyY) || (shift && keys.just_pressed(KeyCode::KeyZ));
    if control && again && draft.can_redo() {
        draft.redo();
    }
}

fn leave(mut back: BackOf<Screen>, mut go: MessageWriter<Go>) {
    if back.pressed() {
        go.write(Go::Menu);
    }
}

/// Swaps the content of the panels when another section opens.
fn fill_panels(
    section: Res<Section>,
    draft: Res<Draft>,
    icons: Res<Icons>,
    art: Res<PaintArt>,
    device: Res<InputDevice>,
    left: Single<Entity, With<LeftPanel>>,
    right: Single<(Entity, &mut RightPanel)>,
    hints: Single<Entity, With<Hints>>,
    fresh: Query<(), Added<LeftPanel>>,
    mut pointed: ResMut<Pointed>,
    mut commands: Commands,
) {
    if !section.is_changed() && fresh.is_empty() {
        return;
    }
    // The card that was pointed at is gone.
    pointed.set_if_neq(Pointed::default());
    commands
        .entity(*left)
        .despawn_related::<Children>()
        .with_children(|panel| match section.slot() {
            Some(slot) => cards::spawn(panel, slot, &draft, &icons),
            None if *section == Section::Paint => paint::spawn(panel, &art, &icons),
            None => saves::spawn(panel, &draft, &icons),
        });
    let stickers = *section == Section::Paint;
    let (right, mut content) = right.into_inner();
    if content.stickers != Some(stickers) {
        content.stickers = Some(stickers);
        commands
            .entity(right)
            .despawn_related::<Children>()
            .with_children(|panel| {
                if stickers {
                    paint::spawn_stickers(panel, &art);
                } else {
                    dash::spawn(panel, &icons);
                }
            });
    }
    commands
        .entity(*hints)
        .despawn_related::<Children>()
        .with_children(|hints| {
            hints.spawn(key_hint(HintAction::Navigate, "Choose"));
            hints.spawn(key_hint(HintAction::Look, "Turn the car"));
            match *section {
                Section::Paint => {
                    hints.spawn(key_hint(HintAction::Special, "Surprise me"));
                }
                Section::Saves => {
                    hints.spawn(key_hint(HintAction::Confirm, "Load"));
                }
                _ => {
                    hints.spawn(key_hint(HintAction::Confirm, "Fit"));
                }
            }
            hints.spawn(key_hint(HintAction::Back, "Done"));
        });
    if *device != InputDevice::Mouse {
        commands.run_system_cached(focus_fitted);
    }
}

/// With keys or a gamepad the focus goes to the part that is on the car, or the first widget.
fn focus_fitted(
    panel: Single<Entity, With<LeftPanel>>,
    children: Query<&Children>,
    widgets: Query<Has<FocusFirst>, With<Focusable>>,
    mut focus: ResMut<InputFocus>,
) {
    let mut first = None;
    for entity in children.iter_descendants_depth_first(*panel) {
        if let Ok(preferred) = widgets.get(entity) {
            first.get_or_insert(entity);
            if preferred {
                first = Some(entity);
                break;
            }
        }
    }
    if let Some(entity) = first {
        focus.set(entity, FocusCause::Navigated);
    }
}

fn refresh_actions(
    draft: Res<Draft>,
    fresh: Query<(), Added<Step>>,
    steps: Query<(Entity, &Step)>,
    test: Query<Entity, With<TestDrive>>,
    mut blocked: Query<&mut Visibility, With<Blocked>>,
    mut reason: Query<&mut Text, With<BlockedReason>>,
    mut commands: Commands,
) {
    if !draft.is_changed() && fresh.is_empty() {
        return;
    }
    for (entity, step) in &steps {
        let on = match step {
            Step::Undo => draft.can_undo(),
            Step::Redo => draft.can_redo(),
        };
        set_enabled(&mut commands, entity, on);
    }
    let over = over_budget(draft.build());
    for entity in &test {
        set_enabled(&mut commands, entity, over.is_none());
    }
    for mut shown in &mut blocked {
        shown.set_if_neq(if over.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if let Some(over) = over {
        for mut text in &mut reason {
            text.set_if_neq(Text(format!("{over}: swap something")));
        }
    }
}

/// The panel shakes its head when a part does not go on.
fn shake(
    time: Res<Time<Real>>,
    mut cues: MessageReader<Cue>,
    mut left: Local<f32>,
    mut panels: Query<&mut UiTransform, With<LeftPanel>>,
) {
    const SECONDS: f32 = 0.35;
    if cues.read().any(|c| *c == Cue::Rejected) {
        *left = SECONDS;
    }
    if *left <= 0.0 {
        return;
    }
    *left = (*left - time.delta_secs()).max(0.0);
    let offset = (*left * 55.0).sin() * 12.0 * (*left / SECONDS);
    for mut panel in &mut panels {
        panel.translation = Val2::px(offset, 0.0);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Garage), build)
        .add_systems(
            Update,
            (
                fill_panels,
                refresh_actions,
                undo_keys.run_if(not(typing)),
                leave.after(Navigate),
                shake,
            )
                .run_if(super::open),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::prelude::*;

    /// A bundle that brings a component twice compiles, and stops the game when it is spawned.
    #[test]
    fn every_page_can_be_laid_out() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Section>();
        world.init_resource::<Pointed>();
        world.init_resource::<InputDevice>();
        world.init_resource::<InputFocus>();
        world.init_resource::<Icons>();
        world.init_resource::<PaintArt>();
        world.insert_resource(Draft::new(Loadout::stock(Shell::Longhaul)));
        world.run_system_cached(build).expect("the frame");
        world.flush();
        let mut widgets = world.query_filtered::<(), With<Focusable>>();
        let frame = widgets.iter(&world).count();
        for section in Section::ALL {
            for device in [InputDevice::Mouse, InputDevice::Gamepad] {
                *world.resource_mut::<Section>() = section;
                *world.resource_mut::<InputDevice>() = device;
                world.run_system_cached(fill_panels).expect("the panels");
                world.flush();
            }
            let all = widgets.iter(&world).count();
            assert!(all >= frame + 3, "{section:?}: {all} of {frame}");
            // With keys or a gamepad something always has the focus.
            assert!(world.resource::<InputFocus>().get().is_some());
        }
        world
            .run_system_cached(refresh_actions)
            .expect("the buttons");
    }
}
