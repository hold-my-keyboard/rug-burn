//! Slider on the headless [`Slider`]: a fat rail with a fill, a chunky thumb and a readout.
//!
//! `ui::slider(SliderSpec::new(0.0, 1.0, 0.8).percent())`; react to [`ValueChange<f32>`] on the
//! entity. `is_final` is false while dragging, so settings can apply live and save at the end.

use super::nav::Focusable;
use super::skin::{Motion, Skin};
use super::theme::{self, Face, color, edge, size};
use bevy::prelude::*;
use bevy::ui_widgets::{
    Slider, SliderPrecision, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
    observe, slider_self_update,
};

const HEIGHT: f32 = 48.0;
const THUMB: f32 = 40.0;
const RAIL: f32 = 18.0;
/// Space kept to the right of the slider for the number.
const READOUT: f32 = 110.0;

/// How the number next to a slider is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderFormat {
    /// 0.0 to 1.0 as a percentage.
    Percent,
    #[default]
    Whole,
    /// One decimal.
    Tenths,
    /// Two decimals.
    Hundredths,
    /// A factor: `1.5x`.
    Times,
    /// Whole seconds.
    Seconds,
}

impl SliderFormat {
    pub fn show(self, value: f32) -> String {
        match self {
            Self::Percent => format!("{:.0}%", value * 100.0),
            Self::Whole => format!("{value:.0}"),
            Self::Tenths => format!("{value:.1}"),
            Self::Hundredths => format!("{value:.2}"),
            Self::Times => format!("{value:.2}x"),
            Self::Seconds => format!("{value:.0} s"),
        }
    }
}

/// Describes a slider for [`slider`].
#[derive(Clone, Copy, Debug)]
pub struct SliderSpec {
    pub min: f32,
    pub max: f32,
    pub value: f32,
    /// Change per arrow key press.
    pub step: f32,
    pub format: SliderFormat,
    /// Width of the rail in design pixels.
    pub width: f32,
}

impl SliderSpec {
    pub fn new(min: f32, max: f32, value: f32) -> Self {
        Self {
            min,
            max,
            value,
            step: (max - min) / 20.0,
            format: SliderFormat::Whole,
            width: 420.0,
        }
    }

    pub fn percent(mut self) -> Self {
        self.format = SliderFormat::Percent;
        self
    }

    pub fn format(mut self, format: SliderFormat) -> Self {
        self.format = format;
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

#[derive(Component)]
struct Look {
    width: f32,
    format: SliderFormat,
}

#[derive(Component)]
struct Fill;

#[derive(Component)]
struct Readout;

/// A slider with its number. Leaves [`READOUT`] of room on its right.
pub fn slider(spec: SliderSpec) -> impl Bundle {
    let span = (spec.max - spec.min).max(f32::EPSILON);
    let digits = if spec.step >= 1.0 {
        0
    } else {
        (-spec.step.log10()).ceil().clamp(0.0, 4.0) as i32 + 1
    };
    let invisible = Skin {
        fill: color::CLEAR,
        lit: color::CLEAR,
        pressed: color::CLEAR,
        on: color::CLEAR,
        disabled: color::CLEAR,
        depth: 0.0,
        grow: 0.0,
        tilt: 0.0,
        flat: true,
        ..Skin::PAPER
    };
    (
        Name::new("Slider"),
        Slider {
            track_click: TrackClick::Snap,
            ..default()
        },
        SliderValue(spec.value),
        SliderRange::new(spec.min, spec.max),
        SliderStep(spec.step),
        SliderPrecision(digits),
        Focusable,
        invisible,
        Look {
            width: spec.width,
            format: spec.format,
        },
        Node {
            width: px(spec.width),
            height: px(HEIGHT),
            margin: UiRect::right(px(READOUT)),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        observe(slider_self_update),
        children![
            // Rail with the fill inside it.
            (
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px((HEIGHT - RAIL) / 2.0 - edge::NORMAL),
                    height: px(RAIL + edge::NORMAL * 2.0),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(color::PAPER_DIM),
                BorderColor::all(color::INK),
                children![(
                    Fill,
                    Node {
                        height: percent(100),
                        width: percent(100.0 * (spec.value - spec.min) / span),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(color::ORANGE),
                )],
            ),
            // The thumb moves inside a track that is one thumb shorter, as the widget expects.
            (
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(THUMB),
                    top: px(0),
                    bottom: px(0),
                    ..default()
                },
                children![(
                    SliderThumb,
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(100.0 * (spec.value - spec.min) / span),
                        width: px(THUMB),
                        height: px(HEIGHT),
                        border: UiRect::all(px(edge::NORMAL)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(color::ORANGE),
                    BorderColor::all(color::INK),
                    BoxShadow::new(color::INK, px(0), px(5), px(0), px(0)),
                )],
            ),
            (
                Readout,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(100),
                    top: px(0),
                    bottom: px(0),
                    margin: UiRect::left(px(24)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![theme::text(
                    spec.format.show(spec.value),
                    Face::Display,
                    size::BODY,
                    color::INK
                )],
            ),
        ],
    )
}

/// Moves thumb and fill and rewrites the number when the value, or the look, changes.
fn follow(
    sliders: Query<
        (&SliderValue, &SliderRange, &Look, &Motion, &Children),
        Or<(Changed<SliderValue>, Changed<Motion>, Changed<SliderRange>)>,
    >,
    mut nodes: Query<&mut Node>,
    thumbs: Query<(), With<SliderThumb>>,
    fills: Query<(), With<Fill>>,
    readouts: Query<&Children, With<Readout>>,
    mut texts: Query<&mut Text>,
    mut colors: Query<&mut BackgroundColor>,
    kids: Query<&Children>,
) {
    for (value, range, look, motion, children) in &sliders {
        let at = range.thumb_position(value.0).clamp(0.0, 1.0);
        let lit = motion.hover.max(motion.focus).max(motion.press);
        let thumb_color = color::ORANGE.mix(&color::ORANGE_LIT, lit);
        let mut stack: Vec<Entity> = children.iter().collect();
        while let Some(entity) = stack.pop() {
            if thumbs.contains(entity) {
                if let Ok(mut node) = nodes.get_mut(entity) {
                    node.left = percent(at * 100.0);
                }
                if let Ok(mut fill) = colors.get_mut(entity) {
                    fill.0 = thumb_color;
                }
            } else if fills.contains(entity) {
                // The fill reaches the middle of the thumb.
                let reach = (THUMB / 2.0 + at * (look.width - THUMB)) / look.width;
                if let Ok(mut node) = nodes.get_mut(entity) {
                    node.width = percent(reach * 100.0);
                }
            } else if let Ok(inner) = readouts.get(entity) {
                for text in inner.iter() {
                    if let Ok(mut text) = texts.get_mut(text) {
                        let shown = look.format.show(value.0);
                        if text.0 != shown {
                            text.0 = shown;
                        }
                    }
                }
            }
            if let Ok(more) = kids.get(entity) {
                stack.extend(more.iter());
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, follow.after(super::skin::animate));
}
