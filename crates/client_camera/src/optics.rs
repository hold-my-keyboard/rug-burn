//! Field of view and focus: the lens of a macro photographer who can drive.

use super::framing::{Zoom, field_of_view};
use super::math::{ease, smooth};
use super::rig::Subject;
use bevy::prelude::*;
use render_rt::prelude::*;

/// Background blur while driving, and while the player aims at something.
const BLUR_DRIVING: f32 = 0.55;
const BLUR_AIMING: f32 = 0.12;
/// Tilt of the sharp plane in the same two cases, radians.
const TILT_DRIVING: f32 = 0.3;
const TILT_AIMING: f32 = 0.0;
/// The focus reaches this far past the car while driving: a fixed part and seconds of travel.
const AHEAD: f32 = 26.0;
const AHEAD_SECONDS: f32 = 1.5;
/// Things further away than this are not worth keeping the foreground sharp for.
const TARGET_LIMIT: f32 = 170.0;
/// Rates per second: focus pulls, the change between driving and aiming, and the zoom.
const FOCUS_RATE: f32 = 5.0;
const MODE_RATE: f32 = 6.0;
const ZOOM_RATE: f32 = 5.0;

/// What the lens has to show.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// Eye to car.
    pub car: f32,
    /// Half of the car's length.
    pub half_car: f32,
    /// Eye to what the player looks at.
    pub target: f32,
    /// The player aims, rather than just drives.
    pub aiming: bool,
    /// Distance to the car as a share of what the camera would like to have.
    pub room: f32,
}

/// The state of the lens, all of it smoothed.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub struct Optics {
    /// Share of the top speed, and how much of the boost has reached the lens.
    speed: f32,
    boost: f32,
    room: f32,
    /// 0 driving, 1 aiming.
    aiming: f32,
    near: f32,
    far: f32,
}

impl Default for Optics {
    fn default() -> Self {
        Self {
            speed: 0.0,
            boost: 0.0,
            room: 1.0,
            aiming: 0.0,
            near: 0.0,
            far: 0.0,
        }
    }
}

impl Optics {
    /// Moves on by one frame; `cut` goes there at once. `car` is what the camera follows, if it
    /// follows a car.
    pub fn update(&mut self, car: Option<&Subject>, scene: &Scene, cut: bool, dt: f32) {
        let go = |rate: f32| if cut { 1.0 } else { ease(rate, dt) };
        let boost = f32::from(u8::from(car.is_some_and(|c| c.boosting)));
        let speed = car.map_or(0.0, Subject::speed_share).min(1.3);
        let travel = car.map_or(0.0, |c| c.velocity.length());
        self.speed += (speed - self.speed) * go(ZOOM_RATE);
        self.boost += (boost - self.boost) * go(ZOOM_RATE);
        self.room += (scene.room.clamp(0.0, 1.0) - self.room) * go(ZOOM_RATE);
        self.aiming += (f32::from(u8::from(scene.aiming)) - self.aiming) * go(MODE_RATE);
        // From the rear bumper to wherever the player looks.
        let near = (scene.car - scene.half_car - 1.0).max(0.5);
        let ahead = scene.car + AHEAD + travel * AHEAD_SECONDS;
        let looked_at = scene.target.min(TARGET_LIMIT);
        let far = ahead.max(ahead + (looked_at - ahead) * self.aiming);
        self.near += (near - self.near) * go(FOCUS_RATE);
        self.far += (far - self.far) * go(FOCUS_RATE);
    }

    /// Vertical field of view in radians for a screen of this shape.
    pub fn field_of_view(&self, aspect: f32) -> f32 {
        let zoom = Zoom {
            speed: self.speed,
            boost: smooth(0.0, 1.0, self.boost),
            room: self.room,
        };
        field_of_view(zoom, aspect)
    }

    /// How much the streaks of the boost show, 0 to 1.
    pub fn boost(&self) -> f32 {
        self.boost
    }

    /// `soft` is what the player has set: with it the room behind the car gets blurred, as in the photograph
    /// of a miniature, without it everything is sharp.
    pub fn focus(&self, soft: bool) -> LensFocus {
        let mix = |driving: f32, aiming: f32| driving + (aiming - driving) * self.aiming;
        LensFocus {
            distance: (self.near + self.far) / 2.0,
            range: (self.far - self.near) / 2.0,
            strength: if soft {
                mix(BLUR_DRIVING, BLUR_AIMING)
            } else {
                0.0
            },
            tilt: mix(TILT_DRIVING, TILT_AIMING),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::Taste;
    use core_sim::prelude::*;

    fn subject(speed: f32, boosting: bool) -> Subject {
        Subject {
            entity: Entity::PLACEHOLDER,
            shell: Shell::Brickhouse,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            velocity: Vec3::NEG_Z * speed,
            air_time: 0.0,
            boosting,
            guided: false,
            top_speed: 56.0,
            trailer: false,
            taste: Taste::default(),
        }
    }

    const DRIVING: Scene = Scene {
        car: 13.0,
        half_car: 3.0,
        target: 120.0,
        aiming: false,
        room: 1.0,
    };

    #[test]
    fn the_car_is_always_sharp_and_the_target_while_aiming() {
        let mut lens = Optics::default();
        lens.update(Some(&subject(24.0, false)), &DRIVING, true, 0.0);
        let sharp = |lens: &Optics, at: f32| {
            let focus = lens.focus(true);
            (at - focus.distance).abs() <= focus.range + 1e-3
        };
        for part in [10.0, 13.0, 16.0, 40.0] {
            assert!(sharp(&lens, part), "{part}");
        }
        assert!(!sharp(&lens, 120.0), "the background is blurred");
        let aiming = Scene {
            aiming: true,
            ..DRIVING
        };
        for _ in 0..90 {
            lens.update(Some(&subject(24.0, false)), &aiming, false, 1.0 / 60.0);
        }
        assert!(sharp(&lens, 118.0) && sharp(&lens, 13.0));
        assert!(lens.focus(true).strength < 0.2);
    }

    #[test]
    fn nothing_is_blurred_unless_the_player_wants_it() {
        let mut lens = Optics::default();
        lens.update(Some(&subject(24.0, false)), &DRIVING, true, 0.0);
        assert!(lens.focus(true).strength > 0.5);
        assert_eq!(lens.focus(false).strength, 0.0);
    }

    #[test]
    fn a_boost_opens_the_view_smoothly() {
        let mut lens = Optics::default();
        lens.update(Some(&subject(50.0, false)), &DRIVING, true, 0.0);
        let mut last = lens.field_of_view(1.78);
        let start = last;
        for _ in 0..60 {
            lens.update(Some(&subject(50.0, true)), &DRIVING, false, 1.0 / 60.0);
            let now = lens.field_of_view(1.78);
            assert!(now >= last && now - last < 0.02);
            last = now;
        }
        // Enough to feel it, and not so much that a track ahead gets away.
        assert!((3.5..6.0).contains(&(last - start).to_degrees()));
    }
}
