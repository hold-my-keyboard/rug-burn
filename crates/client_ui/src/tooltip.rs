//! Tooltips: a small ink bubble that appears over a widget after the pointer rests on it, or
//! after the focus has rested on it for longer. Disabled widgets use it to say why.
//!
//! Add `Tooltip::new("Costs 6 heat")` to any widget.

use super::theme::{self, Face, color, edge, radius, size};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, ComputedUiRenderTargetInfo, UiGlobalTransform};

/// The least room between a bubble and the edge of the window.
const EDGE: f32 = 12.0;
/// Seconds the pointer, or the keyboard focus, has to rest before the bubble shows.
const HOVER_DELAY: f32 = 0.45;
const FOCUS_DELAY: f32 = 0.8;

/// Where the bubble sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Above,
    Below,
}

/// Text that explains a widget.
#[derive(Component, Clone, Debug)]
#[require(Hovered, Dwell)]
pub struct Tooltip {
    pub text: String,
    pub side: Side,
}

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            side: Side::Above,
        }
    }

    pub fn below(mut self) -> Self {
        self.side = Side::Below;
        self
    }
}

/// How long the widget has been hovered or focused, and its bubble if it has one.
#[derive(Component, Default)]
pub struct Dwell {
    seconds: f32,
    bubble: Option<Entity>,
}

#[derive(Component)]
struct Bubble;

fn drive(
    time: Res<Time<Real>>,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    mut widgets: Query<(Entity, &Tooltip, &Hovered, &mut Dwell)>,
    mut texts: Query<&mut Text>,
    kids: Query<&Children>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, tooltip, hovered, mut dwell) in &mut widgets {
        let by_focus = focus.get() == Some(entity) && visible.0;
        let wanted = if hovered.get() {
            HOVER_DELAY
        } else if by_focus {
            FOCUS_DELAY
        } else {
            f32::INFINITY
        };
        if wanted.is_infinite() {
            dwell.seconds = 0.0;
        } else {
            dwell.seconds += dt;
        }
        let show = dwell.seconds >= wanted;
        match (show, dwell.bubble) {
            (true, None) => {
                let above = tooltip.side == Side::Above;
                let bubble = commands
                    .spawn((bubble_bundle(&tooltip.text, above), ChildOf(entity)))
                    .id();
                dwell.bubble = Some(bubble);
            }
            (false, Some(bubble)) => {
                commands.entity(bubble).despawn();
                dwell.bubble = None;
            }
            (true, Some(bubble)) => {
                // The text may have changed while it was showing.
                if let Ok(inner) = kids.get(bubble) {
                    for child in inner.iter() {
                        if let Ok(mut text) = texts.get_mut(child)
                            && text.0 != tooltip.text
                        {
                            text.0 = tooltip.text.clone();
                        }
                    }
                }
            }
            (false, None) => {}
        }
    }
}

fn bubble_bundle(text: &str, above: bool) -> impl Bundle {
    let mut node = Node {
        position_type: PositionType::Absolute,
        left: percent(50),
        padding: UiRect::axes(px(16), px(9)),
        border: UiRect::all(px(edge::THIN)),
        border_radius: BorderRadius::all(px(radius::SMALL)),
        ..default()
    };
    if above {
        node.bottom = percent(100);
        node.margin = UiRect::bottom(px(14));
    } else {
        node.top = percent(100);
        node.margin = UiRect::top(px(14));
    }
    (
        Name::new("Tooltip"),
        Bubble,
        node,
        UiTransform::from_translation(Val2::percent(-50.0, 0.0)),
        GlobalZIndex(500),
        Pickable::IGNORE,
        BackgroundColor(color::INK),
        BorderColor::all(color::PAPER),
        children![(
            theme::text(text, Face::Bold, size::CAPTION, color::PAPER),
            TextLayout::new(Justify::Center, LineBreak::NoWrap),
            Pickable::IGNORE,
        )],
    )
}

/// Bubbles near the edge of the window slide inwards until all of their text can be read.
fn keep_inside(
    mut bubbles: Query<
        (
            &ComputedNode,
            &ComputedUiRenderTargetInfo,
            &UiGlobalTransform,
            &mut Node,
        ),
        With<Bubble>,
    >,
) {
    for (computed, target, place, mut node) in &mut bubbles {
        // Not laid out yet.
        if computed.is_empty() {
            continue;
        }
        let to_design = computed.inverse_scale_factor();
        let half = computed.size().x * to_design / 2.0;
        let room = target.physical_size().x as f32 * to_design;
        let shift = match node.margin.left {
            Val::Px(shift) => shift,
            _ => 0.0,
        };
        let centre = place.translation.x * to_design - shift;
        let least = half + EDGE;
        let wanted = centre.clamp(least, (room - least).max(least)) - centre;
        if (wanted - shift).abs() > 0.5 {
            node.margin.left = px(wanted);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (drive, keep_inside).chain());
}
