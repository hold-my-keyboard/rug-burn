//! Short screen effects for gameplay moments.

use bevy::prelude::*;

/// Screen effects for moments in the game. Lives on the [`GameCamera`](crate::camera::GameCamera)
/// (added by itself); the client sets the numbers and lets them fall back to zero.
///
/// Every effect is a number from 0 (off) to 1 (strongest) and every effect is cheap and short on
/// purpose: nothing shakes, rotates or flashes faster than about three times a second, so none of
/// it can make anybody ill. Effects that are off cost nothing.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component, Default)]
pub struct ScreenFx {
    /// Electromagnetic pulse: scan lines, static, torn rows and split colours.
    pub emp: f32,
    /// The player's car was hit: red, slightly darker and desaturated edges.
    pub damage: f32,
    /// Boost: the edges of the picture streak away from the middle.
    pub boost: f32,
    /// A short bright flash, for example a close explosion. Falls off quickly.
    pub flash: f32,
    /// Colour of the flash, linear.
    pub flash_color: LinearRgba,
}

impl Default for ScreenFx {
    fn default() -> Self {
        Self {
            emp: 0.0,
            damage: 0.0,
            boost: 0.0,
            flash: 0.0,
            flash_color: LinearRgba::new(1.0, 0.92, 0.78, 1.0),
        }
    }
}

impl ScreenFx {
    /// True when nothing is shown.
    pub fn is_idle(&self) -> bool {
        self.emp <= 0.0 && self.damage <= 0.0 && self.boost <= 0.0 && self.flash <= 0.0
    }

    /// Every number kept between 0 and 1.
    pub fn clamped(self) -> Self {
        Self {
            emp: self.emp.clamp(0.0, 1.0),
            damage: self.damage.clamp(0.0, 1.0),
            boost: self.boost.clamp(0.0, 1.0),
            flash: self.flash.clamp(0.0, 1.0),
            flash_color: self.flash_color,
        }
    }

    /// Lets every effect fade out: call once per frame with the frame time. `emp` takes about 1.5
    /// seconds to vanish, `damage` 0.6, `boost` 0.4 and `flash` 0.25. Sets are not needed: the
    /// client just raises a value when something happens and calls this every frame.
    pub fn decay(&mut self, dt: f32) {
        let fall = |value: f32, seconds: f32| (value - dt / seconds).max(0.0);
        self.emp = fall(self.emp, 1.5);
        self.damage = fall(self.damage, 0.6);
        self.boost = fall(self.boost, 0.4);
        self.flash = fall(self.flash, 0.25);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_fade_to_nothing() {
        let mut fx = ScreenFx {
            emp: 1.0,
            damage: 1.0,
            boost: 1.0,
            flash: 1.0,
            ..default()
        };
        for _ in 0..120 {
            fx.decay(1.0 / 60.0);
        }
        assert!(fx.is_idle(), "{fx:?}");
    }

    #[test]
    fn clamping_keeps_the_range() {
        let fx = ScreenFx {
            emp: 3.0,
            damage: -1.0,
            ..default()
        }
        .clamped();
        assert_eq!((fx.emp, fx.damage), (1.0, 0.0));
    }
}
