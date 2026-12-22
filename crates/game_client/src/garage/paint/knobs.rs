//! The sliders of the right panel: the race number, and the size and turn of the chosen sticker.

use super::{Brush, READOUT};
use crate::garage::draft::Draft;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::SliderValue;
use core_sim::loadout::PaintJob;

/// Width of everything in the panel, in design pixels: what its frame and padding leave.
pub const WIDTH: f32 = 396.0;

/// What a slider sets.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Number,
    Size,
    Turn,
}

impl Knob {
    fn get(self, paint: &PaintJob, slot: usize) -> f32 {
        let decal = paint.decals[slot];
        match self {
            Self::Number => f32::from(paint.number),
            Self::Size => f32::from(decal.size) / 255.0,
            // Straight is in the middle of the slider.
            Self::Turn => f32::from(decal.turn.wrapping_add(128)) / 256.0 * 360.0 - 180.0,
        }
    }

    fn set(self, paint: &mut PaintJob, slot: usize, value: f32) {
        let decal = &mut paint.decals[slot];
        match self {
            Self::Number => paint.number = value.round().clamp(0.0, 99.0) as u8,
            // A sticker nobody can see is not a sticker.
            Self::Size => decal.size = (value * 255.0).round().clamp(20.0, 255.0) as u8,
            Self::Turn => {
                let steps = ((value + 180.0) / 360.0 * 256.0).round() as i32;
                decal.turn = (steps - 128).rem_euclid(256) as u8;
            }
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Size => "sticker size",
            Self::Turn => "sticker turn",
        }
    }
}

pub fn knob_row(list: &mut ChildSpawnerCommands, label: &str, knob: Knob, spec: SliderSpec) {
    const LABEL: f32 = 104.0;
    list.spawn(row(0.0)).with_children(|line| {
        line.spawn((
            text(label, Face::Bold, 22.0, color::INK),
            TextLayout::no_wrap(),
            Node {
                width: px(LABEL),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
        line.spawn((knob, slider(spec.width(WIDTH - LABEL - READOUT))))
            .observe(
                |ev: On<ValueChange<f32>>,
                 knobs: Query<&Knob>,
                 brush: Res<Brush>,
                 mut draft: ResMut<Draft>| {
                    let Ok(knob) = knobs.get(ev.source) else {
                        return;
                    };
                    let slot = brush.slot;
                    draft.paint(knob.tag(), |paint| knob.set(paint, slot, ev.value));
                    if ev.is_final {
                        draft.end_step();
                    }
                },
            );
    });
}

/// The sliders follow the draft.
fn follow(
    draft: Res<Draft>,
    brush: Res<Brush>,
    fresh: Query<(), Added<Knob>>,
    knobs: Query<(Entity, &Knob, &SliderValue)>,
    mut commands: Commands,
) {
    if !draft.is_changed() && !brush.is_changed() && fresh.is_empty() {
        return;
    }
    let paint = draft.build().paint;
    for (entity, knob, shown) in &knobs {
        let value = knob.get(&paint, brush.slot);
        let step = match knob {
            Knob::Number => 0.5,
            Knob::Size => 0.5 / 255.0,
            Knob::Turn => 0.8,
        };
        if (shown.0 - value).abs() > step {
            commands.entity(entity).insert(SliderValue(value));
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        follow
            .after(super::check_brush)
            .run_if(super::painting)
            .run_if(crate::garage::open),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_read_back_what_they_set() {
        let mut paint = PaintJob::default();
        for (knob, values, slack) in [
            (Knob::Number, [0.0, 7.0, 64.0, 99.0], 0.01),
            (Knob::Size, [0.1, 0.33, 0.5, 1.0], 0.003),
            (Knob::Turn, [-180.0, -90.0, 0.0, 135.0], 0.8),
        ] {
            for value in values {
                knob.set(&mut paint, 1, value);
                let back = knob.get(&paint, 1);
                assert!((back - value).abs() <= slack, "{knob:?} {value} {back}");
            }
        }
        Knob::Turn.set(&mut paint, 0, 0.0);
        assert_eq!(paint.decals[0].turn, 0);
    }
}
