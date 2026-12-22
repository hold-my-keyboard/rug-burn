//! Brings what the settings file says into ranges the game can work with. People edit that file by
//! hand: a volume of 80, or a window without height, must not keep the game from starting. The
//! ranges are those of the settings screen.

use super::{AudioPrefs, ControlPrefs, GraphicsPrefs, HudPrefs};
use bevy::prelude::*;
use render_rt::prelude::RenderSettings;

/// Smallest and largest window. No graphics card draws a picture with longer sides.
const SMALLEST_WINDOW: UVec2 = UVec2::new(640, 360);
const LARGEST_WINDOW: UVec2 = UVec2::splat(16384);

/// `usual` stands in for what is no number at all.
fn within(value: f32, least: f32, most: f32, usual: f32) -> f32 {
    if value.is_finite() {
        value.clamp(least, most)
    } else {
        usual
    }
}

impl GraphicsPrefs {
    pub(super) fn repaired(mut self) -> Self {
        self.window = self.window.clamp(SMALLEST_WINDOW, LARGEST_WINDOW);
        self.render = self.render.map(RenderSettings::sanitized);
        self
    }
}

impl AudioPrefs {
    pub(super) fn repaired(self) -> Self {
        let usual = Self::default();
        let volume = |value, usual| within(value, 0.0, 1.0, usual);
        Self {
            master: volume(self.master, usual.master),
            music: volume(self.music, usual.music),
            engines: volume(self.engines, usual.engines),
            effects: volume(self.effects, usual.effects),
            world: volume(self.world, usual.world),
            interface: volume(self.interface, usual.interface),
            ..self
        }
    }
}

impl ControlPrefs {
    pub(super) fn repaired(self) -> Self {
        let usual = Self::default();
        Self {
            mouse_speed: within(self.mouse_speed, 0.1, 3.0, usual.mouse_speed),
            stick_speed: within(self.stick_speed, 0.1, 3.0, usual.stick_speed),
            dead_zone: within(self.dead_zone, 0.0, 0.5, usual.dead_zone),
            rumble: within(self.rumble, 0.0, 1.0, usual.rumble),
            shake: within(self.shake, 0.0, 1.0, usual.shake),
            ..self
        }
    }
}

impl HudPrefs {
    pub(super) fn repaired(self) -> Self {
        let usual = Self::default();
        Self {
            scale: within(self.scale, 0.6, 1.6, usual.scale),
            opacity: within(self.opacity, 0.2, 1.0, usual.opacity),
            ..self
        }
    }
}
