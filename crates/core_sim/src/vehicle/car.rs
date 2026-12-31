//! One car during one tick: what motor, brakes, steering and helpers want from its wheels.

use super::assist::{self, Flight, Motion};
use super::engine;
use super::footing::Footing;
use super::handling::{Axle, CUSHION, Handling};
use super::jets;
use super::solve::{Leg, Outside};
use super::suspension::{self, Spring};
use super::tools::Hold;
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
const PARK_SPEED: f32 = 2.0;
/// Coasting cars come to rest: below `REST_SPEED` the brakes come in up to this much, enough for a
/// slope of 20 degrees.
const REST_BRAKE: f32 = 30.0;
const REST_SPEED: f32 = 10.0;
/// Pressing the throttle against the way the car rolls brakes until this speed.
const TURNAROUND_SPEED: f32 = 1.5;
/// Brakes stop just short of locking the wheels.
const ANTILOCK: f32 = 0.92;
/// Share of brake force on the front wheels of a car that brakes hard.
const FRONT_BRAKES: f32 = 0.58;
/// Wheels may spin from the first to the second slide angle in radians, and when taking off.
const SPIN_SLIDE: [f32; 2] = [0.10, 0.28];
const SPIN_START: f32 = 4.0;
/// Share of the turn that tracks and rollers do not scrub against.
const SCRUB_FREE: f32 = 0.9;
/// How quickly tracks, rollers and hover shells reach their turning speed, 1/s.
const PIVOT_GAIN: [f32; 3] = [7.5, 9.0, 5.5];
/// From this much steering on, what is left of the scrubbing cannot hold them back at all. Somebody who
/// does not steer keeps it: it is what holds a tank straight when it is run into.
const PIVOT_FREE: f32 = 0.2;
/// Tracks, rollers and hover shells may turn this much faster than their path can bend. More would
/// only spin them around.
const PIVOT_LEAD: [f32; 3] = [1.05, 1.10, 1.25];
/// Slide in radians from which they turn back towards the way they go, and how hard, 1/s.
const PIVOT_SLIDE: [f32; 3] = [0.16, 0.30, 0.55];
const PIVOT_CATCH: f32 = 7.0;
/// They do so above this speed. Slower, turning on the spot is what they are good at.
const PIVOT_SPEED: f32 = 8.0;
/// The power turn of hovercraft and cars on rollers: how much faster and harder they come round, and how
/// much further they may slide, radians.
const POWER_TURN: f32 = 0.9;
const POWER_SLIDE: f32 = 0.7;
/// Top sideways speed of roller wheels and hover shells, as a share of the top speed.
const STRAFE_SHARE: f32 = 0.66;
/// How far a hover shell leans into its turns, as a share of its weight times half its width.
const BANKING: f32 = 0.38;
/// The boost lifts no more than this share of the car's weight.
const BOOST_LIFT: f32 = 0.6;
/// Rolling resistance starts with this share at walking pace and is complete at `DRAG_SPEED`.
const DRAG_FLOOR: f32 = 0.35;
const DRAG_SPEED: f32 = 36.0;
/// Acceleration the drag table is written for. Weaker motors get through soft ground more slowly,
/// but they do get through.
const DRAG_MOTOR: f32 = 42.0;
/// Cars do not fall over. One that leans out of the ground is turned back to it from this angle on, in
/// radians: how hard, how much of its spin is taken away, 1/s² and 1/s, and the most of it, rad/s².
const TIPPING: f32 = 0.10;
const UPRIGHT_GAIN: f32 = 130.0;
const UPRIGHT_DAMPING: f32 = 15.0;
const UPRIGHT_MOST: f32 = 70.0;
/// Over the edge of a table that holds from the first to the second speed. A car that creeps over it
/// tips.
const OVER_THE_EDGE: [f32; 2] = [4.0, 14.0];
/// The motor lets go from the first to the second angle by which it lifts the end that goes first.
const REARING: [f32; 2] = [0.12, 0.42];
/// Whoever stays on the throttle with the nose against a wall comes round and drives on along it, the way the
/// stick says or else the shorter one. How hard the wall must push, units/s per tick, and from which angle
/// on it counts as the nose; the shares of the top speed over which the help fades; how fast the car turns,
/// rad/s, how soon, 1/s, and the most of it, rad/s²; and what is left of the tyres' hold and of the motor
/// meanwhile.
const WALL_PUSH: f32 = 0.08;
const WALL_NOSE: f32 = 0.16;
const ROUND_SPEED: [f32; 2] = [0.18, 0.42];
const ROUND_RATE: f32 = 2.1;
const ROUND_GAIN: f32 = 30.0;
const ROUND_MOST: f32 = 90.0;
const ROUND_HOLD: f32 = 0.25;
const ROUND_PUSH: f32 = 0.25;
/// Extra rolling resistance of tyres that are stuck in glue, units/s².
const GLUE_DRAG: f32 = 30.0;
/// Oil on the tyres: what is left of the grip at the front and rear. The rear lets go first.
const OILED_GRIP: [f32; 2] = [0.34, 0.20];
/// A popped tyre: share of its grip that is left, and its rolling resistance.
const FLAT_GRIP: f32 = 0.55;
const FLAT_DRAG: f32 = 20.0;
/// The tight turn: what the handbrake leaves of the rear tyres' hold sideways. On the gas it brakes them
/// this much, units/s², and lets the motor keep this share of its push, so that the car comes round
/// without stopping. Off the gas it locks them.
const TAIL_HOLD: f32 = 0.45;
const TAIL_BRAKE: f32 = 22.0;
const TAIL_PUSH: f32 = 0.5;
/// What a powerslide leaves of the push at the rear: the tyres spin.
const SLIDE_PUSH: f32 = 0.9;
/// Share of the class's glide that is left while the handbrake is on: a turn on the spot costs speed.
const TAIL_GLIDE: f32 = 0.6;
/// The body alone decides how fast it comes round then, fully from the second speed on, units/s.
const STEADY_SPEED: [f32; 2] = [2.0, 8.0];
/// Grip that is left at the front and rear for a moment after rolling over something that rolls
/// itself. Pencils and marbles spin out whoever steers on them.
const SKATING_GRIP: [f32; 2] = [0.62, 0.34];
/// Tracks and the big wheels of a crawler, larger than this, feel this much of it.
const SKATING_HEAVY: f32 = 0.3;
const BIG_WHEEL: f32 = 1.0;
/// Grip that is left to a car on somebody's fork or line: it hangs more than it stands.
const HELD_GRIP: f32 = 0.25;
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
    /// What the springs carry, units/s²: gravity, the weight this car is given and the air that presses
    /// it down.
    pub gravity: f32,
    /// Throttle without electronics is no throttle.
    pub throttle: f32,
    pub handbrake: bool,
    /// Powerslide on tyres: to which side, and how much of it, -1..1.
    pub slide: f32,
    /// Rolled over marbles or pencils a moment ago.
    pub skating: bool,
    /// Hangs on somebody's tool.
    pub held: Option<Hold>,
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

    /// Nobody catches a slide on oil or marbles.
    fn helpless(&self) -> bool {
        self.status.oiled > 0.0 || self.skating && !self.steps_over_toys()
    }

    /// How fast full stick turns the car now, rad/s.
    fn turn_rate(&self) -> f32 {
        // Nor do the hands on the wheel know that it is there: they steer as on a dry floor.
        let hold = if self.helpless() {
            self.stats.grip * self.gravity
        } else {
            self.motion.hold
        };
        assist::turn_rate(
            self.stats.turn,
            self.stats.top_speed,
            self.stats.steer,
            self.spec.wheelbase(),
            hold,
            self.motion.planar(),
        )
    }

    /// Steering angle of a wheel, positive to the left like every rotation around `up`.
    pub fn wheel_angle(&self, stick: f32, index: usize) -> f32 {
        if self.stats.drive != DriveKind::Wheeled {
            return 0.0;
        }
        let share = self.spec.wheels[index].steer;
        -assist::front_wheels(
            self.hand,
            self.stats.steer,
            self.spec.wheelbase(),
            stick,
            if self.handbrake {
                self.stats.tight
            } else {
                self.turn_rate()
            },
            self.handbrake,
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
        let mut across = axle.grip;
        if self.handbrake
            && self.stats.drive == DriveKind::Wheeled
            && self.spec.wheels[index].pos.z > self.spec.center_of_mass.z
        {
            across *= TAIL_HOLD;
        }
        if let Some((_, share)) = self.comes_round() {
            across *= 1.0 - (1.0 - ROUND_HOLD) * share;
        }
        if self.held.is_some() {
            grip *= HELD_GRIP;
        }
        Vec2::new(axle.bite, across) * grip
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

    /// How the car leans out of the ground it stands on: the angles in radians that turn it back around its
    /// own right (x) and rear (y), and whether its weight does so already (1) or pulls it over (-1).
    ///
    /// The ground is a line from what the front wheels touch to what the rear ones touch, and the same
    /// across. When one end or side has nothing under it, the slope under the others counts.
    fn tipping(&self) -> (Vec2, Vec2) {
        // Being helped up a step is not falling over.
        if self.footing.hoist.iter().any(|rise| *rise > 0.0) {
            return default();
        }
        let back = self.rotation.inverse();
        // Front, rear, left and right: how many wheels touch there, and where they do so together.
        let mut ends = [(0.0, Vec3::ZERO); 4];
        let mut face = Vec3::ZERO;
        let mut stands = Vec3::ZERO;
        for (wheel, probe) in self.spec.wheels.iter().zip(&self.footing.probes) {
            let Some(probe) = probe else { continue };
            let at = wheel.pos - self.spec.center_of_mass;
            let touch = back * (probe.point - self.middle);
            for end in [usize::from(at.z > 0.0), 2 + usize::from(at.x > 0.0)] {
                ends[end].0 += 1.0;
                ends[end].1 += touch;
            }
            face += back * probe.face;
            stands += touch;
        }
        let between = |a: usize, b: usize| {
            let ((some_a, a), (some_b, b)) = (ends[a], ends[b]);
            (some_a > 0.0 && some_b > 0.0).then(|| b / some_b - a / some_a)
        };
        let angle = Vec2::new(
            between(1, 0).map_or(face.z.atan2(face.y), |way| way.y.atan2(-way.z)),
            between(2, 3).map_or((-face.x).atan2(face.y), |way| way.y.atan2(way.x)),
        );
        let pull = Vec2::new(-stands.z, stands.x) * angle;
        (angle, Vec2::ONE.copysign(pull))
    }

    /// How fast a car turns that pushes its nose against a wall, rad/s and positive to the left, and how
    /// much of this help it gets, 0..1: none at speed.
    fn comes_round(&self) -> Option<(f32, f32)> {
        let wall = self.footing.wall;
        if self.throttle < 0.3 || wall.length() < WALL_PUSH * self.stats.mass {
            return None;
        }
        let into = wall.normalize();
        let facing = self.forward.dot(into);
        // To the left of the car, as seen from above.
        let shorter = -self.up.cross(self.forward).dot(into);
        let stick = self.input.steer;
        let side = if stick.abs() > 0.3 { -stick } else { shorter };
        let pace = self.motion.planar() / self.stats.top_speed;
        let share = 1.0 - assist::fade(pace, ROUND_SPEED);
        (facing > WALL_NOSE && side.abs() > 0.03 && share > 0.0)
            .then_some((ROUND_RATE * side.signum(), share))
    }

    /// The turn of a car, rad/s², with the help it gets to come away from a wall.
    fn round(&self, turn: f32) -> f32 {
        let Some((rate, share)) = self.comes_round() else {
            return turn;
        };
        let away = ((rate - self.motion.yaw) * ROUND_GAIN).clamp(-ROUND_MOST, ROUND_MOST);
        turn + (away - turn) * share
    }

    /// Going sideways and steering on the gas whips a hovercraft or a car on rollers around: how much of
    /// that the driver asks for, 0..1.
    fn power_turn(&self, state: &VehicleState) -> f32 {
        let gas = self.throttle.max(0.0);
        gas * (state.strafe * state.steer).abs().min(1.0)
    }

    /// What is left of the push of the motor while it lifts the end that goes first off the ground.
    fn rearing(&self) -> f32 {
        let up = -self.tipping().0.x * self.throttle.signum();
        1.0 - assist::fade(up, REARING)
    }

    /// Turns a car that is about to fall over back onto its wheels, as rad/s² around its own axes.
    fn upright(&self) -> Vec3 {
        let (angle, weight) = self.tipping();
        let spin = self.rotation.inverse() * self.spin;
        let edge = assist::fade(self.motion.planar(), OVER_THE_EDGE);
        let turn = |angle: f32, weight: f32, spin: f32| {
            let beyond = angle - angle.clamp(-TIPPING, TIPPING);
            if beyond == 0.0 {
                return 0.0;
            }
            let turn = beyond * UPRIGHT_GAIN - spin * UPRIGHT_DAMPING;
            turn.clamp(-UPRIGHT_MOST, UPRIGHT_MOST) * if weight < 0.0 { edge } else { 1.0 }
        };
        Vec3::new(
            turn(angle.x, weight.x, spin.x),
            0.0,
            turn(angle.y, weight.y, spin.z),
        )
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
        let mut shift = engine::shift_share(self.hand.gearbox, state.shift) * self.rearing();
        if let Some((_, share)) = self.comes_round() {
            shift *= 1.0 - (1.0 - ROUND_PUSH) * share;
        }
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
            if self.slide != 0.0 {
                // Nothing holds the wheels. That is what it takes its power from.
                leg.motor *= if rear { SLIDE_PUSH } else { 1.0 };
            } else if self.handbrake && kind == DriveKind::Wheeled && self.throttle > DEAD_ZONE {
                if rear {
                    leg.motor *= TAIL_PUSH;
                    leg.brake = brake(TAIL_BRAKE);
                }
            } else if self.handbrake && (rear || kind != DriveKind::Wheeled) {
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
        let mut steady = Vec3::ZERO;
        let own = GRAVITY * self.stats.weight;
        let rocket = flying && state.leap.flying;
        if state.boosting && rocket {
            let weight = own * (1.0 - self.hand.air.float) * mass;
            force += self.forward * engine::rocket(self.stats, speed, weight);
            force -= self.velocity.reject_from(self.forward) * jets::AIR_GRIP * mass;
        } else if state.boosting {
            let mut thrust = self.forward * engine::boost(self.stats, speed);
            // On their wheels cars are not rockets: only on track pieces does it carry them up a loop.
            if !self.on_track() {
                thrust.y = thrust.y.min(BOOST_LIFT * GRAVITY * mass);
            }
            force += thrust;
        }
        let share = self.motion.planar() / self.stats.top_speed;
        force += Vec3::NEG_Y * (own - GRAVITY) * mass;
        if flying {
            // A car that jumps on purpose is let go, and so is one that somebody lifts.
            let let_go = state.hop > jets::HOP_FREE
                || state.leap.flying
                || state.flip > 0.0
                || self.held.is_some();
            let stick = if let_go {
                0.0
            } else {
                assist::stick(self.footing.height, self.velocity.y)
            };
            force += Vec3::NEG_Y * (stick - self.hand.air.float) * own * mass;
        } else {
            force -= self.up * (self.gravity - own) * mass;
        }

        if flying {
            let fly = Flight {
                throttle: self.throttle,
                stick: self.input.steer,
                stunt: self.handbrake,
            };
            let landing = self.footing.landing;
            let nose = jets::nose(self.input);
            let turn = if state.leap.roll != 0 {
                jets::roll(state.leap.roll, self.rotation, self.spin)
            } else if rocket && self.input.guide && !self.input.handbrake {
                let brake = (-self.input.throttle).max(0.0);
                let lands = jets::lands(self.footing.height, self.velocity.y, state.boosting);
                if lands && brake == 0.0 {
                    let fly = Flight::default();
                    assist::in_the_air(self.hand, &fly, self.rotation, self.spin, landing)
                } else {
                    let (air, heading) = (&self.hand.air, self.input.heading());
                    let roll = (fly.stick + self.input.strafe).clamp(-1.0, 1.0);
                    jets::track(air, heading, roll, brake, self.rotation, self.spin)
                }
            } else if rocket && (self.input.guide || !fly.stunt && (state.boosting || nose != 0.0))
            {
                // Whoever has let go of the nose keeps the foot on the gas out of habit.
                let level = self.throttle > DEAD_ZONE && !self.input.guide;
                let stick = (fly.stick + self.input.strafe).clamp(-1.0, 1.0);
                jets::fly(&self.hand.air, nose, level, stick, self.rotation, self.spin)
            } else {
                assist::in_the_air(self.hand, &fly, self.rotation, self.spin, landing)
            };
            let local = self.rotation.inverse() * turn;
            torque += self.rotation * (local * turning);
        } else if self.stats.drive == DriveKind::Wheeled {
            torque += self.rotation * (self.upright() * turning);
            let standing = f32::from(self.grounded) / self.spec.wheels.len() as f32;
            if self.helpless() {
                if let Some(turn) = assist::spun(self.motion.yaw) {
                    steady = self.up;
                    torque += self.up * turn * standing * turning.y;
                }
            } else {
                let wanted = if self.slide != 0.0 {
                    let stick = self.input.steer;
                    assist::powerslide(self.hand, self.slide, stick, self.stats.tight, &self.motion)
                } else {
                    assist::wanted_turn(
                        self.hand,
                        state.steer,
                        self.turn_rate(),
                        self.stats.tight,
                        self.handbrake,
                        &self.motion,
                    )
                } + self.flat_pull() * self.motion.speed / self.spec.wheelbase();
                let turn = if self.handbrake {
                    steady = self.up * assist::fade(self.motion.planar(), STEADY_SPEED);
                    assist::come_round(wanted, &self.motion)
                } else {
                    assist::follow(wanted, &self.motion)
                };
                torque += self.up * self.round(turn) * standing * turning.y;
            }
        } else {
            torque += self.rotation * (self.upright() * turning);
            steady = self.up * (state.steer.abs() / PIVOT_FREE).min(1.0);
            let kind = match self.stats.drive {
                DriveKind::Tracked => 0,
                DriveKind::Mecanum => 1,
                _ => 2,
            };
            let gain = PIVOT_GAIN[kind];
            let bend = PIVOT_LEAD[kind] * self.motion.hold / self.motion.planar().max(1.0);
            let speed = self.motion.planar();
            let rate = assist::pivot_rate(self.stats.steer, self.stats.top_speed, speed);
            let whip = self.power_turn(state);
            let mut wanted = -state.steer * rate.min(bend) * (1.0 + POWER_TURN * whip);
            // Sliding on purpose is fine, losing the tail is not.
            let slide = Motion {
                side: self.motion.side - state.strafe * self.strafe_speed(),
                ..self.motion
            }
            .slide();
            let free = PIVOT_SLIDE[kind] + POWER_SLIDE * whip;
            let beyond = slide - slide.clamp(-free, free);
            if self.motion.speed > PIVOT_SPEED {
                wanted -= beyond * PIVOT_CATCH;
            }
            let half = self.spec.wheels[0].pos.x.abs();
            let most = self.motion.hold * mass * half * 1.6 * (1.0 + POWER_TURN * whip);
            let turn = (wanted - self.motion.yaw) * gain * turning.y;
            let turn = turn.clamp(-most, most) / turning.y;
            torque += self.up * self.round(turn) * turning.y;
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
        let held = self.handbrake && self.slide == 0.0;
        let power = state.drive.max(0.0) * if held { TAIL_GLIDE } else { 1.0 };
        Outside {
            force,
            torque,
            gravity: Vec3::NEG_Y * GRAVITY,
            path: self.velocity.reject_from(self.up).normalize_or_zero(),
            glide: self.hand.drift.glide * power,
            steady,
        }
    }
}
