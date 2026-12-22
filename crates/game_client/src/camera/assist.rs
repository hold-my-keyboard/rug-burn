//! A little help with aiming for thumbs.
//!
//! Only while the right stick is what moves the view, and only as much as nobody notices: close to a
//! target the stick turns the view more slowly, a moving target takes the view along a little, and
//! the gun is nudged towards the target by a degree. A mouse gets nothing.

use super::math::{ease, pitch_of, smooth, wrap, yaw_of};
use bevy::prelude::*;

/// Help begins this many radians outside of the target's outline and is full on the target.
const MARGIN: f32 = 0.07;
/// Share of its speed the stick loses on a target.
const FRICTION: f32 = 0.42;
/// Share of a target's movement across the picture that the view follows by itself.
const FOLLOW: f32 = 0.45;
/// Nothing moves the view faster than this by itself, radians/s.
const FOLLOW_LIMIT: f32 = 1.2;
/// The gun turns towards the target by at most this many radians.
const NUDGE: f32 = 0.022;
/// Rate at which the help comes and goes.
const RATE: f32 = 10.0;

/// Something worth hitting, seen from the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub entity: Entity,
    /// Where to aim, in the world. For slow shots this is ahead of the target.
    pub point: Vec3,
    /// Radius of the target.
    pub radius: f32,
}

/// The help that is given right now.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Assist {
    mark: Option<Mark>,
    /// 0 no help, 1 on the target.
    grip: f32,
    /// Yaw and pitch of the target from the camera, and how fast they change, radians/s.
    bearing: Vec2,
    drift: Vec2,
}

impl Assist {
    /// Looks at the nearest mark of this frame. `cut` forgets how it moved.
    pub fn update(&mut self, eye: Vec3, view: Vec3, mark: Option<Mark>, cut: bool, dt: f32) {
        let Some(mark) = mark else {
            self.grip += (0.0 - self.grip) * ease(RATE, dt);
            self.drift = Vec2::ZERO;
            self.mark = None;
            return;
        };
        let offset = mark.point - eye;
        let outline = (mark.radius / offset.length().max(1.0)).atan();
        let gap = (view.angle_between(offset) - outline).max(0.0);
        let near = 1.0 - smooth(0.0, MARGIN, gap);
        self.grip += (near - self.grip) * ease(RATE, dt);
        let bearing = Vec2::new(yaw_of(offset), pitch_of(offset));
        let same = self.mark.is_some_and(|m| m.entity == mark.entity) && !cut;
        if same && dt > 0.0 {
            let moved = Vec2::new(wrap(bearing.x - self.bearing.x), bearing.y - self.bearing.y);
            let speed = (moved / dt).clamp_length_max(FOLLOW_LIMIT);
            self.drift += (speed - self.drift) * ease(RATE, dt);
        } else {
            self.drift = Vec2::ZERO;
        }
        self.bearing = bearing;
        self.mark = Some(mark);
    }

    /// The turn of the view, radians per second, that comes out of what the thumb asks for.
    pub fn turn(&self, stick: Vec2) -> Vec2 {
        if stick == Vec2::ZERO {
            return stick;
        }
        stick * (1.0 - FRICTION * self.grip) + self.drift * FOLLOW * self.grip
    }

    /// Turns the gun a little towards the target. `gun` is where it turns around.
    pub fn nudge(&self, gun: Vec3, wanted: Vec3) -> Vec3 {
        let Some(mark) = self.mark else {
            return wanted;
        };
        let to_mark = (mark.point - gun).normalize_or(wanted);
        let angle = wanted.angle_between(to_mark);
        let step = NUDGE * self.grip;
        if angle < 1e-4 || step <= 0.0 {
            return wanted;
        }
        wanted.slerp(to_mark, (step / angle).min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::math::direction;

    const DT: f32 = 1.0 / 60.0;

    fn mark(point: Vec3) -> Option<Mark> {
        Some(Mark {
            entity: Entity::PLACEHOLDER,
            point,
            radius: 2.5,
        })
    }

    fn settled(view: Vec3, target: Vec3) -> Assist {
        let mut assist = Assist::default();
        for _ in 0..60 {
            assist.update(Vec3::ZERO, view, mark(target), false, DT);
        }
        assist
    }

    #[test]
    fn the_stick_slows_down_on_a_target_only() {
        let target = Vec3::new(0.0, 0.0, -60.0);
        let push = Vec2::new(1.0, 0.2);
        let on = settled(Vec3::NEG_Z, target).turn(push).length();
        let off = settled(direction(0.4, 0.0), target).turn(push).length();
        assert!((off - push.length()).abs() < 1e-3);
        assert!(on < 0.7 * off && on > 0.4 * off, "{on} {off}");
        assert_eq!(
            settled(Vec3::NEG_Z, target).turn(Vec2::ZERO),
            Vec2::ZERO,
            "nothing moves by itself"
        );
    }

    #[test]
    fn a_moving_target_takes_the_view_along() {
        let mut assist = Assist::default();
        for i in 0..60 {
            // To the left, as seen from the camera.
            let target = Vec3::new(-20.0 * i as f32 * DT, 0.0, -60.0);
            let view = target.normalize();
            assist.update(Vec3::ZERO, view, mark(target), false, DT);
        }
        let push = Vec2::new(0.0, 0.01);
        let turn = assist.turn(push);
        assert!((0.05..0.3).contains(&turn.x), "{turn}");
    }

    #[test]
    fn the_gun_is_nudged_by_a_degree_and_never_past_the_target() {
        let target = Vec3::new(0.0, 0.0, -60.0);
        let assist = settled(Vec3::NEG_Z, target);
        let off = direction(0.05, 0.0);
        let nudged = assist.nudge(Vec3::ZERO, off);
        let gain = off.angle_between(Vec3::NEG_Z) - nudged.angle_between(Vec3::NEG_Z);
        assert!((gain - NUDGE).abs() < 2e-3, "{gain}");
        let close = direction(0.004, 0.0);
        let nudged = assist.nudge(Vec3::ZERO, close);
        assert!(nudged.angle_between(Vec3::NEG_Z) < 1e-3);
    }
}
