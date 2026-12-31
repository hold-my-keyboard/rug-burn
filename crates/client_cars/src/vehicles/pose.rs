//! How a vehicle moves as the eye sees it: from the ticks of the simulation to a smooth pose for
//! every drawn frame.
//!
//! The simulation steps 60 times a second, the screen may show 120 pictures. [`capture`] keeps the
//! last two ticks and [`observe`] blends them for the moment that is drawn, the way the physics engine
//! smooths the position of the body. Cars without fresh wheels (other players in a network game,
//! display models) get their wheels from the way they move.

use super::VehicleModel;
use super::spring::{Spring, follow, nearest_turn, visible_rate};
use super::wreck::Wreck;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::shells::MAX_WHEELS;
use std::f32::consts::TAU;

/// Ticks without news after which the wheels of a car count as stale.
const STALE_TICKS: u32 = 15;
/// Faster than this (units/s) is a teleport: a respawn, not a motion to react to.
const TELEPORT: f32 = 900.0;
/// Extra body lean in radians per unit/s² of acceleration, and the most it ever leans.
const LEAN: f32 = 0.000_42;
const MAX_LEAN: f32 = 0.085;
/// Antenna sway in radians per unit/s², and its limit.
const SWAY: f32 = 0.003;
const MAX_SWAY: f32 = 0.55;
/// A crushed car stays flat until the simulation has let go of this share of the blow, then it pops
/// back into shape.
const HELD_FLAT: f32 = 0.45;
/// A grapple opens once its boom is this far out, unless it holds something. Any earlier the open jaws
/// would still be inside the bow.
const REACHING: f32 = 0.5;
/// Pattern of a wheel repeats every this many radians (six spokes).
const SPOKES: f32 = TAU / 6.0;
/// Length of a track link in units, unless the tracks say otherwise.
const LINK: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelPose {
    /// Suspension position from rest in units, up positive.
    pub height: f32,
    /// Radians, left positive.
    pub steer: f32,
    /// Rolling speed in radians/s, forward positive.
    pub speed: f32,
}

/// Everything about a vehicle that moves, at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub wheels: [WheelPose; MAX_WHEELS],
    /// Direction of the main weapon in the body, radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Fork height, 0..1.
    pub lift: f32,
    /// 1 while a grapple is told to be open.
    pub claw: f32,
    /// Motor speed, 0..1.
    pub rpm: f32,
    /// Gatling spin-up or rail charge, 0..1.
    pub charge: f32,
    /// 1 right after a shot.
    pub recoil: f32,
    /// How flat it is pressed, 0..1.
    pub squash: f32,
}

impl Pose {
    pub fn lerp(&self, to: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            wheels: std::array::from_fn(|i| {
                let (a, b) = (&self.wheels[i], &to.wheels[i]);
                WheelPose {
                    height: mix(a.height, b.height),
                    steer: mix(a.steer, b.steer),
                    speed: mix(a.speed, b.speed),
                }
            }),
            yaw: mix(self.yaw, nearest_turn(self.yaw, to.yaw)),
            pitch: mix(self.pitch, to.pitch),
            lift: mix(self.lift, to.lift),
            claw: to.claw,
            rpm: mix(self.rpm, to.rpm),
            charge: mix(self.charge, to.charge),
            // A shot kicks at once; only the way back is smooth.
            recoil: if to.recoil > self.recoil {
                to.recoil
            } else {
                mix(self.recoil, to.recoil)
            },
            squash: mix(self.squash, to.squash),
        }
    }
}

/// The last two ticks of a simulated or replicated vehicle.
#[derive(Component, Clone, Debug, Default)]
pub struct Ticks {
    before: Pose,
    now: Pose,
    seen: bool,
    /// Ticks since the wheels last changed.
    wheels_age: u32,
}

/// What each vehicle does on the screen, with the parts that swing and settle in their own time.
#[derive(Component, Clone, Debug, Default)]
pub struct Motion {
    /// The pose of this frame.
    pub pose: Pose,
    /// World position and rotation one frame ago.
    pub(super) last: Option<(Vec3, Quat)>,
    /// World velocity, units/s.
    pub velocity: Vec3,
    /// Acceleration in the axes of the body, smoothed, units/s².
    pub accel: Vec3,
    /// Speed along the nose, units/s.
    pub speed: f32,
    /// Radians/s, left positive.
    pub yaw_rate: f32,
    /// Shown rolling angle of every wheel.
    pub spin: [f32; MAX_WHEELS],
    /// How far the belt of every wheel's track pod has run, then the left and the right track.
    pub belts: [f32; MAX_WHEELS + 2],
    /// Angle of things that always turn (fans), of a wind-up key, and of spinning barrels.
    pub fan: f32,
    pub key: f32,
    pub barrels: f32,
    /// Radians per second of the barrels right now; the weapon says.
    pub barrel_rate: f32,
    /// Length of a link of the tracks; the tracks say.
    pub link: Option<f32>,
    /// How far the wheels can rise into the body; the shell says.
    pub headroom: Option<f32>,
    /// How far a grapple is open, 0..1.
    pub claw: f32,
    /// How far the lids and legs of the tactical item are out, 0..1.
    pub open: f32,
    /// Extra roll and pitch of the body.
    pub lean: [Spring; 2],
    /// Sideways and lengthways tilt of antennas.
    pub sway: [Spring; 2],
    pub squash: Spring,
    /// How flat a crush holds the car until it pops back, and the crush it saw a frame ago.
    pub(super) pressed: f32,
    pub(super) crushed: f32,
    /// Seconds this car has been on the screen.
    pub clock: f32,
}

/// The simulation state a vehicle may have. Simulated and replicated vehicles have all of it, display
/// models only what the garage or the menu wants to pose.
#[derive(QueryData)]
pub struct PoseSource {
    wheels: Option<Ref<'static, Wheels>>,
    turret: Option<&'static Turret>,
    state: Option<&'static VehicleState>,
    primary: Option<&'static PrimaryState>,
    secondary: Option<&'static SecondaryState>,
    status: Option<&'static Status>,
    wreck: Option<&'static Wreck>,
}

/// Seconds the lids of an item stay open after each use.
const LID_TIME: f32 = 0.5;

/// Whether the tactical item is doing something right now. The trailer unfolds only after it has been
/// dropped, and then it is no longer part of the car.
fn at_work(item: SecondaryWeapon, state: &SecondaryState) -> bool {
    let just_used = state.cooldown > (item.spec().cooldown - LID_TIME).max(0.0);
    item != SecondaryWeapon::SentryTrailer
        && (state.lock_progress > 0.0 || state.active > 0.0 || just_used)
}

impl PoseSourceItem<'_, '_> {
    fn pose(&self) -> Pose {
        let mut pose = Pose::default();
        if let Some(wheels) = &self.wheels {
            for (shown, wheel) in pose.wheels.iter_mut().zip(&wheels.each) {
                *shown = WheelPose {
                    height: wheel.compression,
                    steer: wheel.steer,
                    speed: wheel.spin_speed,
                };
            }
        }
        if let Some(turret) = self.turret {
            pose.yaw = turret.yaw;
            pose.pitch = turret.pitch;
        }
        if let Some(state) = self.state {
            pose.lift = state.lift;
            pose.claw = f32::from(state.lift > REACHING && !state.carrying);
            pose.rpm = state.rpm;
        }
        if let Some(primary) = self.primary {
            pose.charge = primary.charge;
            pose.recoil = primary.recoil;
        }
        if let Some(status) = self.status {
            pose.squash = status.squash;
        }
        if self.wreck.is_some_and(|w| w.flat) {
            pose.squash = 1.0;
        }
        pose
    }
}

/// Remembers the state after every tick.
pub fn capture(mut cars: Query<(&mut Ticks, PoseSource)>) {
    for (mut ticks, source) in &mut cars {
        let fresh = source.wheels.as_ref().is_some_and(|w| w.is_changed());
        ticks.wheels_age = if fresh {
            0
        } else {
            ticks.wheels_age.saturating_add(1)
        };
        ticks.before = ticks.now;
        ticks.now = source.pose();
        if !ticks.seen {
            ticks.seen = true;
            ticks.before = ticks.now;
        }
    }
}

/// Works out the pose of this frame for every vehicle on the screen.
pub fn observe(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut cars: Query<(
        &VehicleModel,
        &Transform,
        &mut Motion,
        Option<&Ticks>,
        PoseSource,
        Has<Simulated>,
    )>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    let share = fixed.overstep_fraction();
    for (model, at, mut motion, ticks, source, simulated) in &mut cars {
        let spec = model.0.shell.spec();
        let motion = &mut *motion;
        motion.watch(at, dt);
        let mut pose = match ticks {
            Some(ticks) if ticks.seen => ticks.before.lerp(&ticks.now, share),
            _ => source.pose(),
        };
        let known = match ticks {
            Some(ticks) => ticks.wheels_age <= STALE_TICKS,
            None => source.wheels.is_some(),
        };
        if !known {
            pose.wheels = motion.guess_wheels(spec, dt);
        }
        if ticks.is_some() && !simulated {
            // News about other players comes less often than ticks do: glide to it.
            let old = motion.pose;
            let glide = follow(22.0, dt);
            pose.yaw = old.yaw + (nearest_turn(old.yaw, pose.yaw) - old.yaw) * glide;
            pose.pitch = old.pitch + (pose.pitch - old.pitch) * glide;
            pose.lift = old.lift + (pose.lift - old.lift) * glide;
            pose.rpm = old.rpm + (pose.rpm - old.rpm) * glide;
        }
        motion.pose = pose;
        let item = source.secondary;
        let open = item.is_some_and(|s| at_work(model.0.secondary, s));
        motion.open += (f32::from(open) - motion.open) * follow(12.0, dt);
        motion.advance(spec, dt);
    }
}

impl Motion {
    /// Velocity and acceleration from where the car is now and where it was a frame ago.
    fn watch(&mut self, at: &Transform, dt: f32) {
        let now = (at.translation, at.rotation);
        let Some((place, facing)) = self.last.replace(now) else {
            return;
        };
        let velocity = (at.translation - place) / dt;
        if velocity.length() > TELEPORT {
            self.velocity = Vec3::ZERO;
            self.accel = Vec3::ZERO;
            self.speed = 0.0;
            self.yaw_rate = 0.0;
            return;
        }
        let accel = at.rotation.inverse() * ((velocity - self.velocity) / dt);
        self.accel += (accel - self.accel) * follow(12.0, dt);
        self.velocity = velocity;
        self.speed = velocity.dot(at.rotation * Vec3::NEG_Z);
        let turn = (facing.inverse() * at.rotation).to_scaled_axis().y / dt;
        self.yaw_rate += (turn - self.yaw_rate) * follow(15.0, dt);
    }

    /// Wheels that fit the motion of a car whose wheels nobody told us about.
    fn guess_wheels(&self, spec: &ShellSpec, dt: f32) -> [WheelPose; MAX_WHEELS] {
        let steers = matches!(spec.drive, DriveKind::Wheeled);
        let length = {
            let z = spec.wheels.iter().map(|w| w.pos.z);
            z.clone().fold(f32::MIN, f32::max) - z.fold(f32::MAX, f32::min)
        };
        // The path of a car says how far its front wheels are turned. Standing still says nothing.
        let turn = if steers && self.speed.abs() > 4.0 {
            (self.yaw_rate * length / self.speed)
                .atan()
                .clamp(-0.7, 0.7)
        } else {
            0.0
        };
        std::array::from_fn(|i| {
            let old = self.pose.wheels[i];
            let Some(wheel) = spec.wheels.get(i) else {
                return WheelPose::default();
            };
            let road = self.speed + self.yaw_rate * wheel.pos.x;
            WheelPose {
                height: old.height * (1.0 - follow(8.0, dt)),
                steer: old.steer + (turn * wheel.steer - old.steer) * follow(10.0, dt),
                speed: if wheel.radius > 0.0 {
                    road / wheel.radius
                } else {
                    0.0
                },
            }
        })
    }

    /// Moves everything that keeps its own time forward by one frame.
    fn advance(&mut self, spec: &ShellSpec, dt: f32) {
        self.clock += dt;
        let pose = self.pose;
        self.claw += (pose.claw - self.claw) * follow(12.0, dt);
        let mut sides = [(0.0, 0.0); 2];
        let link = self.link.unwrap_or(LINK);
        for (i, wheel) in spec.wheels.iter().enumerate() {
            let speed = pose.wheels[i].speed;
            self.spin[i] = (self.spin[i] + visible_rate(speed, SPOKES, dt) * dt) % TAU;
            let road = speed * wheel.radius;
            self.belts[i] += visible_rate(road, link, dt) * dt;
            let side = &mut sides[usize::from(wheel.pos.x > 0.0)];
            side.0 += road;
            side.1 += 1.0;
        }
        for (side, (sum, count)) in sides.into_iter().enumerate() {
            let road = sum / f32::max(count, 1.0);
            self.belts[MAX_WHEELS + side] += visible_rate(road, link, dt) * dt;
        }
        self.fan = (self.fan + visible_rate(14.0 + 60.0 * pose.rpm, SPOKES, dt) * dt) % TAU;
        self.key = (self.key + (0.6 + self.speed.abs() * 0.06) * dt) % TAU;
        let barrels = visible_rate(self.barrel_rate, SPOKES, dt);
        self.barrels = (self.barrels + barrels * dt) % TAU;

        let lean = [self.accel.x, -self.accel.z].map(|a| (a * LEAN).clamp(-MAX_LEAN, MAX_LEAN));
        for (spring, target) in self.lean.iter_mut().zip(lean) {
            spring.step(target, 3.2, 0.45, dt);
        }
        let sway = [-self.accel.x, self.accel.z].map(|a| (a * SWAY).clamp(-MAX_SWAY, MAX_SWAY));
        for (spring, target) in self.sway.iter_mut().zip(sway) {
            spring.step(target, 4.5, 0.12, dt);
        }
        if pose.squash > self.crushed {
            // The blow lands at once; popping back into shape is the springy part.
            self.pressed = pose.squash;
            self.squash = Spring {
                x: pose.squash,
                v: 0.0,
            };
        } else {
            if pose.squash < self.pressed * HELD_FLAT {
                self.pressed = 0.0;
            }
            self.squash.step(self.pressed, 5.0, 0.35, dt);
        }
        self.crushed = pose.squash;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending_takes_the_short_way_and_kicks_at_once() {
        let a = Pose {
            yaw: 3.0,
            recoil: 0.0,
            ..default()
        };
        let b = Pose {
            yaw: -3.0,
            recoil: 1.0,
            ..default()
        };
        let half = a.lerp(&b, 0.5);
        assert!(half.yaw > 3.0 && half.yaw < 3.3, "{}", half.yaw);
        assert_eq!(half.recoil, 1.0);
        assert!(
            (b.lerp(&a, 0.5).recoil - 0.5).abs() < 1e-6,
            "and slides back smoothly"
        );
    }

    /// Drives a car along a path given by position and heading over time.
    fn drive(shell: Shell, fps: f32, path: impl Fn(f32) -> Transform) -> Motion {
        let mut motion = Motion::default();
        let dt = 1.0 / fps;
        for frame in 0..(2.0 * fps) as usize {
            let at = path(frame as f32 * dt);
            motion.watch(&at, dt);
            motion.pose.wheels = motion.guess_wheels(shell.spec(), dt);
            motion.advance(shell.spec(), dt);
        }
        motion
    }

    fn circle(speed: f32, radius: f32) -> impl Fn(f32) -> Transform {
        move |t| {
            // Counterclockwise from above: a left turn.
            let angle = speed / radius * t;
            Transform::from_xyz(radius * angle.cos(), 0.0, -radius * angle.sin())
                .with_rotation(Quat::from_rotation_y(angle))
        }
    }

    #[test]
    fn a_remote_car_in_a_left_turn_steers_left_and_rolls_right() {
        for fps in [30.0, 60.0, 144.0] {
            let motion = drive(Shell::Brickhouse, fps, circle(40.0, 60.0));
            let front = motion.pose.wheels[0];
            assert!((motion.speed - 40.0).abs() < 1.0, "{fps}: {}", motion.speed);
            assert!(
                front.steer > 0.03 && front.steer < 0.4,
                "{fps}: {}",
                front.steer
            );
            let radius = Shell::Brickhouse.spec().wheels[0].radius;
            let expected = 40.0 / radius;
            assert!(
                (front.speed - expected).abs() < expected * 0.1,
                "{fps}: {}",
                front.speed
            );
            assert!(
                motion.lean[0].x < -0.005,
                "leans out of the turn: {}",
                motion.lean[0].x
            );
        }
    }

    #[test]
    fn a_tank_turning_on_the_spot_runs_its_tracks_against_each_other() {
        let motion = drive(Shell::Bulwark, 60.0, |t| {
            Transform::from_rotation(Quat::from_rotation_y(1.5 * t))
        });
        let [left, right] = [motion.belts[MAX_WHEELS], motion.belts[MAX_WHEELS + 1]];
        assert!(left < -0.3 && right > 0.3, "{left} {right}");
    }

    #[test]
    fn a_respawn_does_not_throw_the_body_around() {
        let motion = drive(Shell::Dustmite, 60.0, |t| {
            Transform::from_xyz(if t < 1.0 { 0.0 } else { 300.0 }, 0.0, 0.0)
        });
        assert!(motion.lean.iter().all(|s| s.x.abs() < 1e-3));
        assert!(motion.accel.length() < 1.0);
    }

    #[test]
    fn a_crushed_car_pops_back_past_its_height() {
        let spec = Shell::Dustmite.spec();
        let mut motion = Motion::default();
        let dt = 1.0 / 60.0;
        // The simulation lets go over half a second.
        let held = |t: f32| (1.0 - 1.8 * t).max(0.0);
        let (mut lowest, mut flat) = (1.0f32, 0);
        for frame in 0..120 {
            motion.pose.squash = held(frame as f32 * dt);
            motion.advance(spec, dt);
            flat += usize::from(motion.squash.x > 0.95);
            lowest = lowest.min(motion.squash.x);
        }
        assert!(flat > 12, "stays flat long enough to see it: {flat} frames");
        assert!(lowest < -0.1, "overshoots: {lowest}");
        assert!(motion.squash.x.abs() < 0.03, "settles: {}", motion.squash.x);
    }
}
