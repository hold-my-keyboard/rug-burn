//! The tyre: how hard it pushes for a given amount of sliding.
//!
//! A patch of rubber grips the ground and is dragged along by the car until it lets go. How far it
//! has been dragged is the *bite*, measured in shares of the drag that gives the best push:
//!
//! * standing still, the bite is a small spring that holds the car on a slope without creeping,
//! * rolling, fresh rubber keeps arriving, so the bite settles on the usual slip ratio and slip angle,
//! * past a bite of 1 the tyre slides: the push drops to a lower level, and the car drifts.
//!
//! Braking, driving and cornering share one friction circle because the bite is one 2D vector.

use bevy::math::ops;
use bevy::prelude::*;

/// Bite of a tyre that slides slowly. A car that stops springs back by this much, so it stays small.
const SLOW_BITE: f32 = 1.0;
/// Extra bite per unit/s of sliding, and its limit: far enough down the curve to reach the plateau.
const BITE_PER_SPEED: f32 = 0.35;
const EXTRA_BITE: f32 = 5.0;

/// How a tyre behaves. One per class and axle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TyreShape {
    /// Slip ratio of the best push along the wheel: rim speed minus ground speed, over ground speed.
    pub peak_ratio: f32,
    /// Tangent of the slip angle of the best hold across the wheel.
    pub peak_slope: f32,
    /// Share of the peak push that is left when the tyre slides freely, 0..1.
    pub slide: f32,
    /// How quickly the push falls from the peak to the sliding level: larger is a sharper breakaway.
    pub fall: f32,
    /// Distance in units the tyre rolls until its push has followed a change.
    pub relax: f32,
}

impl TyreShape {
    /// Share of the peak push at this bite.
    pub fn curve(&self, bite: f32) -> f32 {
        if bite <= 1.0 {
            bite * (2.0 - bite)
        } else {
            let past = (bite - 1.0) * self.fall;
            self.slide + (1.0 - self.slide) * (1.0 + past) * ops::exp(-past)
        }
    }

    /// The bite after `dt` seconds.
    ///
    /// * `slide`: speed of the rim over the ground, along (x) and across (y) the wheel, in the
    ///   direction the tyre pushes the car.
    /// * `roll`: speed of the ground along the wheel.
    pub fn drag(&self, bite: Vec2, slide: Vec2, roll: f32, dt: f32) -> Vec2 {
        let pull = Vec2::new(slide.x / self.peak_ratio, slide.y / self.peak_slope) / self.relax;
        let next = (bite + pull * dt) / (1.0 + dt * roll.abs() / self.relax);
        let most = SLOW_BITE + (slide.length() * BITE_PER_SPEED).min(EXTRA_BITE);
        next.clamp_length_max(most)
    }

    /// Push on the car along and across the wheel for this bite, as shares of the peak in each
    /// direction.
    pub fn push(&self, bite: Vec2) -> Vec2 {
        let much = bite.length();
        if much < 1e-5 {
            // The curve starts with slope 2.
            return bite * 2.0;
        }
        bite * (self.curve(much) / much)
    }
}

/// Peak push of a tyre that carries `load` now and `rated` at rest. Grip grows more slowly than load
/// (`exponent` below 1), so weight moving to the outer wheels costs grip.
pub fn peak_push(friction: f32, load: f32, rated: f32, exponent: f32) -> f32 {
    if load <= 0.0 || rated <= 0.0 {
        return 0.0;
    }
    friction * rated * ops::powf(load / rated, exponent)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: TyreShape = TyreShape {
        peak_ratio: 0.12,
        peak_slope: 0.17,
        slide: 0.8,
        fall: 1.5,
        relax: 0.5,
    };
    const DT: f32 = 1.0 / 480.0;

    fn settle(slide: Vec2, roll: f32) -> Vec2 {
        let mut bite = Vec2::ZERO;
        for _ in 0..4000 {
            bite = SHAPE.drag(bite, slide, roll, DT);
        }
        bite
    }

    #[test]
    fn the_curve_peaks_once_and_settles_on_the_sliding_level() {
        assert_eq!(SHAPE.curve(0.0), 0.0);
        assert!((SHAPE.curve(1.0) - 1.0).abs() < 1e-6);
        let mut last = 0.0;
        for i in 1..=20 {
            let now = SHAPE.curve(i as f32 * 0.05);
            assert!(now > last, "rises up to the peak");
            last = now;
        }
        for i in 1..=60 {
            let now = SHAPE.curve(1.0 + i as f32 * 0.1);
            assert!(now <= last + 1e-6, "falls after the peak");
            last = now;
        }
        assert!((SHAPE.curve(50.0) - SHAPE.slide).abs() < 1e-3);
    }

    #[test]
    fn a_rolling_tyre_settles_on_its_slip_angle() {
        // Sliding sideways at the best angle for this speed gives the best hold.
        let bite = settle(Vec2::new(0.0, 40.0 * SHAPE.peak_slope), 40.0);
        assert!((bite.y - 1.0).abs() < 0.02, "{bite}");
        assert!(SHAPE.push(bite).y > 0.99);
        // Twice as fast at the same sideways speed is half the angle.
        let bite = settle(Vec2::new(0.0, 40.0 * SHAPE.peak_slope), 80.0);
        assert!((bite.y - 0.5).abs() < 0.02, "{bite}");
    }

    #[test]
    fn a_locked_wheel_slides_below_the_peak() {
        let bite = settle(Vec2::new(-60.0, 0.0), 60.0);
        let push = SHAPE.push(bite);
        assert!(push.x < 0.0 && push.x > -0.9, "{push}");
        assert!(push.y.abs() < 1e-4);
    }

    #[test]
    fn driving_and_cornering_share_one_circle() {
        let corner = SHAPE.push(settle(Vec2::new(0.0, 6.0), 40.0));
        let both = SHAPE.push(settle(Vec2::new(6.0, 6.0), 40.0));
        assert!(both.y < corner.y && both.length() <= 1.0 + 1e-4);
    }

    #[test]
    fn a_stopped_tyre_keeps_holding_and_is_not_wound_up() {
        let mut bite = settle(Vec2::new(-60.0, 0.0), 60.0);
        for _ in 0..10 {
            bite = SHAPE.drag(bite, Vec2::ZERO, 0.0, DT);
        }
        assert!(bite.length() <= SLOW_BITE + 1e-5);
        let held = SHAPE.drag(Vec2::new(0.3, 0.0), Vec2::ZERO, 0.0, DT);
        assert_eq!(held, Vec2::new(0.3, 0.0), "no creeping");
    }

    #[test]
    fn grip_grows_slower_than_load() {
        let light = peak_push(1.5, 5.0, 10.0, 0.85);
        let heavy = peak_push(1.5, 20.0, 10.0, 0.85);
        assert!(heavy > light && heavy < light * 4.0);
        assert_eq!(peak_push(1.5, 0.0, 10.0, 0.85), 0.0);
    }
}
