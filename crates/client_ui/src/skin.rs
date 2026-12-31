//! How a widget looks in each state, and the short animations between them.
//!
//! Put a [`Skin`] on any node that is a widget. It follows hover, press, focus, disabled and
//! checked or selected state on its own: colour, a small tilt and grow, the sticker thickness
//! under it and the focus ring. Text inside it that should follow (dimmed when disabled) carries
//! a [`SkinText`].

use super::theme::{color, edge};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed, Selected, ShadowStyle};

/// How fast each state fades in, per second. Short on purpose: a toy clicks, it does not glide.
const HOVER_RATE: f32 = 16.0;
const PRESS_RATE: f32 = 34.0;
const FOCUS_RATE: f32 = 18.0;
const ON_RATE: f32 = 14.0;
const OFF_RATE: f32 = 12.0;
/// A pose closer than this to its goal snaps there, so resting widgets cost nothing.
const SNAP: f32 = 0.003;
/// Width of the focus ring and its gap to the widget, in design pixels.
const RING_WIDTH: f32 = 5.0;
const RING_GAP: f32 = 4.0;
/// Pulse of the focus ring, in radians per second.
const RING_PULSE: f32 = 5.0;

/// Colours and proportions of a widget in each of its states.
#[derive(Component, Clone, Copy, Debug)]
#[require(
    Motion,
    BackgroundColor,
    BorderColor,
    UiTransform,
    BoxShadow,
    Outline,
    Hovered
)]
pub struct Skin {
    pub fill: Color,
    /// Fill under the pointer or the focus.
    pub lit: Color,
    pub pressed: Color,
    /// Fill while checked or selected.
    pub on: Color,
    pub disabled: Color,
    /// Outline and sticker shadow.
    pub edge: Color,
    /// Text on this widget.
    pub text: Color,
    /// How thick the sticker is, in design pixels. It sinks flat when pressed.
    pub depth: f32,
    /// Growth when lit: 0.04 is 4 %.
    pub grow: f32,
    /// Tilt when lit, in degrees.
    pub tilt: f32,
    /// Draws no outline ring or tilt: for things that are only parts of other widgets.
    pub flat: bool,
}

impl Skin {
    /// Cream paper: the ordinary button.
    pub const PAPER: Self = Self {
        fill: color::PAPER,
        lit: color::PAPER_LIT,
        pressed: color::PAPER_DIM,
        on: color::YELLOW,
        disabled: color::GREY,
        edge: color::INK,
        text: color::INK,
        depth: 7.0,
        grow: 0.035,
        tilt: 0.6,
        flat: false,
    };
    /// Track orange: the one action a screen is about.
    pub const ORANGE: Self = Self {
        fill: color::ORANGE,
        lit: color::ORANGE_LIT,
        pressed: color::ORANGE_DEEP,
        on: color::YELLOW,
        text: color::INK,
        ..Self::PAPER
    };
    /// Blue: information and secondary choices.
    pub const BLUE: Self = Self {
        fill: color::BLUE,
        lit: color::BLUE_LIT,
        pressed: Color::srgb(0.12, 0.30, 0.70),
        on: color::YELLOW,
        text: color::WHITE,
        ..Self::PAPER
    };
    /// Red: destructive.
    pub const RED: Self = Self {
        fill: color::RED,
        lit: color::RED_LIT,
        pressed: Color::srgb(0.65, 0.12, 0.10),
        on: color::YELLOW,
        text: color::WHITE,
        ..Self::PAPER
    };
    /// A row in a list: flat paper that lights up and takes the selection colour.
    pub const ROW: Self = Self {
        depth: 0.0,
        grow: 0.0,
        tilt: 0.0,
        on: color::YELLOW,
        ..Self::PAPER
    };
    /// A tab: paper that turns yellow when it is the open one.
    pub const TAB: Self = Self {
        depth: 5.0,
        grow: 0.0,
        tilt: 0.0,
        on: color::YELLOW,
        ..Self::PAPER
    };
    /// A card that can be picked: paper with the selection shown by a yellow face.
    pub const CARD: Self = Self {
        depth: 8.0,
        grow: 0.02,
        tilt: 0.4,
        on: color::YELLOW,
        ..Self::PAPER
    };
}

/// The animated state of a [`Skin`], each 0 to 1.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub hover: f32,
    pub press: f32,
    pub focus: f32,
    /// Checked or selected.
    pub on: f32,
    pub disabled: f32,
    /// False until the first frame, which snaps instead of animating.
    placed: bool,
}

/// Text that dims with its widget when disabled and takes the skin's text colour.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct SkinText;

fn approach(value: &mut f32, goal: f32, rate: f32, dt: f32) {
    let next = *value + (goal - *value) * (1.0 - (-rate * dt).exp());
    *value = if (next - goal).abs() < SNAP {
        goal
    } else {
        next
    };
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        a.mix(&b, t)
    }
}

/// Moves every [`Motion`] towards what its widget is doing, and draws the result.
pub(super) fn animate(
    time: Res<Time<Real>>,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    mut widgets: Query<(
        Entity,
        &Skin,
        &mut Motion,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        Has<Checked>,
        Has<Selected>,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut UiTransform,
        &mut BoxShadow,
        &mut Outline,
    )>,
) {
    let dt = time.delta_secs().min(0.1);
    let pulse = 0.78 + 0.22 * (time.elapsed_secs() * RING_PULSE).sin();
    for (
        entity,
        skin,
        mut motion,
        hovered,
        pressed,
        disabled,
        checked,
        selected,
        mut fill,
        mut border,
        mut transform,
        mut shadow,
        mut ring,
    ) in &mut widgets
    {
        let focused = focus.get() == Some(entity);
        let goal = Motion {
            hover: f32::from(hovered.get() && !disabled),
            press: f32::from(pressed && !disabled),
            focus: f32::from(focused && visible.0 && !disabled),
            on: f32::from(checked || selected),
            disabled: f32::from(disabled),
            placed: true,
        };
        let mut next = *motion;
        if next.placed {
            approach(&mut next.hover, goal.hover, HOVER_RATE, dt);
            approach(&mut next.press, goal.press, PRESS_RATE, dt);
            approach(&mut next.focus, goal.focus, FOCUS_RATE, dt);
            approach(&mut next.on, goal.on, ON_RATE, dt);
            approach(&mut next.disabled, goal.disabled, OFF_RATE, dt);
        } else {
            next = goal;
        }
        // A focused widget pulses its ring, so something is always changing while one has focus.
        let pulsing = next.focus > 0.0;
        if next == *motion && !pulsing {
            continue;
        }
        *motion = next;
        let lit = next.hover.max(next.focus * 0.8);

        let mut face = mix(skin.fill, skin.lit, lit);
        face = mix(face, skin.on, next.on);
        face = mix(face, skin.pressed, next.press);
        face = mix(face, skin.disabled, next.disabled);
        if fill.0 != face {
            fill.0 = face;
        }
        let rim = mix(skin.edge, color::GREY, next.disabled * 0.6);
        if border.top != rim {
            *border = BorderColor::all(rim);
        }

        // Sticker: grows and tilts when lit, sinks when pressed.
        let grow = if skin.flat { 0.0 } else { skin.grow * lit };
        let squash = 1.0 - 0.02 * next.press;
        let scale = Vec2::splat((1.0 + grow) * squash);
        let sink = skin.depth * next.press;
        let wobble = if skin.flat { 0.0 } else { -skin.tilt * lit };
        let pose = UiTransform {
            translation: Val2::px(0.0, sink),
            scale,
            rotation: Rot2::degrees(wobble),
        };
        if *transform != pose {
            *transform = pose;
        }
        let thick = (skin.depth * (1.0 - next.press)).max(0.0);
        // The focus ring is a yellow halo with an ink line round it: it shows on paper, on
        // orange and on the dark scene behind.
        let halo = RING_GAP * next.focus;
        let mut layers = BoxShadow(Vec::with_capacity(2));
        if next.focus > 0.0 {
            layers.0.push(ShadowStyle {
                color: color::YELLOW.with_alpha(next.focus * pulse),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(0.0),
                spread_radius: Val::Px(halo + RING_WIDTH * next.focus),
                blur_radius: Val::Px(0.0),
            });
        }
        // Without thickness there is no slab: it would show through a see-through widget.
        if thick > 0.0 {
            layers.0.push(ShadowStyle {
                color: mix(skin.edge, Color::NONE, next.disabled * 0.5),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(thick),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(0.0),
            });
        }
        if *shadow != layers {
            *shadow = layers;
        }
        let line = Outline::new(
            Val::Px(edge::THIN * 1.5),
            Val::Px(halo + RING_WIDTH * next.focus),
            color::INK.with_alpha(next.focus),
        );
        if *ring != line {
            *ring = line;
        }
    }
}

/// Text follows the skin of the widget it sits in.
pub(super) fn tint_text(
    skins: Query<(&Skin, &Motion, Option<&Children>), Changed<Motion>>,
    nested: Query<(), With<Skin>>,
    children: Query<&Children>,
    mut texts: Query<&mut TextColor, With<SkinText>>,
) {
    for (skin, motion, direct) in &skins {
        let Some(direct) = direct else { continue };
        let tint = mix(skin.text, color::INK_SOFT.with_alpha(0.55), motion.disabled);
        let mut stack: Vec<Entity> = direct.iter().collect();
        while let Some(entity) = stack.pop() {
            if let Ok(mut text) = texts.get_mut(entity)
                && text.0 != tint
            {
                text.0 = tint;
            }
            // A widget inside a widget (a stepper's arrows) paints its own text.
            if nested.contains(entity) {
                continue;
            }
            if let Ok(more) = children.get(entity) {
                stack.extend(more.iter());
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (animate, tint_text).chain());
}
