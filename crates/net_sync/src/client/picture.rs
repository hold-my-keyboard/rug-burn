//! What the player sees of a thing that the network moves.
//!
//! The simulation jumps: from tick to tick, and to another place when the server disagrees. The
//! picture must not. It lies between the last two ticks, plus an offset. Whenever the body is put
//! somewhere else, the offset takes up the difference, and then it fades. So a correction looks like
//! a drift of a few frames.

use avian3d::prelude::*;
use bevy::prelude::*;

/// The offset halves in this many seconds.
const FADE: f32 = 0.05;
/// A correction of more than this is a new place, not a mistake. It is shown at once.
pub(super) const TELEPORT: f32 = 14.0;

/// Something this far from where its speed should have taken it has made a hop. Units and radians.
const HOP: f32 = 0.15;
const HOP_TURN: f32 = 0.03;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Pose {
    pub fn new(position: Vec3, rotation: Quat) -> Self {
        Self { position, rotation }
    }

    /// The way from another pose to this one.
    pub fn since(self, before: Self) -> Self {
        Self {
            position: self.position - before.position,
            rotation: (self.rotation * before.rotation.inverse()).normalize(),
        }
    }

    pub fn moved_by(self, way: Self) -> Self {
        Self {
            position: self.position + way.position,
            rotation: (way.rotation * self.rotation).normalize(),
        }
    }

    pub fn lerp(self, to: Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(to.position, t),
            rotation: self.rotation.slerp(to.rotation, t),
        }
    }
}

/// The picture of a body. Such a body needs `NoTransformEasing`, because this does the easing.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Shown {
    from: Pose,
    to: Pose,
    offset: Pose,
    /// Where it was in the last frame and how it moved, while it follows somebody else's time.
    track: Option<(Pose, Vec3, Vec3)>,
}

impl Shown {
    pub fn at(pose: Pose) -> Self {
        Self {
            from: pose,
            to: pose,
            ..default()
        }
    }

    /// Puts it somewhere without a trace of the journey.
    pub fn reset(&mut self, pose: Pose) {
        if self.to != pose || self.from != pose {
            *self = Self {
                offset: self.offset,
                ..Self::at(pose)
            };
        }
    }

    /// The body is not where it was and nobody drove it there. The picture stays for now.
    pub fn hide(&mut self, before: Pose, after: Pose) {
        if before.position.distance(after.position) > TELEPORT {
            self.offset = Pose::default();
        } else {
            self.offset = self.offset.moved_by(before.since(after));
        }
    }

    /// The body has been moved between two ticks. The picture stays for now.
    pub fn shift(&mut self, before: Pose, after: Pose) {
        self.track = None;
        self.hide(before, after);
        self.from = self.from.moved_by(after.since(before));
        self.to = after;
    }

    /// Follows somebody else's time: `now` is right for this very frame. When it is not where its
    /// speed should have taken it, news was late, and the picture hides the hop. Returns the picture.
    pub fn glide(&mut self, now: Pose, velocity: Vec3, spin: Vec3, dt: f32) -> Pose {
        let expected = match self.track {
            Some((before, last_velocity, last_spin)) => Pose::new(
                before.position + (last_velocity + velocity) * 0.5 * dt,
                Quat::from_scaled_axis((last_spin + spin) * 0.5 * dt) * before.rotation,
            ),
            // It lived in our time until now.
            None => self.to,
        };
        if expected.position.distance(now.position) > HOP
            || expected.rotation.angle_between(now.rotation) > HOP_TURN
        {
            self.hide(expected, now);
        }
        self.track = Some((now, velocity, spin));
        self.from = now;
        self.to = now;
        now.moved_by(self.offset)
    }

    /// The pose of the body at the end of the last tick.
    pub fn body(&self) -> Pose {
        self.to
    }

    pub fn set_body(&mut self, pose: Pose) {
        self.to = pose;
    }
}

/// The simulation must not see what the screen saw.
fn before_tick(mut things: Query<(&Shown, &mut Transform)>) {
    for (shown, mut transform) in &mut things {
        write(&mut transform, shown.to);
    }
}

fn after_tick(mut things: Query<(&Position, &Rotation, &mut Shown)>) {
    for (position, rotation, mut shown) in &mut things {
        shown.from = shown.to;
        shown.to = Pose::new(position.0, rotation.0);
        // Put back on the course, or respawned: nobody drove there.
        if shown.from.position.distance(shown.to.position) > TELEPORT {
            shown.from = shown.to;
            shown.offset = Pose::default();
        }
    }
}

fn draw(
    time: Res<Time<Fixed>>,
    frame: Res<Time<Virtual>>,
    mut things: Query<(&mut Shown, &mut Transform)>,
) {
    let t = time.overstep_fraction();
    let keep = 0.5f32.powf(frame.delta_secs() / FADE);
    for (mut shown, mut transform) in &mut things {
        let faded = Pose::default().lerp(shown.offset, keep);
        // Small enough to forget about, so that things at rest really rest.
        let done = faded.position.length_squared() < 1e-6 && faded.rotation.w.abs() > 0.999_999;
        let faded = if done { Pose::default() } else { faded };
        if shown.offset != faded {
            shown.offset = faded;
        }
        write(
            &mut transform,
            shown.from.lerp(shown.to, t).moved_by(shown.offset),
        );
    }
}

/// Leaves things alone that are where they should be: a changed transform costs work elsewhere.
pub(super) fn write(transform: &mut Mut<Transform>, pose: Pose) {
    if transform.translation != pose.position || transform.rotation != pose.rotation {
        transform.translation = pose.position;
        transform.rotation = pose.rotation;
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(FixedFirst, before_tick)
        .add_systems(FixedLast, after_tick)
        .add_systems(
            RunFixedMainLoop,
            draw.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_does_not_move_the_picture() {
        let before = Pose::new(Vec3::new(10.0, 1.0, 4.0), Quat::from_rotation_y(0.4));
        let after = Pose::new(Vec3::new(10.6, 1.0, 3.5), Quat::from_rotation_y(0.7));
        let mut shown = Shown::at(before);
        shown.shift(before, after);
        let picture = shown.to.moved_by(shown.offset);
        assert!(picture.position.distance(before.position) < 1e-4);
        assert!(picture.rotation.angle_between(before.rotation) < 1e-3);
        assert_eq!(shown.body(), after);
    }

    #[test]
    fn a_late_update_does_not_show() {
        let speed = Vec3::X * 60.0;
        let dt = 1.0 / 60.0;
        let mut shown = Shown::at(Pose::default());
        shown.glide(Pose::default(), speed, Vec3::ZERO, dt);
        let mut last = Vec3::ZERO;
        for frame in 1..40 {
            // In frame 20 the truth turns out to be two units further.
            let late = if frame >= 20 { 2.0 } else { 0.0 };
            let now = Pose::new(Vec3::X * (frame as f32 + late), Quat::IDENTITY);
            let picture = shown.glide(now, speed, Vec3::ZERO, dt).position;
            let step = (picture - last).x;
            assert!((step - 1.0).abs() < 0.2, "frame {frame} moved {step}");
            last = picture;
        }
    }

    #[test]
    fn a_new_place_is_shown_at_once() {
        let home = Pose::default();
        let far = Pose::new(Vec3::X * 100.0, Quat::IDENTITY);
        let mut shown = Shown::at(home);
        shown.shift(home, far);
        assert_eq!(shown.to.moved_by(shown.offset).position, far.position);
    }
}
