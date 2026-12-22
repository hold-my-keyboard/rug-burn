//! Moving around the interface without a mouse: keyboard, gamepad and mouse share one focus.
//!
//! * [`Focusable`] marks anything the focus can rest on. The focus ring only shows after the last
//!   input came from a keyboard or gamepad ([`InputDevice`]); under a mouse the hovered widget
//!   quietly takes the focus, so a keyboard press continues from where the pointer is.
//! * [`NavScope`] marks the root of one layer: a screen, a panel over it, a dialog. Only the
//!   topmost scope is navigable: arrows never jump from a dialog to the menu behind it. Closing a layer gives
//!   the focus back to where it was.
//! * Arrow keys, d-pad and left stick move the focus to the nearest widget in that direction
//!   (`neighbour.rs`).
//!   Enter, Space and the gamepad's south button press ([`UiConfirm`]); left and right on a
//!   slider, stepper or switch change it ([`UiAdjust`]); Escape and the east button go back
//!   ([`UiBack`]); the shoulder buttons switch tabs; Tab and Shift+Tab walk in reading order.

use super::neighbour::{Labelled, next_widget};
use super::stepper::Stepper;
use crate::input::ActivePad;
use bevy::ecs::system::SystemParam;
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseButtonInput, MouseMotion};
use bevy::input_focus::directional_navigation::FocusableArea;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::math::CompassOctant;
use bevy::picking::events::PointerOver;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::ui_widgets::{
    ModalDialog, RequestClose, ScrollIntoView, SetSliderValue, Slider, SliderValueChange, Tab,
    TextInput,
};

/// Seconds a direction must be held before it repeats, and the time between repeats.
const REPEAT_DELAY: f32 = 0.38;
const REPEAT_EVERY: f32 = 0.09;
/// How far a stick must lean to count as a direction.
const STICK_THRESHOLD: f32 = 0.62;

/// What the person used last. Hints show keyboard or gamepad glyphs by this, and the focus ring
/// appears for anything but the mouse.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub enum InputDevice {
    #[default]
    Mouse,
    Keyboard,
    Gamepad,
}

/// Anything the focus can rest on. Buttons, switches, sliders, rows and cards carry it.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(TabIndex)]
pub struct Focusable;

/// The widget in its scope that gets the focus first, or something round it. Without one, the first in
/// reading order.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct FocusFirst;

/// Root of one layer of the interface that navigation stays inside.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(TabGroup)]
pub struct NavScope {
    /// The highest layer, and among equals the newest, is active.
    pub layer: i32,
}

impl NavScope {
    pub const SCREEN: Self = Self { layer: 0 };
    /// A screen that opens over another one and gives way to it again: the settings.
    pub const PANEL: Self = Self { layer: 5 };
    pub const DIALOG: Self = Self { layer: 10 };
    /// Swallows every key and button: the curtain while it closes.
    pub const COVER: Self = Self { layer: 100 };
}

/// The focused widget was pressed with the keyboard's Enter or gamepad's south button.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct UiConfirm {
    pub entity: Entity,
}

/// Left (-1) or right (+1) on the focused widget, from a gamepad or a key the widget does not
/// handle itself.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct UiAdjust {
    pub entity: Entity,
    pub delta: i32,
}

/// Escape or the gamepad's east button, when no dialog is open. The screen decides what "back" is.
#[derive(Message, Clone, Copy, Debug)]
pub struct UiBack;

/// Shoulder buttons: switch to the previous (-1) or next (+1) tab of the screen.
#[derive(Message, Clone, Copy, Debug)]
pub struct UiTabStep(pub i32);

/// The layers of the interface, bottom to top.
#[derive(Resource, Default)]
pub struct Scopes {
    stack: Vec<Entity>,
    /// Where the focus was in a layer when another one opened over it.
    remembered: HashMap<Entity, Entity>,
}

impl Scopes {
    /// The layer that gets the input.
    pub fn top(&self) -> Option<Entity> {
        self.stack.last().copied()
    }
}

/// This frame's Escape has already done something, such as undoing what was typed.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct BackTaken(pub bool);

/// A widget that takes the arrows for itself until it lets go, like the knob of a
/// [`plane`](super::plane()). Going back lets go too, instead of leaving the screen.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Grab(pub Option<Entity>);

/// In `Update`: everything that moves the focus and presses buttons.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Navigate;

/// The gamepad in the player's hands. Keyboards that pretend to be one never get here.
#[derive(SystemParam)]
pub struct Pad<'w, 's> {
    active: Option<Res<'w, ActivePad>>,
    pads: Query<'w, 's, &'static Gamepad>,
}

impl Pad<'_, '_> {
    pub fn get(&self) -> Option<&Gamepad> {
        self.pads.get(self.active.as_ref()?.pad?).ok()
    }
}

/// Tells a screen that "back" was pressed while it was on top. `M` is a component on its root.
#[derive(SystemParam)]
pub struct BackOf<'w, 's, M: Component> {
    messages: MessageReader<'w, 's, UiBack>,
    scopes: Res<'w, Scopes>,
    roots: Query<'w, 's, (), With<M>>,
}

impl<M: Component> BackOf<'_, '_, M> {
    /// Nothing is open over this screen.
    pub fn is_top(&self) -> bool {
        self.scopes
            .top()
            .is_some_and(|top| self.roots.contains(top))
    }

    pub fn pressed(&mut self) -> bool {
        self.messages.read().count() > 0 && self.is_top()
    }
}

fn track_device(
    mut device: ResMut<InputDevice>,
    mut keys: MessageReader<KeyboardInput>,
    mut motion: MessageReader<MouseMotion>,
    mut buttons: MessageReader<MouseButtonInput>,
    pad: Pad,
) {
    let mut seen = None;
    if keys.read().count() > 0 {
        seen = Some(InputDevice::Keyboard);
    }
    if motion.read().count() + buttons.read().count() > 0 {
        seen = Some(InputDevice::Mouse);
    }
    let pad_used = pad.get().is_some_and(|pad| {
        pad.get_pressed().next().is_some()
            || pad.left_stick().length() > 0.5
            || pad.right_stick().length() > 0.5
    });
    if pad_used {
        seen = Some(InputDevice::Gamepad);
    }
    if let Some(now) = seen
        && *device != now
    {
        *device = now;
    }
}

/// Keeps the layer stack current and moves the focus when the top layer changes.
fn update_scopes(
    mut scopes: ResMut<Scopes>,
    roots: Query<(Entity, &NavScope)>,
    added: Query<Entity, Added<NavScope>>,
    start: FirstFocus,
    parents: Query<&ChildOf>,
    device: Res<InputDevice>,
    mut grab: ResMut<Grab>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    if grab.0.is_some_and(|e| focus.get() != Some(e)) {
        grab.0 = None;
    }
    let before = scopes.top();
    scopes.stack.retain(|e| roots.contains(*e));
    for entity in &added {
        if !scopes.stack.contains(&entity) {
            scopes.stack.push(entity);
        }
    }
    // Layers sorted by height; equal layers stay in the order they appeared.
    let layer = |e: &Entity| roots.get(*e).map_or(0, |(_, s)| s.layer);
    scopes.stack.sort_by_key(layer);
    let alive: Vec<Entity> = scopes.stack.clone();
    scopes
        .remembered
        .retain(|k, v| alive.contains(k) && start.is_focusable(*v));

    let after = scopes.top();
    if before == after {
        return;
    }
    if let (Some(old), Some(now)) = (before, focus.get())
        && alive.contains(&old)
        && inside(now, old, &parents)
    {
        scopes.remembered.insert(old, now);
    }
    let Some(top) = after else { return };
    let target = scopes
        .remembered
        .get(&top)
        .copied()
        .or_else(|| start.of(top));
    if let Some(target) = target {
        focus.set(target, FocusCause::Navigated);
        visible.0 = *device != InputDevice::Mouse;
    } else {
        focus.clear();
    }
}

fn inside(entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    entity == root || parents.iter_ancestors(entity).any(|a| a == root)
}

/// Which widget a layer starts with.
#[derive(SystemParam)]
struct FirstFocus<'w, 's> {
    focusables: Query<'w, 's, (), With<Focusable>>,
    preferred: Query<'w, 's, (), With<FocusFirst>>,
    children: Query<'w, 's, &'static Children>,
}

impl FirstFocus<'_, '_> {
    fn is_focusable(&self, entity: Entity) -> bool {
        self.focusables.contains(entity)
    }

    /// The first widget in or under `root`, in spawn order.
    fn first(&self, root: Entity) -> Option<Entity> {
        std::iter::once(root)
            .chain(self.children.iter_descendants_depth_first(root))
            .find(|e| self.focusables.contains(*e))
    }

    fn of(&self, root: Entity) -> Option<Entity> {
        self.children
            .iter_descendants_depth_first(root)
            .find(|e| self.preferred.contains(*e))
            .and_then(|marked| self.first(marked))
            .or_else(|| self.first(root))
    }
}

#[derive(Default)]
struct Held {
    dir: Option<CompassOctant>,
    arrow: bool,
    timer: f32,
}

fn pressed_direction(
    keys: &ButtonInput<KeyCode>,
    pad: Option<&Gamepad>,
) -> Option<(CompassOctant, bool)> {
    use CompassOctant::{East, North, South, West};
    for (code, dir) in [
        (KeyCode::ArrowUp, North),
        (KeyCode::ArrowDown, South),
        (KeyCode::ArrowLeft, West),
        (KeyCode::ArrowRight, East),
    ] {
        if keys.pressed(code) {
            return Some((dir, true));
        }
    }
    if let Some(pad) = pad {
        for (button, dir) in [
            (GamepadButton::DPadUp, North),
            (GamepadButton::DPadDown, South),
            (GamepadButton::DPadLeft, West),
            (GamepadButton::DPadRight, East),
        ] {
            if pad.pressed(button) {
                return Some((dir, false));
            }
        }
        let stick = pad.left_stick();
        if stick.length() > STICK_THRESHOLD {
            let dir = if stick.x.abs() > stick.y.abs() {
                if stick.x > 0.0 { East } else { West }
            } else if stick.y > 0.0 {
                North
            } else {
                South
            };
            return Some((dir, false));
        }
    }
    None
}

/// Directional navigation, with key repeat.
fn navigate(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pad: Pad,
    scopes: Res<Scopes>,
    grab: Res<Grab>,
    mut held: Local<Held>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    start: FirstFocus,
    nodes: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    parents: Query<&ChildOf>,
    labelled: Query<(), With<Labelled>>,
    adjustable: Query<(Has<Slider>, Has<Tab>, Has<TextInput>, Has<Stepper>)>,
    mut commands: Commands,
) {
    if grab.0.is_some() {
        return;
    }
    let wanted = pressed_direction(&keys, pad.get());
    let dt = time.delta_secs();
    let fire = match (wanted, held.dir) {
        (Some((dir, _)), previous) if previous != Some(dir) => {
            held.timer = REPEAT_DELAY;
            true
        }
        (Some(_), _) => {
            held.timer -= dt;
            if held.timer <= 0.0 {
                held.timer = REPEAT_EVERY;
                true
            } else {
                false
            }
        }
        (None, _) => false,
    };
    held.dir = wanted.map(|(dir, _)| dir);
    held.arrow = wanted.is_some_and(|(_, arrow)| arrow);
    let Some((dir, arrow)) = wanted.filter(|_| fire) else {
        return;
    };
    let Some(top) = scopes.top() else { return };

    let current = focus
        .get()
        .filter(|e| start.is_focusable(*e) && inside(*e, top, &parents));
    let Some(current) = current else {
        // Nothing focused in this layer: the first press only shows where the focus is.
        if let Some(first) = start.of(top) {
            focus.set(first, FocusCause::Navigated);
        }
        visible.0 = true;
        return;
    };
    if !visible.0 {
        // The ring was hidden by the mouse: the first press shows it where it is.
        visible.0 = true;
        return;
    }

    let horizontal = matches!(dir, CompassOctant::East | CompassOctant::West);
    let step = if dir == CompassOctant::East { 1 } else { -1 };
    if horizontal {
        let (slider, tab, line, stepper) = adjustable.get(current).unwrap_or_default();
        // Sliders, tabs and lines of text read the arrow keys themselves.
        if (slider || tab || line) && arrow {
            return;
        }
        if slider || tab || stepper {
            commands.trigger(UiAdjust {
                entity: current,
                delta: step,
            });
            return;
        }
    }

    let place = |entity: Entity| -> Option<Rect> {
        let (node, transform, shown) = nodes.get(entity).ok()?;
        if node.is_empty() || !shown.get() {
            return None;
        }
        let (scale, _, centre) = transform.to_scale_angle_translation();
        let centre = centre * node.inverse_scale_factor();
        let half = node.size() * node.inverse_scale_factor() * scale / 2.0;
        Some(Rect::from_corners(centre - half, centre + half))
    };
    let area = |entity: Entity| -> Option<FocusableArea> {
        let mut own = place(entity)?;
        let line = parents
            .iter_ancestors(entity)
            .find(|e| labelled.contains(*e))
            .filter(|line| start.first(*line) == Some(entity));
        if let Some(line) = line.and_then(place) {
            own.min.x = own.min.x.min(line.min.x);
        }
        Some(FocusableArea {
            entity,
            position: own.center(),
            size: own.size(),
        })
    };
    let Some(origin) = area(current) else { return };
    let candidates: Vec<FocusableArea> = start
        .children
        .iter_descendants(top)
        .filter(|e| start.is_focusable(*e))
        .filter_map(area)
        .collect();
    if let Some(next) = next_widget(&origin, dir, &candidates) {
        focus.set(next, FocusCause::Navigated);
    } else if horizontal {
        // A widget that changes by left and right takes them when there is nowhere to go.
        commands.trigger(UiAdjust {
            entity: current,
            delta: step,
        });
    }
}

/// Gamepad south button, back button and shoulders.
fn pad_buttons(
    pad: Pad,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    scopes: Res<Scopes>,
    focusables: Query<(), With<Focusable>>,
    dialogs: Query<(), With<ModalDialog>>,
    children: Query<&Children>,
    barriers: Query<Entity, With<bevy::ui_widgets::ModalDialogBarrier>>,
    roots: Query<&NavScope>,
    mut tab_steps: MessageWriter<UiTabStep>,
    mut backs: MessageWriter<UiBack>,
    mut taken: ResMut<BackTaken>,
    mut grab: ResMut<Grab>,
    mut commands: Commands,
) {
    let used = std::mem::take(&mut taken.0);
    if scopes
        .top()
        .is_some_and(|top| roots.get(top) == Ok(&NavScope::COVER))
    {
        return;
    }
    let mut confirm = false;
    let mut back = keys.just_pressed(KeyCode::Escape) && !used;
    let mut tab_step = 0;
    if let Some(pad) = pad.get() {
        confirm |= pad.just_pressed(GamepadButton::South);
        back |= pad.just_pressed(GamepadButton::East);
        if pad.just_pressed(GamepadButton::LeftTrigger) {
            tab_step -= 1;
        }
        if pad.just_pressed(GamepadButton::RightTrigger) {
            tab_step += 1;
        }
    }
    if confirm && let Some(entity) = focus.get().filter(|e| focusables.contains(*e)) {
        commands.trigger(UiConfirm { entity });
    }
    if tab_step != 0 {
        tab_steps.write(UiTabStep(tab_step));
    }
    if back && grab.0.take().is_none() {
        // A dialog on top takes the "back" by closing itself.
        let top = scopes.top();
        let modal = top.and_then(|top| {
            barriers.get(top).ok().filter(|_| {
                children
                    .get(top)
                    .is_ok_and(|kids| kids.iter().any(|k| dialogs.contains(k)))
            })
        });
        match modal {
            Some(barrier) => commands.trigger(RequestClose { source: barrier }),
            None => {
                backs.write(UiBack);
            }
        }
    }
}

/// The pointer coming over a widget moves the focus there, quietly. A line of text takes and gives
/// up the focus by a click only, or a nudge of the mouse would decide where the typing goes.
fn hover_focus(
    over: On<PointerOver>,
    focusables: Query<(), With<Focusable>>,
    lines: Query<(), With<TextInput>>,
    parents: Query<&ChildOf>,
    scopes: Res<Scopes>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    if over.entity != over.original_event_target() {
        return;
    }
    let target = over.entity;
    let hit = std::iter::once(target)
        .chain(parents.iter_ancestors(target))
        .find(|e| focusables.contains(*e));
    let Some(hit) = hit.filter(|e| !lines.contains(*e)) else {
        return;
    };
    if focus.get().is_some_and(|now| lines.contains(now)) {
        return;
    }
    let in_top = scopes.top().is_none_or(|top| inside(hit, top, &parents));
    if in_top && focus.get() != Some(hit) {
        focus.set(hit, FocusCause::Navigated);
        visible.0 = false;
    }
}

/// A focused row of a scrolling list is brought into view.
fn scroll_to_focus(focus: Res<InputFocus>, mut commands: Commands) {
    if focus.is_changed()
        && let Some(entity) = focus.get()
    {
        commands.trigger(ScrollIntoView { entity });
    }
}

/// Slider step from [`UiAdjust`] for the widgets that read arrow keys but not the gamepad.
fn adjust_slider(ev: On<UiAdjust>, sliders: Query<(), With<Slider>>, mut commands: Commands) {
    if sliders.contains(ev.entity) {
        commands.trigger(SetSliderValue {
            entity: ev.entity,
            change: SliderValueChange::RelativeStep(ev.delta as f32),
        });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<InputDevice>()
        .init_resource::<Scopes>()
        .init_resource::<BackTaken>()
        .init_resource::<Grab>()
        .register_type::<InputDevice>()
        .add_message::<UiBack>()
        .add_message::<UiTabStep>()
        .add_observer(hover_focus)
        .add_observer(adjust_slider)
        .add_systems(
            Update,
            (
                track_device,
                update_scopes,
                navigate,
                pad_buttons,
                scroll_to_focus,
            )
                .chain()
                .in_set(Navigate),
        );
}
