//! The free camera, for screenshots.
//!
//! F8 lets go of the car. WASD or the left stick fly, mouse or right stick look, E and Space rise, Q
//! sinks, Shift is fast and the mouse wheel sets the speed. The trigger buttons zoom in and out, and
//! F stops the world (offline). It runs on real time, so it also works while everything else stands
//! still. It passes through furniture, but not through the walls of the room: behind them there is
//! nothing.

use super::framing::FOV;
use super::math::{direction, ease, pitch_of, wrap, yaw_of};
use super::moments::View;
use arena_bedroom::plan::ROOM;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use client_base::flow::Playing;
use client_base::input::{Action, Controls, Grip, LookInput};
use core_sim::layers::shot_filter;
use core_sim::space::Space;
use leafwing_input_manager::prelude::*;
use render_rt::prelude::*;

/// Units per second: at first, and the slowest and fastest the wheel goes.
const SPEED: f32 = 45.0;
const SPEED_RANGE: [f32; 2] = [3.0, 400.0];
/// One click of the wheel changes the speed by this factor.
const WHEEL_STEP: f32 = 1.18;
const FAST: f32 = 4.0;
/// Rate per second at which the camera gets up to speed.
const GLIDE: f32 = 6.0;
/// The field of view changes by this factor in a second, and stays in this range (degrees).
const ZOOM: f32 = 2.2;
const ZOOM_RANGE: [f32; 2] = [6.0, 95.0];
const STEEPEST: f32 = 1.55;
/// Nobody gets lost further out than this.
const FENCE: f32 = 900.0;
/// Distance to the walls and the ceiling, and to the floor: pictures from down there are the point.
const WALL: f32 = 2.0;
const FLOOR: f32 = 0.4;
/// Depth that stays sharp around what is in the middle: a fixed part and a share of the distance.
const SHARP: f32 = 2.0;
const SHARP_SHARE: f32 = 0.10;
const BLUR: f32 = 0.7;

/// The flying camera. Off until F8 is pressed.
#[derive(Resource, Clone, Copy, Debug)]
pub struct FreeCamera {
    on: bool,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    velocity: Vec3,
    speed: f32,
    fov: f32,
    focus: f32,
}

impl Default for FreeCamera {
    fn default() -> Self {
        Self {
            on: false,
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            velocity: Vec3::ZERO,
            speed: SPEED,
            fov: FOV,
            focus: 30.0,
        }
    }
}

impl FreeCamera {
    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn stop(&mut self) {
        self.on = false;
    }

    /// Continues from the picture that is on the screen.
    fn start(&mut self, lens: &Transform, fov: f32) {
        *self = Self {
            on: true,
            eye: lens.translation,
            yaw: yaw_of(lens.forward().into()),
            pitch: pitch_of(lens.forward().into()),
            fov: fov.to_degrees(),
            speed: self.speed,
            ..default()
        };
    }

    /// Moves on by `dt` seconds. `push` is right, up and forward, each -1 to 1.
    fn fly(&mut self, push: Vec3, fast: bool, turn: Vec2, zoom: f32, dt: f32) {
        // Zoomed in, the same movement of the hand turns the picture less.
        let turn = turn * (self.fov / FOV).min(1.0);
        self.yaw = wrap(self.yaw + turn.x);
        self.pitch = (self.pitch + turn.y).clamp(-STEEPEST, STEEPEST);
        let forward = direction(self.yaw, self.pitch);
        let right = direction(self.yaw - std::f32::consts::FRAC_PI_2, 0.0);
        let wish = right * push.x + Vec3::Y * push.y + forward * push.z;
        let speed = self.speed * if fast { FAST } else { 1.0 };
        let goal = wish.clamp_length_max(1.0) * speed;
        self.velocity += (goal - self.velocity) * ease(GLIDE, dt);
        self.eye = (self.eye + self.velocity * dt).clamp(Vec3::splat(-FENCE), Vec3::splat(FENCE));
        let [narrow, wide] = ZOOM_RANGE;
        self.fov = (self.fov * ZOOM.powf(-zoom * dt)).clamp(narrow, wide);
    }

    /// Keeps the lens between the walls.
    fn stay_inside(&mut self) {
        let low = ROOM.min + Vec3::new(WALL, FLOOR, WALL);
        self.eye = self.eye.clamp(low, ROOM.max - Vec3::splat(WALL));
    }

    fn scroll(&mut self, clicks: f32) {
        let [slow, fast] = SPEED_RANGE;
        self.speed = (self.speed * WHEEL_STEP.powf(clicks)).clamp(slow, fast);
    }
}

/// F8 on and off, and F to stop the world while it is on.
pub(super) fn toggle(
    grip: Res<Grip>,
    playing: Res<Playing>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    camera: Query<(&Transform, &Projection), With<GameCamera>>,
    mut free: ResMut<FreeCamera>,
    mut time: ResMut<Time<Virtual>>,
) {
    let (Ok(actions), Ok((lens, projection))) = (controls.single(), camera.single()) else {
        return;
    };
    if grip.just_pressed(actions, Action::FreeCamera) {
        if free.on {
            free.stop();
            if playing.is_offline() {
                time.unpause();
            }
        } else {
            let fov = match projection {
                Projection::Perspective(lens) => lens.fov,
                _ => FOV.to_radians(),
            };
            free.start(lens, fov);
        }
    } else if free.on && playing.is_offline() && grip.just_pressed(actions, Action::Special) {
        if time.is_paused() {
            time.unpause();
        } else {
            time.pause();
        }
    }
}

pub(super) fn fly(
    time: Res<Time<Real>>,
    view: Res<View>,
    grip: Res<Grip>,
    look: Res<LookInput>,
    wheel: Res<AccumulatedMouseScroll>,
    space: Space,
    controls: Query<&ActionState<Action>, With<Controls>>,
    mut free: ResMut<FreeCamera>,
    mut camera: Query<(&mut Transform, &mut Projection, &mut LensFocus), With<GameCamera>>,
) {
    if *view != View::Free {
        return;
    }
    let Ok((mut lens, mut projection, mut focus)) = camera.single_mut() else {
        return;
    };
    // A hitch should not throw the camera across the room.
    let dt = time.delta_secs().min(0.1);
    if let (true, Ok(actions)) = (grip.is_held(), controls.single()) {
        let stick = actions.axis_pair(&Action::DriveStick);
        let on = |action| f32::from(u8::from(grip.pressed(actions, action)));
        let push = Vec3::new(
            actions.clamped_value(&Action::Steer) + stick.x,
            actions.clamped_value(&Action::Strafe) + on(Action::Jump),
            actions.clamped_value(&Action::Throttle) + stick.y,
        );
        let push = push.clamp(Vec3::NEG_ONE, Vec3::ONE);
        // A resting stick is never quite at zero.
        let push = if push.length() < 0.12 {
            Vec3::ZERO
        } else {
            push
        };
        let zoom = on(Action::FirePrimary) - on(Action::FireSecondary);
        let fast = grip.pressed(actions, Action::Boost);
        free.scroll(wheel.delta.y.clamp(-4.0, 4.0));
        free.fly(push, fast, look.mouse + look.stick * dt, zoom, dt);
        free.stay_inside();
    }
    lens.translation = free.eye;
    lens.rotation = Quat::from_euler(EulerRot::YXZ, free.yaw, free.pitch, 0.0);
    if let Projection::Perspective(lens) = &mut *projection {
        lens.fov = free.fov.to_radians();
    }
    let seen = Dir3::new(direction(free.yaw, free.pitch))
        .ok()
        .and_then(|along| space.cast_ray(free.eye, along, FENCE, true, &shot_filter()))
        .map_or(FENCE, |hit| hit.distance);
    free.focus += (seen - free.focus) * ease(8.0, dt);
    *focus = LensFocus {
        distance: free.focus,
        range: SHARP + free.focus * SHARP_SHARE,
        strength: BLUR,
        tilt: 0.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_from_the_picture_on_the_screen() {
        let lens =
            Transform::from_xyz(3.0, 4.0, 5.0).looking_at(Vec3::new(20.0, 0.0, 9.0), Vec3::Y);
        let mut free = FreeCamera::default();
        free.start(&lens, 0.8);
        assert!(free.is_on() && free.eye == lens.translation);
        let view = direction(free.yaw, free.pitch);
        assert!(view.distance(lens.forward().into()) < 1e-3);
        assert!((free.fov.to_radians() - 0.8).abs() < 1e-3);
    }

    #[test]
    fn it_flies_where_it_looks_and_glides_to_a_stop() {
        let mut free = FreeCamera::default();
        free.start(&Transform::default(), 0.8);
        for _ in 0..120 {
            free.fly(Vec3::Z, false, Vec2::ZERO, 0.0, 1.0 / 60.0);
        }
        assert!(free.eye.z < -60.0 && free.eye.x.abs() < 1e-3);
        for _ in 0..120 {
            free.fly(Vec3::ZERO, false, Vec2::ZERO, 0.0, 1.0 / 60.0);
        }
        assert!(free.velocity.length() < 0.01);
        // Right is right, also after looking up.
        let before = free.eye;
        free.fly(Vec3::ZERO, false, Vec2::new(0.0, 0.7), 0.0, 1.0 / 60.0);
        for _ in 0..30 {
            free.fly(Vec3::X, true, Vec2::ZERO, 0.0, 1.0 / 60.0);
        }
        assert!(free.eye.x > before.x + 20.0 && (free.eye.y - before.y).abs() < 1e-2);
    }

    #[test]
    fn it_stays_in_the_room() {
        let mut free = FreeCamera::default();
        for way in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z] {
            free.start(&Transform::from_xyz(0.0, 20.0, 0.0), 0.8);
            for _ in 0..900 {
                free.fly(way, true, Vec2::ZERO, 0.0, 1.0 / 60.0);
                free.stay_inside();
            }
            assert!(ROOM.contains(free.eye), "{way}: at {}", free.eye);
            assert!(free.eye.y >= FLOOR, "{way}: at {}", free.eye);
        }
    }

    #[test]
    fn speed_and_zoom_stay_in_their_ranges() {
        let mut free = FreeCamera::default();
        free.scroll(100.0);
        assert_eq!(free.speed, SPEED_RANGE[1]);
        free.scroll(-200.0);
        assert_eq!(free.speed, SPEED_RANGE[0]);
        for _ in 0..600 {
            free.fly(Vec3::ZERO, false, Vec2::ZERO, 1.0, 1.0 / 60.0);
        }
        assert_eq!(free.fov, ZOOM_RANGE[0]);
    }
}
