//! A camera set by hand, for places that are lit like a photographer's table.

use bevy::prelude::*;

/// Exposure, glow and dust for a set whose light never changes. On the [`GameCamera`]; without it the
/// exposure follows the picture, and glow and dust are those of the bedroom.
///
/// Automatic exposure is right for a car that drives from the sun to under the bed. On a set with a
/// dark background it would open up until the lit thing in the middle is burnt out.
///
/// [`GameCamera`]: crate::camera::GameCamera
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Studio {
    /// The exposure in stops around the camera's own, 0 is unchanged and 1 twice as bright.
    pub ev: f32,
    /// Share of the usual glow around bright things.
    pub glow: f32,
    /// Share of the usual light in the air: beams and motes.
    pub haze: f32,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            ev: 0.0,
            glow: 1.0,
            haze: 1.0,
        }
    }
}
