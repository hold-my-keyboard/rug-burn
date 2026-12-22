//! Progress bar: an orange fill in an ink-rimmed trough that eases to its value.
//!
//! `ui::progress_bar(0.0)`, then set [`Progress::value`] (0 to 1) as work gets done.

use super::card::stripes;
use super::theme::{color, edge};
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, LinearGradient};

/// How fast the fill catches up with the value, per second.
const CATCH_UP: f32 = 7.0;
/// Seconds for the stripes in the fill to move one stripe pair.
const BARBER_SECONDS: f32 = 0.9;
/// Height of the trough in design pixels.
const HEIGHT: f32 = 44.0;

/// The value of a progress bar, 0 to 1. Change it freely; the fill eases there.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Progress {
    pub value: f32,
    shown: f32,
}

impl Progress {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            shown: value,
        }
    }

    /// What is drawn right now.
    pub fn shown(&self) -> f32 {
        self.shown
    }
}

#[derive(Component)]
struct Fill;

/// A progress bar, as wide as its parent lets it be.
pub fn progress_bar(value: f32) -> impl Bundle {
    (
        Name::new("Progress"),
        Progress::new(value),
        Node {
            width: percent(100),
            height: px(HEIGHT),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::MAX,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(color::NIGHT),
        BorderColor::all(color::INK),
        children![(
            Fill,
            Node {
                height: percent(100),
                // Never shorter than it is high, so both ends stay round.
                min_width: px(HEIGHT - edge::NORMAL * 2.0),
                width: percent(value * 100.0),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundGradient::from(LinearGradient::degrees(60.0, stripes_orange(1400.0),)),
        )],
    )
}

/// Orange stripes in two shades, so the fill looks like moving barber-pole tape.
fn stripes_orange(length: f32) -> Vec<bevy::ui::ColorStop> {
    stripes(length)
        .into_iter()
        .map(|mut stop| {
            stop.color = if stop.color == color::YELLOW {
                color::ORANGE_LIT
            } else {
                color::ORANGE
            };
            stop
        })
        .collect()
}

fn ease(
    time: Res<Time<Real>>,
    mut bars: Query<(&mut Progress, &Children)>,
    mut fills: Query<(&mut Node, &mut BackgroundGradient), With<Fill>>,
) {
    let dt = time.delta_secs();
    let shift = time.elapsed_secs() / BARBER_SECONDS * super::card::STRIPE * 2.0;
    for (mut bar, kids) in &mut bars {
        let goal = bar.value.clamp(0.0, 1.0);
        let next = bar.shown + (goal - bar.shown) * (1.0 - (-CATCH_UP * dt).exp());
        let next = if (next - goal).abs() < 0.001 {
            goal
        } else {
            next
        };
        let moving = bar.shown != next;
        if moving {
            bar.shown = next;
        }
        for kid in kids.iter() {
            let Ok((mut node, mut gradient)) = fills.get_mut(kid) else {
                continue;
            };
            if moving {
                node.width = percent(next * 100.0);
            }
            // Stripes slide along while the bar is not full.
            if next < 1.0
                && let Some(Gradient::Linear(linear)) = gradient.0.first_mut()
            {
                let offset = shift % (super::card::STRIPE * 2.0);
                for (i, stop) in linear.stops.iter_mut().enumerate() {
                    let base =
                        (i / 2) as f32 * super::card::STRIPE + (i % 2) as f32 * super::card::STRIPE;
                    stop.point = Val::Px(base - super::card::STRIPE * 2.0 + offset);
                }
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, ease);
}
