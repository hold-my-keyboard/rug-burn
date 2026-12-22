//! One car during one tick: what motor, brakes, steering and helpers want from its wheels.

use super::assist::{self, Flight, Motion};
use super::engine;
use super::footing::Footing;
use super::handling::{Axle, CUSHION, Handling};
use super::solve::{Leg, Outside};
use super::suspension::{self, Spring};
use super::{DriveInput, VehicleState, Wheels, hull};
use crate::combat::Status;
use crate::shells::{DriveKind, MAX_WHEELS, ShellSpec};
use crate::stats::VehicleStats;
use crate::surface::GroundSurface;
use crate::units::{GRAVITY, TICK};
use bevy::prelude::*;

/// Below this input a pedal or stick counts as released.
pub const DEAD_ZONE: f32 = 0.05;
/// Below this speed a car without throttle holds its brakes.
const PARK_SPEED: f32 = 2.5;
/// Coasting cars come to rest: below `REST_SPEED` the brakes come in up to this much, enough for a
/// slope of 20 degrees.
const REST_BRAKE: f32 = 40.0;
const REST_SPEED: f32 = 16.0;
/// Pressing the throttle against the way the car rolls brakes until this speed.
const TURNAROUND_SPEED: f32 = 1.5;
/// Brakes stop just short of locking the wheels.
const ANTILOCK: f32 = 0.92;
/// Share of brake force on the front wheels of a car that brakes hard.
const FRONT_BRAKES: f32 = 0.58;
/// Wheels may spin from the first to the second slide angle in radians, and when taking off.
const SPIN_SLIDE: [f32; 2] = [0.10, 0.28];
const SPIN_START: f32 = 6.0;
/// Share of the turn that tracks and rollers do not scrub against.
const SCRUB_FREE: f32 = 0.9;
/// How quickly tracks, rollers and hover shells reach their turning speed, 1/s.
const PIVOT_GAIN: [f32; 3] = [11.0, 14.0, 6.0];
/// Tracks, rollers and hover shells may turn this much faster than their path can bend. More would
/// only spin them around.
const PIVOT_LEAD: [f32; 3] = [1.05, 1.10, 1.25];
/// Slide in radians from which they turn back towards the way they go, and how hard, 1/s.
const PIVOT_SLIDE: [f32; 3] = [0.16, 0.30, 0.55];
const PIVOT_CATCH: f32 = 7.0;
/// They do so above this speed. Slower, turning on the spot is what they are good at.
const PIVOT_SPEED: f32 = 14.0;
/// Top sideways speed of roller wheels and hover shells, as a share of the top speed.
const STRAFE_SHARE: f32 = 0.66;
/// How far a hover shell leans into its turns, as a share of its weight times half its width.
const BANKING: f32 = 0.38;
/// The boost lifts no more than this share of the car's weight.
const BOOST_LIFT: f32 = 0.6;
/// Rolling resistance starts with this share at walking pace and is complete at `DRAG_SPEED`.
const DRAG_FLOOR: f32 = 0.35;
const DRAG_SPEED: f32 = 60.0;
/// Acceleration the drag table is written for. Weaker motors get through soft ground more slowly,
/// but they do get through.
const DRAG_MOTOR: f32 = 60.0;
/// Extra rolling resistance of tyres that are stuck in glue, units/s².
const GLUE_DRAG: f32 = 46.0;
/// Oil on the tyres: what is left of the grip at the front and rear. The rear lets go first.
const OILED_GRIP: [f32; 2] = [0.34, 0.20];
/// A popped tyre: share of its grip that is left, and its rolling resistance.
const FLAT_GRIP: f32 = 0.55;
const FLAT_DRAG: f32 = 34.0;
/// Grip that is left at the front and rear for a moment after rolling over something that rolls
/// itself. Pencils and marbles spin out whoever steers on them.
const SKATING_GRIP: [f32; 2] = [0.62, 0.34];
/// Tracks and the big wheels of a crawler, larger than this, feel this much of it.
const SKATING_HEAVY: f32 = 0.3;
const BIG_WHEEL: f32 = 1.0;
/// Angle in radians by which a flat front tyre pulls the steering to its side, and a flat rear one.
const FLAT_PULL: [f32; 2] = [0.016, 0.007];

/// One vehicle during one tick.
pub struct Car<'a> {
    pub spec: &'static ShellSpec,
    pub hand: &'static Handling,
    pub stats: &'a VehicleStats,
    pub status: &'a Status,
    pub input: &'a DriveInput,
    pub footing: &'a Footing,
    pub springs: [Spring; MAX_WHEELS],
    pub rotation: Quat,
    /// Centre of mass in the world.
    pub middle: Vec3,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub motion: Motion,
    pub grounded: u8,
    /// Throttle without electronics is no throttle.
    pub throttle: f32,
    pub handbrake: bool,
    /// Rolled over marbles or pencils a moment ago.
    pub skating: bool,
}

/// What the driver's feet do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pedals {
    /// Motor on, forwards or backwards.
    Drive,
    /// Slowing down, with this much of the brakes.
    Brake(f32),
    /// Nothing pressed.
    Roll,
    /// Standing still on the brakes.
    Park,
}

impl Car<'_> {
    pub fn pedals(&self) -> Pedals {
        let pressed = self.throttle.abs() > DEAD_ZONE;
        let speed = self.motion.speed;
        if pressed && self.throttle * speed < 0.0 && speed.abs() > TURNAROUND_SPEED {
            return Pedals::Brake(self.throttle.abs());
        }
        if pressed {
            return Pedals::Drive;
        }
        let turns = self.stats.drive != DriveKind::Wheeled
            && (self.input.steer.abs() > DEAD_ZONE || self.input.strafe.abs() > DEAD_ZONE);
        if self.motion.planar() < PARK_SPEED && !turns {
            Pedals::Park
        } else {
            Pedals::Roll
        }
    }

    fn on_track(&self) -> bool {
        let wheels = self.footing.probes.iter().zip(&self.footing.surface);
        wheels
            .into_iter()
            .any(|(p, s)| p.is_some() && *s == GroundSurface::PlasticTrack)
    }

    fn strafe_speed(&self) -> f32 {
        self.stats.top_speed * STRAFE_SHARE
    }

    /// Steering angle of a wheel, positive to the left like every rotation around `up`.
    pub fn wheel_angle(&self, stick: f32, index: usize) -> f32 {
        if self.stats.drive != DriveKind::Wheeled {
            return 0.0;
        }
        let first = self.spec.wheels[0].pos.z;
        let last = self.spec.wheels[self.spec.wheels.len() - 1].pos.z;
        let share = self.spec.wheels[index].steer;
        -assist::front_wheels(
            self.hand,
            self.stats.steer,
            last - first,
            stick,
            &self.motion,
        ) * share
            + self.flat_pull() * share.max(0.0)
    }

    /// How far flat tyres turn the steering, positive to the left.
    fn flat_pull(&self) -> f32 {
        let wheels = self.spec.wheels.iter().enumerate();
        wheels
            .filter(|(index, _)| self.status.is_popped(*index))
            .map(|(_, wheel)| {
                let rear = wheel.pos.z > self.spec.center_of_mass.z;
                -wheel.pos.x.signum() * FLAT_PULL[usize::from(rear)]
            })
            .sum()
    }

    fn axle(&self, index: usize) -> &'static Axle {
        if self.stats.drive == DriveKind::Hover {
            &CUSHION
        } else {
            self.hand
                .axle(self.spec.wheels[index].pos.z > self.spec.center_of_mass.z)
        }
    }

    /// Friction of one wheel along and across its way.
    pub fn friction(&self, index: usize) -> Vec2 {
        let axle = self.axle(index);
        let mut grip = self.stats.grip * self.footing.contact[index].grip;
        if self.status.oiled > 0.0 && self.stats.drive != DriveKind::Hover {
            let rear = self.spec.wheels[index].pos.z > 0.0;
            grip *= OILED_GRIP[usize::from(rear)];
        }
        if self.status.is_popped(index) {
            grip *= FLAT_GRIP;
        }
        if self.skating && self.stats.drive != DriveKind::Hover {
            let rear = self.spec.wheels[index].pos.z > self.spec.center_of_mass.z;
            let left = SKATING_GRIP[usize::from(rear)];
            grip *= if self.steps_over_toys() {
                1.0 - (1.0 - left) * SKATING_HEAVY
            } else {
                left
            };
        }
        Vec2::new(axle.bite, axle.grip) * grip
    }

    /// Tracks and big wheels hardly notice what rolls away under them.
    fn steps_over_toys(&self) -> bool {
        self.stats.drive != DriveKind::Wheeled || self.spec.wheels[0].radius > BIG_WHEEL
    }

    /// How far the motor may overpower the tyres. The electronics keep the wheels from spinning when
    /// the car goes straight, and look away while it slides or takes off.
    fn wheelspin(&self) -> f32 {
        let slide = assist::fade(self.motion.slide().abs(), SPIN_SLIDE);
        let start = 1.0 - self.motion.planar() / SPIN_START;
        1.0 + (self.hand.wheelspin - 1.0) * slide.max(start).clamp(0.0, 1.0)
    }

    /// Rolling resistance of one wheel in force units.
    fn resistance(&self, index: usize) -> f32 {
        let pace = (self.motion.planar() / DRAG_SPEED).min(1.5);
        let motor = (self.stats.acceleration / DRAG_MOTOR).clamp(0.45, 1.5);
        let mut drag =
            self.footing.contact[index].drag * (DRAG_FLOOR + (1.0 - DRAG_FLOOR) * pace) * motor;
        if self.status.glued > 0.0 {
            drag += GLUE_DRAG * motor;
        }
        if self.status.is_popped(index) {
            drag += FLAT_DRAG * motor;
        }
        drag * self.springs[index].carried
    }

    /// Sets up the wheels for the solver.
    pub fn legs(&self, state: &VehicleState, wheels: &Wheels, pedals: Pedals) -> [Leg; MAX_WHEELS] {
        let mut legs = [Leg::default(); MAX_WHEELS];
        let count = self.spec.wheels.len();
        let kind = self.stats.drive;
        let shift = engine::shift_share(self.hand.gearbox, state.shift);
        let loose = self.wheelspin();
        for index in 0..count {
            let wheel = &self.spec.wheels[index];
            let now = &wheels.each[index];
            let spring = self.springs[index];
            let axle = self.axle(index);
            let rear = wheel.pos.z > self.spec.center_of_mass.z;
            let friction = self.friction(index);
            let mut leg = Leg {
                up: self.up,
                normal: self.up,
                along: self.forward,
                across: self.forward.cross(self.up),
                spring,
                partner: suspension::bar_partner(self.spec, index).unwrap_or(index),
                bar: spring.stiffness * self.hand.roll_bar[usize::from(rear)],
                friction,
                load_exponent: self.hand.load_exponent,
                tyre: axle.tyre,
                resist: self.resistance(index),
                rim_mass: spring.carried * self.hand.wheel_weight,
                floats: kind == DriveKind::Hover,
                belt: match kind {
                    DriveKind::Tracked => usize::from(wheel.pos.x > 0.0),
                    DriveKind::Wheeled if self.hand.locked_rear && rear => count - 1,
                    _ => index,
                },
                ..default()
            };
            leg.hoist = self.footing.hoist[index];
            leg.hub = self.rotation * (wheel.pos - self.spec.center_of_mass);
            if let Some(probe) = &self.footing.probes[index] {
                let heading = Quat::from_axis_angle(self.up, now.steer) * self.forward;
                leg.contact = true;
                leg.normal = probe.normal;
                leg.along = heading.reject_from(probe.normal).normalize_or(self.forward);
                leg.across = leg.along.cross(probe.normal);
                leg.arm = probe.point - self.middle;
                let height = -leg.arm.dot(self.up);
                leg.drive_arm = leg.arm + self.up * height * (1.0 - self.hand.squat);
                leg.corner_arm = leg.arm + self.up * height * (1.0 - self.hand.lean);
                leg.slide_arm = leg.arm;
                if kind != DriveKind::Wheeled {
                    leg.slide_arm -= self.forward * leg.arm.dot(self.forward) * SCRUB_FREE;
                }
                leg.ground = self.footing.ground[index];
            }

            // The most this wheel can push along its way with the weight it carried last tick.
            let hold = friction.x * now.load.max(0.15) * spring.preload;
            let brake = |deceleration: f32| (deceleration * spring.carried).min(hold * ANTILOCK);
            match pedals {
                Pedals::Drive => {
                    let rim = if wheel.radius > 0.0 {
                        now.spin_speed * wheel.radius
                    } else {
                        self.motion.speed
                    };
                    let push = engine::push(self.stats, rim, state.drive) * shift * wheel.drive;
                    let most = hold * loose;
                    leg.motor = push.clamp(-most, most);
                }
                Pedals::Brake(amount) => {
                    let bias = if rear {
                        1.0 - FRONT_BRAKES
                    } else {
                        FRONT_BRAKES
                    } * 2.0;
                    leg.brake = brake(self.stats.braking * amount * bias);
                }
                Pedals::Roll => {
                    let slow = 1.0 - self.motion.planar() / REST_SPEED;
                    leg.brake = brake(self.hand.coast.max(REST_BRAKE * slow));
                }
                Pedals::Park => leg.brake = hold.max(spring.preload) * 4.0,
            }
            if self.handbrake && (rear || kind != DriveKind::Wheeled) {
                leg.motor = 0.0;
                leg.brake = if kind == DriveKind::Wheeled {
                    spring.preload * 6.0
                } else {
                    brake(self.stats.braking)
                };
            }
            if kind != DriveKind::Wheeled && pedals != Pedals::Park {
                // Brakes on a track or roller would also fight the turning. The motor slows it down
                // instead, both sides alike.
                leg.motor -= self.motion.speed.signum()
                    * leg
                        .brake
                        .min(self.motion.speed.abs() * spring.carried / TICK * 0.5);
                leg.brake = 0.0;
            }
            if kind != DriveKind::Wheeled && kind != DriveKind::Tracked {
                leg.side_speed = state.strafe * self.strafe_speed();
            }
            legs[index] = leg;
        }
        legs
    }

    /// Everything that pushes the car apart from its wheels.
    pub fn outside(&self, state: &VehicleState, legs: &mut [Leg; MAX_WHEELS]) -> Outside {
        let mass = self.stats.mass;
        let turning = hull::inertia(self.spec, mass);
        let speed = self.motion.speed;
        let flying = self.grounded == 0;
        let mut force = Vec3::ZERO;
        let mut torque = Vec3::ZERO;
        if state.boosting {
            let mut thrust = self.forward * engine::boost(self.stats, speed);
            // Cars are not rockets: only on track pieces does the boost carry them up a loop.
            if !self.on_track() {
                thrust.y = thrust.y.min(BOOST_LIFT * GRAVITY * mass);
            }
            force += thrust;
        }
        let share = self.motion.planar() / self.stats.top_speed;
        let lift = assist::weight(self.hand, flying, share);
        force += if flying { Vec3::Y } else { self.up } * lift * mass;

        if flying {
            let fly = Flight {
                throttle: self.throttle,
                stick: self.input.steer,
                stunt: self.handbrake,
            };
            let landing = self.footing.landing;
            let turn = assist::in_the_air(self.hand, &fly, self.rotation, self.spin, landing);
            let local = self.rotation.inverse() * turn;
            torque += self.rotation * (local * turning);
        } else if self.stats.drive == DriveKind::Wheeled {
            // Nobody catches a slide on oil or marbles.
            let helpless = self.status.oiled > 0.0 || self.skating && !self.steps_over_toys();
            if !helpless {
                let power = if self.handbrake {
                    1.0
                } else {
                    state.drive.max(0.0)
                };
                let turn = assist::slide_helper(
                    self.hand,
                    state.steer,
                    power,
                    self.handbrake,
                    &self.motion,
                );
                torque += self.up * turn * turning.y;
            }
        } else {
            let kind = match self.stats.drive {
                DriveKind::Tracked => 0,
                DriveKind::Mecanum => 1,
                _ => 2,
            };
            let gain = PIVOT_GAIN[kind];
            let bend = PIVOT_LEAD[kind] * self.motion.hold / self.motion.planar().max(1.0);
            let mut wanted = -state.steer * self.stats.steer.min(bend);
            // Sliding on purpose is fine, losing the tail is not.
            let slide = Motion {
                side: self.motion.side - state.strafe * self.strafe_speed(),
                ..self.motion
            }
            .slide();
            let beyond = slide - slide.clamp(-PIVOT_SLIDE[kind], PIVOT_SLIDE[kind]);
            if self.motion.speed > PIVOT_SPEED {
                wanted -= beyond * PIVOT_CATCH;
            }
            let half = self.spec.wheels[0].pos.x.abs();
            let most = self.motion.hold * mass * half * 1.6;
            let turn = (wanted - self.motion.yaw) * gain * turning.y;
            torque += self.up * turn.clamp(-most, most);
        }
        if self.stats.drive == DriveKind::Hover && !flying {
            // Fans push the body, not the ground.
            for leg in legs.iter_mut() {
                force += self.forward * leg.motor;
                leg.motor = 0.0;
            }
            let lean = state.steer * share.min(1.0) + state.strafe * 0.6;
            let weight = mass * GRAVITY * self.spec.wheels[0].pos.x.abs();
            torque += self.forward * lean * weight * BANKING;
        }
        let power = if self.handbrake {
            0.0
        } else {
            state.drive.max(0.0)
        };
        Outside {
            force,
            torque,
            gravity: Vec3::NEG_Y * GRAVITY,
            path: self.velocity.reject_from(self.up).normalize_or_zero(),
            glide: self.hand.drift.glide * power,
        }
    }
}
