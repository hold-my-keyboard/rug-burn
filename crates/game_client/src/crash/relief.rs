//! A full graphics card is no reason to end the game: the picture is lowered, one step at a time,
//! until it fits. The player's own settings stay as they are; the next start tries them again.
//!
//! A texture that found no room is broken from then on, and every frame that uses it reports an
//! error. Lowering the resolution makes all of them again, so those errors go away by themselves.
//! The new textures may fail as well, because the old ones are only freed after some frames. That
//! is remembered, and the next step follows when the memory is really free.

use crate::ui::Toast;
use bevy::prelude::*;
use bevy::render::error_handler::ErrorType;
use render_rt::prelude::{RenderSettings, RtMode};

/// Each step draws this share of the pixels of the one before, per side, down to the lowest scale.
const SHRINK: f32 = 0.75;
const LOWEST_SCALE: f32 = 0.4;
/// The game gives up when this many steps within so many seconds were not enough.
const MOST_STEPS: u32 = 3;
const IN_A_ROW: f32 = 20.0;
/// Frames until the textures of the larger picture are gone.
const FREEING: u32 = 12;
/// Frames in which errors still come from textures that found no room.
const AFTERMATH: u32 = 30;

/// What to do about an error of the graphics card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// It follows from the shortage and goes away by itself.
    Ignore,
    /// Lower the picture, for the n-th time in a row.
    Lower(u32),
    GiveUp,
}

/// How far the picture has been lowered.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Relief {
    /// Steps taken in a row.
    pub steps: u32,
    /// When the last one was taken.
    frame: u32,
    seconds: f32,
    /// Something found no room while the larger picture was still being freed.
    short_again: bool,
}

impl Relief {
    pub fn answer(&mut self, error: ErrorType, frame: u32, seconds: f32) -> Answer {
        let lowered = self.steps > 0;
        let since = frame.wrapping_sub(self.frame);
        match error {
            ErrorType::OutOfMemory if lowered && since <= FREEING => {
                self.short_again = true;
                Answer::Ignore
            }
            ErrorType::OutOfMemory => self.step(frame, seconds),
            ErrorType::Validation if lowered && since <= FREEING => Answer::Ignore,
            ErrorType::Validation if lowered && since <= AFTERMATH => {
                if self.short_again {
                    self.step(frame, seconds)
                } else {
                    Answer::Ignore
                }
            }
            _ => Answer::GiveUp,
        }
    }

    fn step(&mut self, frame: u32, seconds: f32) -> Answer {
        let before = if seconds - self.seconds > IN_A_ROW {
            0
        } else {
            self.steps
        };
        if before >= MOST_STEPS {
            return Answer::GiveUp;
        }
        *self = Self {
            steps: before + 1,
            frame,
            seconds,
            short_again: false,
        };
        Answer::Lower(self.steps)
    }
}

/// The same picture for less memory. The later steps also give up what costs whole textures.
fn lowered(settings: &RenderSettings, step: u32) -> RenderSettings {
    let mut less = settings.clone();
    // Whoever plays with even fewer pixels keeps them.
    let floor = LOWEST_SCALE.min(settings.render_scale);
    less.render_scale = (settings.render_scale * SHRINK).max(floor);
    less.min_render_scale = settings.min_render_scale.min(less.render_scale);
    if step >= 2 {
        less.lens_blur = false;
        less.volumetrics = false;
    }
    if step >= 3 && settings.rt != RtMode::Off {
        less.rt = RtMode::Hybrid;
    }
    less
}

/// Takes a step in the running game and tells the player about the first one.
pub(super) fn lower_the_picture(world: &mut World, step: u32) {
    let Some(mut settings) = world.get_resource_mut::<RenderSettings>() else {
        return;
    };
    let less = lowered(&settings, step);
    warn!(
        "the graphics card is full: step {step}, render scale {:.2} instead of {:.2}",
        less.render_scale, settings.render_scale
    );
    *settings = less;
    if step > 1 {
        return;
    }
    if let Some(mut toasts) = world.get_resource_mut::<Messages<Toast>>() {
        toasts.write(Toast::info(
            "The graphics card is full: picture quality lowered",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::Answer::{GiveUp, Ignore, Lower};
    use super::ErrorType::{DeviceLost, Internal, OutOfMemory, Validation};
    use super::*;
    use render_rt::prelude::QualityTier;

    #[test]
    fn a_shortage_lowers_the_picture_and_its_echoes_are_ignored() {
        let mut relief = Relief::default();
        assert_eq!(relief.answer(OutOfMemory, 100, 10.0), Lower(1));
        assert_eq!(relief.answer(Validation, 101, 10.0), Ignore);
        assert_eq!(relief.answer(Validation, 130, 10.5), Ignore);
        // By now everything has been made again, so this is a mistake of the game.
        assert_eq!(relief.answer(Validation, 131, 10.5), GiveUp);
    }

    #[test]
    fn the_next_step_waits_until_the_memory_is_free() {
        let mut relief = Relief::default();
        assert_eq!(relief.answer(OutOfMemory, 100, 10.0), Lower(1));
        assert_eq!(relief.answer(OutOfMemory, 102, 10.0), Ignore);
        assert_eq!(relief.answer(Validation, 105, 10.1), Ignore);
        assert_eq!(relief.answer(Validation, 113, 10.2), Lower(2));
        assert_eq!(relief.answer(OutOfMemory, 200, 12.0), Lower(3));
        assert_eq!(relief.answer(OutOfMemory, 300, 14.0), GiveUp);
        // Much later another program may need the memory for a moment. That counts anew.
        assert_eq!(relief.answer(OutOfMemory, 9000, 60.0), Lower(1));
    }

    #[test]
    fn everything_else_ends_the_game() {
        let mut relief = Relief::default();
        assert_eq!(relief.answer(Validation, 5, 0.1), GiveUp);
        assert_eq!(relief.answer(OutOfMemory, 100, 10.0), Lower(1));
        assert_eq!(relief.answer(DeviceLost, 101, 10.0), GiveUp);
        assert_eq!(relief.answer(Internal, 101, 10.0), GiveUp);
    }

    #[test]
    fn every_step_needs_less() {
        let full = RenderSettings::preset(QualityTier::Extreme);
        let first = lowered(&full, 1);
        assert!(first.render_scale < full.render_scale);
        assert!(first.min_render_scale <= first.render_scale);
        assert!(first.lens_blur && first.rt == RtMode::Full);
        let second = lowered(&first, 2);
        assert!(!second.lens_blur && !second.volumetrics);
        let third = lowered(&second, 3);
        assert_eq!(third.rt, RtMode::Hybrid);
        assert!(third.render_scale >= LOWEST_SCALE);
        // Never more than before.
        let tiny = RenderSettings {
            render_scale: 0.3,
            rt: RtMode::Off,
            ..third
        };
        let less = lowered(&tiny, 3);
        assert_eq!((less.render_scale, less.rt), (0.3, RtMode::Off));
    }
}
