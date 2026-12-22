//! The sentry trailer while it is towed: it swings around its pin, stands on its own wheels and
//! rolls.
//!
//! For the simulation the trailer is a part of the truck, so all of this is only for the eye. The
//! axle is dragged along behind the pin and never slips sideways; that is how a real trailer cuts
//! corners. `vehicles` puts the result into the pose of the model.

use crate::vehicles::{VehicleModel, visible_rate};
use asset_gen::weapons::Tow;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::ground_filter;
use core_sim::loadout::SecondaryWeapon;
use core_sim::shells::Shell;
use core_sim::vehicle::Vehicle;
use std::f32::consts::TAU;

/// From the mounting face back to the pin, from there to the axle and down to the floor, and the
/// radius of a wheel. Units at scale 1, as in `tools/blender/weapons/sentry_trailer.py`.
const PIN: f32 = 0.14;
const LENGTH: f32 = 1.92;
const HEIGHT: f32 = 1.0;
const WHEEL: f32 = 0.42;
/// With more than this the deck would cut into the truck, radians.
const MAX_SWING: f32 = 0.68;
const MAX_TILT: f32 = 0.6;
/// How far the tail hangs down in the air, and how fast it falls and is pushed up, radians per
/// second.
const HANG: f32 = 0.22;
const FALL: f32 = 2.4;
const PUSH: f32 = 9.0;
/// How far above and below the axle the floor is looked for.
const LOOK_UP: f32 = 1.6;
const LOOK_DOWN: f32 = 2.2;
/// The rim looks the same again after an eighth of a turn.
const RIM: f32 = TAU / 8.0;

/// The trailer behind a truck of the match.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Towed {
    pub tow: Tow,
    /// Where the axle was in the last frame, at the height of the pin.
    axle: Option<Vec3>,
}

impl Towed {
    /// The place of the whole model in the world as it is drawn behind this truck.
    pub fn model(&self, truck: &Transform, shell: Shell) -> Transform {
        let mount = SecondaryWeapon::SentryTrailer.mount(shell);
        let scale = shell.spec().mount_scale;
        let turn = Quat::from_rotation_y(self.tow.yaw) * Quat::from_rotation_x(self.tow.pitch);
        // It turns around the pin, not around its own origin.
        let pin = Vec3::Z * PIN;
        Transform {
            translation: truck.transform_point(mount + (pin - turn * pin) * scale),
            rotation: truck.rotation * turn,
            scale: Vec3::splat(scale),
        }
    }

    /// Moves the trailer after the truck. `floor` gives the height of the ground at a place.
    fn follow(
        &mut self,
        truck: &Transform,
        mount: Vec3,
        scale: f32,
        dt: f32,
        floor: impl Fn(Vec3) -> Option<f32>,
    ) {
        let length = LENGTH * scale;
        let pin = truck.transform_point(mount + Vec3::Z * PIN * scale);
        let straight = pin + truck.rotation * Vec3::Z * length;
        // Further away than it can be: the truck was put somewhere else.
        let old = self
            .axle
            .filter(|axle| axle.distance(pin) < length * 2.0)
            .unwrap_or_else(|| {
                self.tow = Tow::default();
                straight
            });

        let back = truck.rotation.inverse() * (old - pin);
        self.tow.yaw = back.x.atan2(back.z).clamp(-MAX_SWING, MAX_SWING);
        let turned = truck.rotation * Quat::from_rotation_y(self.tow.yaw);
        let axle = pin + turned * Vec3::Z * length;

        let way = (axle - old).dot(turned * Vec3::NEG_Z);
        let rate = visible_rate(way / (WHEEL * scale) / dt, RIM, dt);
        self.tow.roll = (self.tow.roll + rate * dt).rem_euclid(TAU);
        self.axle = Some(axle);

        // The angle that puts the wheels on the floor, seen from where they are without any.
        let wheels = pin + turned * Vec3::new(0.0, -HEIGHT * scale, length);
        let tilt = floor(axle).map_or(HANG, |floor| {
            let gap = (wheels.y - floor) / length;
            gap.clamp(-1.0, 1.0).asin().clamp(-MAX_TILT, MAX_TILT)
        });
        let step = tilt - self.tow.pitch;
        self.tow.pitch += step.clamp(-PUSH * dt, FALL * dt);
    }
}

/// Gives every truck that carries a trailer its [`Towed`].
pub fn hitch(
    mut commands: Commands,
    cars: Query<(Entity, &VehicleModel, Has<Towed>), (With<Vehicle>, Changed<VehicleModel>)>,
) {
    for (entity, model, towing) in &cars {
        let tows = model.0.secondary == SecondaryWeapon::SentryTrailer;
        if tows && !towing {
            commands.entity(entity).insert(Towed::default());
        } else if towing && !tows {
            commands.entity(entity).remove::<Towed>();
        }
    }
}

pub fn pull(
    time: Res<Time>,
    space: SpatialQuery,
    mut trucks: Query<(&VehicleModel, &Transform, &mut Towed)>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    for (model, truck, mut towed) in &mut trucks {
        let shell = model.0.shell;
        let mount = SecondaryWeapon::SentryTrailer.mount(shell);
        let floor = |at: Vec3| {
            let from = at + Vec3::Y * LOOK_UP;
            space
                .cast_ray(
                    from,
                    Dir3::NEG_Y,
                    LOOK_UP + LOOK_DOWN,
                    true,
                    &ground_filter(),
                )
                .map(|hit| from.y - hit.distance)
        };
        towed.follow(truck, mount, shell.spec().mount_scale, dt, floor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives a truck for three seconds and returns the trailer with the last place of the truck.
    fn drive(
        fps: f32,
        floor: impl Fn(Vec3) -> Option<f32>,
        path: impl Fn(f32) -> Transform,
    ) -> (Towed, Transform) {
        let mut towed = Towed::default();
        let mut at = path(0.0);
        for frame in 0..(3.0 * fps) as usize {
            at = path(frame as f32 / fps);
            towed.follow(&at, mount(), scale(), 1.0 / fps, &floor);
        }
        (towed, at)
    }

    fn mount() -> Vec3 {
        SecondaryWeapon::SentryTrailer.mount(Shell::Longhaul)
    }

    fn scale() -> f32 {
        Shell::Longhaul.spec().mount_scale
    }

    /// World position of the point where the wheels touch the ground.
    fn contact(towed: &Towed, truck: &Transform) -> Vec3 {
        let turn = Quat::from_rotation_y(towed.tow.yaw) * Quat::from_rotation_x(towed.tow.pitch);
        let pin = mount() + Vec3::Z * PIN * scale();
        truck.transform_point(pin + turn * Vec3::new(0.0, -HEIGHT, LENGTH) * scale())
    }

    #[test]
    fn it_runs_straight_behind_a_truck_that_drives_straight_on() {
        let (towed, truck) = drive(
            60.0,
            |_| Some(0.0),
            |t| Transform::from_xyz(0.0, 0.0, -30.0 * t),
        );
        assert!(towed.tow.yaw.abs() < 1e-3 && towed.tow.pitch.abs() < 1e-3);
        assert!(contact(&towed, &truck).y.abs() < 0.02);
    }

    #[test]
    fn it_lags_behind_in_a_corner_at_every_frame_rate() {
        // Counterclockwise from above: a left turn with a radius of 20.
        let circle = |t: f32| {
            let angle = 1.5 * t;
            Transform::from_xyz(20.0 * angle.cos(), 0.0, -20.0 * angle.sin())
                .with_rotation(Quat::from_rotation_y(angle))
        };
        let at = |fps| drive(fps, |_| Some(0.0), circle).0.tow.yaw;
        let slow = at(30.0);
        assert!((-0.6..-0.2).contains(&slow), "nose to the right: {slow}");
        assert!((slow - at(144.0)).abs() < 0.03, "{slow} {}", at(144.0));
    }

    #[test]
    fn it_stands_on_the_floor_when_the_truck_climbs_a_ramp() {
        // Flat until z = -40, from there up by 20 degrees.
        let slope = 20f32.to_radians();
        let floor = |z: f32| (-40.0 - z).max(0.0) * slope.tan();
        // A truck on two axles, 3.5 before and behind its middle.
        let path = |t: f32| {
            let z = -16.0 * t;
            let (front, rear) = (floor(z - 3.5), floor(z + 3.5));
            Transform::from_xyz(0.0, (front + rear) / 2.0, z)
                .with_rotation(Quat::from_rotation_x(((front - rear) / 7.0).atan()))
        };
        let mut towed = Towed::default();
        let mut worst = 0.0f32;
        for frame in 0..240 {
            let truck = path(frame as f32 / 60.0);
            towed.follow(&truck, mount(), scale(), 1.0 / 60.0, |at| Some(floor(at.z)));
            let wheels = contact(&towed, &truck);
            worst = worst.max((wheels.y - floor(wheels.z)).abs());
        }
        assert!(worst < 0.35, "wheels are {worst} off the floor");
        let rigid = 3.0 * scale() * slope.sin();
        assert!(worst < rigid / 3.0, "no better than nailed on: {rigid}");
    }

    #[test]
    fn the_model_is_where_its_wheels_are() {
        let truck = Transform::from_xyz(4.0, 1.0, -7.0).with_rotation(Quat::from_rotation_y(1.1));
        let towed = Towed {
            tow: Tow {
                yaw: 0.4,
                pitch: -0.2,
                roll: 1.0,
            },
            ..default()
        };
        let wheels = Vec3::new(0.0, -HEIGHT, PIN + LENGTH);
        let model = towed.model(&truck, Shell::Longhaul);
        let gap = model.transform_point(wheels) - contact(&towed, &truck);
        assert!(gap.length() < 1e-3, "{gap}");
    }

    #[test]
    fn a_respawn_puts_it_straight_behind_again() {
        let mut towed = Towed::default();
        let turned = Transform::from_rotation(Quat::from_rotation_y(0.4));
        towed.follow(&Transform::IDENTITY, mount(), scale(), 0.016, |_| Some(0.0));
        towed.follow(&turned, mount(), scale(), 0.016, |_| Some(0.0));
        assert!(towed.tow.yaw < -0.2);
        let elsewhere = Transform::from_xyz(200.0, 0.0, 50.0);
        towed.follow(&elsewhere, mount(), scale(), 0.016, |_| Some(0.0));
        assert!(towed.tow.yaw.abs() < 1e-4);
    }
}
