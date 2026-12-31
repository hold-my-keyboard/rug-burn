//! A field to pick two numbers at once with a knob: the shade of a colour, the place of a sticker.
//!
//! `ui::plane(PlaneSpec::new(Vec2::new(300.0, 160.0), Vec2::splat(0.5)))`; put an `ImageNode` or a
//! `BackgroundColor` on the entity for what lies under the knob. [`PlaneMoved`] tells the new
//! value; `is_final` is false while dragging. [`Plane::value`] can be set from code.
//!
//! With a keyboard or gamepad: confirm takes hold of the knob, the arrows or the left stick move
//! it, confirm or back lets go.

use super::nav::{Focusable, Grab, Pad, UiConfirm};
use super::theme::{color, edge, radius};
use bevy::input::ButtonState;
use bevy::input::gamepad::GamepadButton;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocus, InputFocusVisible};
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerPress, PointerRelease};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, ComputedUiRenderTargetInfo, UiGlobalTransform};

/// How far the knob goes per second when it is moved without a mouse.
const SPEED: f32 = 0.55;

/// Describes a plane for [`plane`].
#[derive(Clone, Copy, Debug)]
pub struct PlaneSpec {
    size: Vec2,
    value: Vec2,
    knob: f32,
    flat: bool,
}

impl PlaneSpec {
    /// `size` in design pixels, `value` from 0 to 1, x to the right and y down.
    pub fn new(size: Vec2, value: Vec2) -> Self {
        Self {
            size,
            value,
            knob: 30.0,
            flat: false,
        }
    }

    /// Only left and right, like the strip of hues.
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self.value.y = 0.5;
        self
    }

    /// Diameter of the knob.
    pub fn knob(mut self, size: f32) -> Self {
        self.knob = size;
        self
    }
}

/// The state of a plane. Change `value` to move the knob from code.
#[derive(Component, Clone, Copy, Debug)]
pub struct Plane {
    pub value: Vec2,
    flat: bool,
}

/// The person moved the knob.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct PlaneMoved {
    pub entity: Entity,
    pub value: Vec2,
    pub is_final: bool,
}

/// The ring on a plane. Give it a `BackgroundColor` to show what is picked.
#[derive(Component)]
pub struct PlaneKnob;

/// A field with a knob in it.
pub fn plane(spec: PlaneSpec) -> impl Bundle {
    let half = px(-spec.knob / 2.0);
    (
        Name::new("Plane"),
        Plane {
            value: spec.value,
            flat: spec.flat,
        },
        Focusable,
        Node {
            width: px(spec.size.x),
            height: px(spec.size.y),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            flex_shrink: 0.0,
            ..default()
        },
        BorderColor::all(color::INK),
        Outline {
            width: px(edge::NORMAL),
            offset: px(3),
            color: color::CLEAR,
        },
        children![(
            PlaneKnob,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: percent(spec.value.x * 100.0),
                top: percent(spec.value.y * 100.0),
                width: px(spec.knob),
                height: px(spec.knob),
                margin: UiRect::new(half, px(0), half, px(0)),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(color::WHITE),
            // A dark line round the white ring: it shows on every colour.
            Outline {
                width: px(3),
                offset: px(0),
                color: color::INK,
            },
        )],
    )
}

type Area = (
    &'static mut Plane,
    &'static ComputedNode,
    &'static ComputedUiRenderTargetInfo,
    &'static UiGlobalTransform,
);

/// Moves the knob under the pointer.
fn follow_pointer(
    entity: Entity,
    pointer: Vec2,
    planes: &mut Query<Area>,
    ui_scale: f32,
    is_final: bool,
    commands: &mut Commands,
) {
    let Ok((mut plane, node, target, transform)) = planes.get_mut(entity) else {
        return;
    };
    let Some(inverse) = transform.try_inverse() else {
        return;
    };
    let local = inverse.transform_point2(pointer * target.scale_factor() / ui_scale);
    let field = node.content_box();
    let mut value =
        ((local - field.min) / field.size().max(Vec2::ONE)).clamp(Vec2::ZERO, Vec2::ONE);
    if plane.flat {
        value.y = 0.5;
    }
    plane.value = value;
    commands.trigger(PlaneMoved {
        entity,
        value,
        is_final,
    });
}

fn press(
    ev: On<PointerPress>,
    mut planes: Query<Area>,
    ui_scale: Res<UiScale>,
    mut commands: Commands,
) {
    if ev.button == PointerButton::Primary {
        let at = ev.pointer.position;
        follow_pointer(ev.entity, at, &mut planes, ui_scale.0, false, &mut commands);
    }
}

fn drag(
    ev: On<PointerDrag>,
    mut planes: Query<Area>,
    ui_scale: Res<UiScale>,
    mut commands: Commands,
) {
    if ev.button == PointerButton::Primary {
        let at = ev.pointer.position;
        follow_pointer(ev.entity, at, &mut planes, ui_scale.0, false, &mut commands);
    }
}

/// The value counts once the button is up, after a click as well as after a drag.
fn settle(entity: Entity, planes: &Query<&Plane>, commands: &mut Commands) {
    if let Ok(plane) = planes.get(entity) {
        commands.trigger(PlaneMoved {
            entity,
            value: plane.value,
            is_final: true,
        });
    }
}

fn release(ev: On<PointerRelease>, planes: Query<&Plane>, mut commands: Commands) {
    settle(ev.entity, &planes, &mut commands);
}

fn drag_end(ev: On<PointerDragEnd>, planes: Query<&Plane>, mut commands: Commands) {
    settle(ev.entity, &planes, &mut commands);
}

fn toggle(entity: Entity, planes: &Query<&Plane>, grab: &mut Grab, commands: &mut Commands) {
    if !planes.contains(entity) {
        return;
    }
    if grab.0.take() == Some(entity) {
        settle(entity, planes, commands);
    } else {
        grab.0 = Some(entity);
    }
}

fn confirm(
    ev: On<UiConfirm>,
    planes: Query<&Plane>,
    mut grab: ResMut<Grab>,
    mut commands: Commands,
) {
    toggle(ev.entity, &planes, &mut grab, &mut commands);
}

fn enter_key(
    mut ev: On<FocusedInput<KeyboardInput>>,
    planes: Query<&Plane>,
    mut grab: ResMut<Grab>,
    mut commands: Commands,
) {
    let wanted = ev.input.state == ButtonState::Pressed
        && !ev.input.repeat
        && matches!(ev.input.logical_key, Key::Enter | Key::Space);
    if wanted && planes.contains(ev.focused_entity) {
        ev.propagate(false);
        toggle(ev.focused_entity, &planes, &mut grab, &mut commands);
    }
}

/// Moves a knob that is held by keys or stick.
fn steer(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pad: Pad,
    grab: Res<Grab>,
    mut planes: Query<&mut Plane>,
    mut commands: Commands,
) {
    let Some((entity, mut plane)) = grab
        .0
        .and_then(|e| planes.get_mut(e).ok().map(|plane| (e, plane)))
    else {
        return;
    };
    let mut lean = Vec2::ZERO;
    for (key, way) in [
        (KeyCode::ArrowLeft, Vec2::NEG_X),
        (KeyCode::ArrowRight, Vec2::X),
        (KeyCode::ArrowUp, Vec2::NEG_Y),
        (KeyCode::ArrowDown, Vec2::Y),
    ] {
        if keys.pressed(key) {
            lean += way;
        }
    }
    if let Some(pad) = pad.get() {
        let stick = pad.left_stick();
        if stick.length() > 0.15 {
            lean += Vec2::new(stick.x, -stick.y);
        }
        for (button, way) in [
            (GamepadButton::DPadLeft, Vec2::NEG_X),
            (GamepadButton::DPadRight, Vec2::X),
            (GamepadButton::DPadUp, Vec2::NEG_Y),
            (GamepadButton::DPadDown, Vec2::Y),
        ] {
            if pad.pressed(button) {
                lean += way;
            }
        }
    }
    if plane.flat {
        lean.y = 0.0;
    }
    if lean == Vec2::ZERO {
        return;
    }
    let step = lean.clamp_length_max(1.0) * SPEED * time.delta_secs().min(0.05);
    let value = (plane.value + step).clamp(Vec2::ZERO, Vec2::ONE);
    if value != plane.value {
        plane.value = value;
        commands.trigger(PlaneMoved {
            entity,
            value,
            is_final: false,
        });
    }
}

/// Puts the knob where the value is, and shows who has the focus.
fn follow(
    planes: Query<(Entity, Ref<Plane>, &Children)>,
    mut outlines: Query<&mut Outline>,
    mut knobs: Query<&mut Node, With<PlaneKnob>>,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    grab: Res<Grab>,
) {
    for (entity, plane, children) in &planes {
        if plane.is_changed() {
            for child in children {
                if let Ok(mut knob) = knobs.get_mut(*child) {
                    knob.left = percent(plane.value.x * 100.0);
                    knob.top = percent(plane.value.y * 100.0);
                }
            }
        }
        if let Ok(mut outline) = outlines.get_mut(entity) {
            let tint = if grab.0 == Some(entity) {
                color::ORANGE
            } else if visible.0 && focus.get() == Some(entity) {
                color::YELLOW
            } else {
                color::CLEAR
            };
            if outline.color != tint {
                outline.color = tint;
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(press)
        .add_observer(drag)
        .add_observer(release)
        .add_observer(drag_end)
        .add_observer(confirm)
        .add_observer(enter_key)
        .add_systems(Update, (steer, follow).chain());
}
