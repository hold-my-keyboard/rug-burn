//! What a build can do on the road: how fast, how tight, how steep. The formulas are those of the
//! wheels themselves, boiled down to a few numbers and kept a little on the safe side. They are used
//! for choosing ways and for braking in time.

use core_sim::prelude::*;
use core_sim::vehicle::{Handling, pivot_rate, turn_rate};

/// Share of the hold that is counted on in corners, on tracks and rollers and on an air cushion.
/// Weight moving to the outer wheels and bumps in the road cost the rest. Steered wheels keep their
/// own reserve, see [`turn_rate`].
const PIVOT_TRUST: f32 = 0.80;
const GLIDE_TRUST: f32 = 0.60;
/// A bend is driven at the speed at which the tightest circle has this share of its radius. The rest
/// of the steering is there to correct with.
const BEND_SHARE: f32 = 0.90;
/// Share of the brakes that is counted on.
const BRAKE_TRUST: f32 = 0.70;
/// Hold of an air cushion across and along its way, compared to the table of its class.
const CUSHION: [f32; 2] = [1.25, 1.4];
/// Pull that has to be left over to count as getting up a slope, units/s².
const SPARE_PULL: f32 = 2.5;
/// How the wheels feel soft ground: this share of the drag at a crawl, all of it at this speed, for
/// a motor of this strength.
const DRAG_AT_REST: f32 = 0.35;
const DRAG_SPEED: f32 = 36.0;
const DRAG_MOTOR: f32 = 42.0;
/// The extra push of a torque motor is gone at this share of the top speed.
const STALL: f32 = 0.45;

#[derive(Clone, Copy, Debug)]
pub struct Mobility {
    pub shell: Shell,
    pub class: VehicleClass,
    /// How this build moves: any shell can be put on tracks.
    pub drive: DriveKind,
    pub tires: Drivetrain,
    pub width: f32,
    pub length: f32,
    pub mass: f32,
    pub top_speed: f32,
    pub acceleration: f32,
    pub boost_seconds: f32,
    /// How long the steering takes to follow the stick, seconds.
    pub steer_lag: f32,
    /// The ground all answers are about, see [`Mobility::on`].
    pub ground: GroundSurface,
    torque_fall: f32,
    stall_push: f32,
    boost_thrust: f32,
    boost_top: f32,
    brakes: f32,
    /// Sideways hold, push of the driven wheels, and stop of all wheels on dry floorboards,
    /// units/s².
    hold: f32,
    traction: f32,
    stop: f32,
    /// How far the wheels are helped up a step.
    climb: f32,
    /// What it weighs on the ground and what pulls it down in the air, units/s², and how much harder
    /// it sits on the ground at top speed, in g.
    gravity: f32,
    fall: f32,
    downforce: f32,
    /// How long the car is for its steering.
    wheelbase: f32,
    /// Steering lock, or pivot speed for shells that turn without steering.
    steer: f32,
    /// How fast it turns on wheels at full stick, rolling slowly and at top speed, radians/s.
    turn: [f32; 2],
}

impl Mobility {
    pub fn of(shell: Shell, tires: Drivetrain, stats: &VehicleStats) -> Self {
        let spec = shell.spec();
        let hand = Handling::of(spec.class);
        let hovers = stats.drive == DriveKind::Hover;
        let count = spec.wheels.len().max(1) as f32;
        let (mut hold, mut traction, mut stop) = (0.0, 0.0, 0.0);
        for wheel in spec.wheels {
            let axle = hand.axle(wheel.pos.z > spec.center_of_mass.z);
            let [grip, bite] = if hovers {
                CUSHION
            } else {
                [axle.grip, axle.bite]
            };
            hold += grip / count;
            stop += bite / count;
            if wheel.drive > 0.0 || hovers {
                traction += bite / count;
            }
        }
        let gravity = GRAVITY * stats.weight;
        let peak = stats.grip * gravity;
        Self {
            shell,
            class: spec.class,
            drive: stats.drive,
            tires,
            width: spec.size.x,
            length: spec.size.z,
            mass: stats.mass,
            top_speed: stats.top_speed,
            acceleration: stats.acceleration,
            boost_seconds: stats.boost_seconds,
            steer_lag: 1.0 / (hand.steer_rate[0] * stats.quick).max(0.5),
            ground: GroundSurface::Hardwood,
            torque_fall: stats.torque_fall,
            stall_push: stats.stall_push,
            boost_thrust: stats.boost_thrust,
            boost_top: stats.boost_top,
            brakes: stats.braking,
            hold: hold * peak,
            traction: traction * peak,
            stop: stop * peak,
            climb: stats.climb,
            gravity,
            fall: gravity * (1.0 - hand.air.float),
            downforce: hand.downforce,
            wheelbase: spec.wheelbase(),
            steer: stats.steer.max(0.05),
            turn: stats.turn,
        }
    }

    /// The same car on another ground.
    pub fn on(&self, ground: GroundSurface) -> Self {
        Self { ground, ..*self }
    }

    fn contact(&self) -> core_sim::surface::TireContact {
        self.ground.contact(self.tires)
    }

    /// How fast it turns at full stick, radians/s. The same rule as in the car itself.
    fn turning(&self, speed: f32) -> f32 {
        let share = (speed / self.top_speed).min(1.2);
        let hold = self.hold * self.contact().grip * (1.0 + self.downforce * share * share);
        if self.drive == DriveKind::Wheeled {
            return turn_rate(
                self.turn,
                self.top_speed,
                self.steer,
                self.wheelbase,
                hold,
                speed,
            );
        }
        let trust = if self.drive == DriveKind::Hover {
            GLIDE_TRUST
        } else {
            PIVOT_TRUST
        };
        pivot_rate(self.steer, self.top_speed, speed).min(trust * hold / speed.max(1.0))
    }

    /// Highest edge the wheels climb without being stopped.
    pub fn step(&self) -> f32 {
        let wheels = self.shell.spec().wheels;
        // What a wheel rolls over by itself, plus the help it gets, a little less than promised.
        let rolls = wheels
            .iter()
            .map(|w| (w.pos.y - w.radius * 0.65 + w.travel * 0.6).max(0.2))
            .fold(f32::INFINITY, f32::min);
        rolls.min(1.5) + self.climb * 0.8
    }

    /// How hard it falls, units/s².
    pub fn fall(&self) -> f32 {
        self.fall
    }

    /// Acceleration on full throttle in units/s². `slope` is its sine, up is positive.
    pub fn pull(&self, speed: f32, slope: f32) -> f32 {
        let contact = self.contact();
        let share = (speed / self.top_speed).clamp(0.0, 1.0);
        let torque = 1.0 + (self.stall_push - 1.0) * (1.0 - share / STALL).max(0.0);
        let motor = self.acceleration * torque * (1.0 - share).powf(self.torque_fall);
        // The driven wheels push no harder than they grip.
        let flat = (1.0 - slope * slope).max(0.0).sqrt();
        let push = motor.min(self.traction * contact.grip * flat);
        push - self.resistance(speed) - self.gravity * slope
    }

    /// Rolling resistance of the ground, units/s².
    fn resistance(&self, speed: f32) -> f32 {
        let pace = (speed / DRAG_SPEED).min(1.5);
        let motor = (self.acceleration / DRAG_MOTOR).clamp(0.45, 1.5);
        self.contact().drag * (DRAG_AT_REST + (1.0 - DRAG_AT_REST) * pace) * motor
    }

    /// Whether it can climb this steep a road at all, from a standstill.
    pub fn climbs(&self, slope: f32) -> bool {
        self.pull(4.0, slope) > SPARE_PULL
    }

    /// Speed it can hold on a slope.
    pub fn cruise(&self, slope: f32) -> f32 {
        let (mut low, mut high) = (0.0, self.top_speed);
        for _ in 0..8 {
            let middle = (low + high) * 0.5;
            if self.pull(middle, slope) > 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        low.max(3.0)
    }

    /// Radius of the tightest circle at this speed: the one at full stick.
    pub fn turn_radius(&self, speed: f32) -> f32 {
        let speed = speed.abs().max(1.0);
        speed / self.turning(speed).max(0.01)
    }

    /// Fastest speed that still follows a bend of this radius. 0 if it is too tight at any speed.
    pub fn bend_speed(&self, radius: f32) -> f32 {
        let tightest = radius * BEND_SHARE;
        if self.turn_radius(self.top_speed) <= tightest {
            return self.top_speed;
        }
        if self.turn_radius(0.0) > tightest {
            return 0.0;
        }
        // The circle only gets wider with speed.
        let (mut low, mut high) = (0.0, self.top_speed);
        for _ in 0..10 {
            let middle = (low + high) * 0.5;
            if self.turn_radius(middle) <= tightest {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    }

    /// Speed after flooring it for `distance`, starting at `speed`. `boost` is the tank, 0..1.
    pub fn sprint(&self, speed: f32, distance: f32, slope: f32, boost: f32) -> f32 {
        const STEPS: usize = 12;
        let step = distance.max(0.0) / STEPS as f32;
        let mut v = speed.max(0.0);
        let mut tank = boost * self.boost_seconds;
        for _ in 0..STEPS {
            let mut push = self.pull(v, slope);
            if tank > 0.0 && v < self.top_speed * self.boost_top {
                push += self.boost_thrust;
            }
            v = (v * v + 2.0 * push * step).max(4.0).sqrt();
            tank -= step / v.max(5.0);
        }
        v
    }

    pub fn usable_braking(&self) -> f32 {
        // Tyres cannot stop harder than they grip.
        self.brakes.min(self.stop * self.contact().grip * 0.9) * BRAKE_TRUST
    }

    /// Seconds to drive a road, or nothing if this build cannot.
    pub fn seconds(&self, road: &super::Road) -> Option<f32> {
        // Boosters throw a car down the track at about this speed.
        const BOOSTED: f32 = 60.0;
        let link = NavLink {
            from: road.from,
            to: road.to,
            kind: road.kind,
            width: road.width,
        };
        if !link.passable(self.class, self.width) {
            return None;
        }
        // Tight ways are taken carefully.
        let margin = road.width - self.width;
        let care = (margin / 7.0).clamp(0.35, 1.0);
        let slope = road.slope();
        let here = self.on(road.surface);
        Some(match road.kind {
            LinkKind::Drive | LinkKind::Ramp => {
                if slope > 0.2 && !here.climbs(slope) {
                    // Only momentum gets it up; good for short ramps.
                    let entry = self.cruise(0.0);
                    let lost = -2.0 * here.pull(entry * 0.5, slope) * road.length;
                    if entry * entry < lost * 1.3 {
                        return None;
                    }
                }
                road.length / (here.cruise(slope) * 0.8 * care).max(3.0)
            }
            LinkKind::Jump { min_speed } => {
                let speed = self.sprint(0.0, road.run_up, 0.0, 0.0);
                let boosted = self.sprint(0.0, road.run_up, 0.0, 1.0);
                if boosted < min_speed * 1.05 {
                    return None;
                }
                let trouble = if speed < min_speed * 1.1 { 1.5 } else { 0.0 };
                road.length / min_speed.max(15.0) + 0.6 + trouble
            }
            LinkKind::Drop => {
                let fall = (-road.rise).max(0.0);
                // A long fall hurts heavy cars and everybody loses the way for a moment.
                let ache = (fall / 45.0) * (self.mass / 90.0).clamp(0.6, 2.0);
                // Nothing in the room is quicker than a booster, or the search would guess wrong.
                ((2.0 * fall / self.fall).sqrt() + 0.4 + ache).max(road.length / BOOSTED)
            }
            LinkKind::Boost => road.length / BOOSTED + 0.2,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Road;
    use super::*;

    fn mobility(shell: Shell) -> Mobility {
        let build = Loadout::stock(shell);
        Mobility::of(shell, build.drivetrain, &VehicleStats::from_loadout(&build))
    }

    fn road(kind: LinkKind, width: f32, length: f32, rise: f32) -> Road {
        Road {
            from: 0,
            to: 1,
            kind,
            width,
            length,
            rise,
            run_up: 100.0,
            surface: GroundSurface::Hardwood,
        }
    }

    #[test]
    fn slower_means_tighter() {
        for shell in Shell::ALL {
            let m = mobility(shell);
            assert!(m.turn_radius(20.0) <= m.turn_radius(m.top_speed));
            let slow = m.bend_speed(12.0);
            let fast = m.bend_speed(60.0);
            assert!(slow <= fast, "{shell:?}: {slow} {fast}");
            assert!(m.turn_radius(fast) <= 60.5);
        }
    }

    #[test]
    fn a_bend_leaves_some_steering_to_correct_with() {
        for shell in Shell::ALL {
            let m = mobility(shell);
            for radius in [20.0, 35.0] {
                let speed = m.bend_speed(radius);
                assert!(speed > 12.0, "{shell:?} creeps around {radius}: {speed}");
                let used = m.turn_radius(speed) / radius;
                assert!(used < 0.92, "{shell:?} runs wide in {radius}: {used}");
                let flat_out = speed > m.top_speed - 0.5;
                assert!(flat_out || used > 0.85, "{shell:?} dawdles: {used}");
            }
        }
        // Too tight for a long truck at any speed.
        assert_eq!(mobility(Shell::Longhaul).bend_speed(5.0), 0.0);
    }

    #[test]
    fn classes_take_different_ways() {
        // Far enough to need the boost.
        let jump = road(LinkKind::Jump { min_speed: 70.0 }, 14.0, 60.0, -5.0);
        assert!(mobility(Shell::Zipline).seconds(&jump).is_some());
        assert!(mobility(Shell::Bulwark).seconds(&jump).is_none());
        assert!(mobility(Shell::Longhaul).seconds(&jump).is_none());

        let gap = road(LinkKind::Drive, 4.8, 30.0, 0.0);
        assert!(mobility(Shell::Dustmite).seconds(&gap).is_some());
        assert!(mobility(Shell::Bulwark).seconds(&gap).is_none());

        // Everybody gets up a 25 degree ramp, light cars much quicker.
        let ramp = road(LinkKind::Ramp, 14.0, 40.0, 16.9);
        for shell in Shell::ALL {
            assert!(mobility(shell).seconds(&ramp).is_some(), "{shell:?}");
        }
        let light = mobility(Shell::Zipline).seconds(&ramp).unwrap();
        let heavy = mobility(Shell::Bulwark).seconds(&ramp).unwrap();
        assert!(heavy > light * 2.0);
    }

    #[test]
    fn slicks_avoid_the_rug_more_than_knobbies() {
        let mut rug = road(LinkKind::Drive, 40.0, 100.0, 0.0);
        rug.surface = GroundSurface::Carpet;
        let floor = road(LinkKind::Drive, 40.0, 100.0, 0.0);
        let price = |shell| {
            let m = mobility(shell);
            m.seconds(&rug).unwrap() / m.seconds(&floor).unwrap()
        };
        assert!(price(Shell::Brickhouse) > price(Shell::BigGulch));
    }

    #[test]
    fn the_quilt_is_steep_for_weak_wheels() {
        // 30 degrees of bedding. Whoever is said to get up there has to pull its own weight and the
        // drag, with the wheels that are driven.
        for shell in Shell::ALL {
            let quilt = mobility(shell).on(GroundSurface::Fabric);
            let floor = mobility(shell);
            // Knobbies and treads are at home there; smooth tyres are not.
            if floor.tires == Drivetrain::Slick {
                assert!(quilt.pull(4.0, 0.5) < floor.pull(4.0, 0.5), "{shell:?}");
            }
            assert!(quilt.cruise(0.5) < floor.cruise(0.0), "{shell:?}");
            assert!(floor.climbs(0.42), "{shell:?} has to manage 25 degrees");
            assert!(!quilt.climbs(0.98), "{shell:?} is no lizard");
        }
    }

    #[test]
    fn grip_decides_how_fast_a_bend_is_taken() {
        for shell in Shell::ALL {
            let floor = mobility(shell);
            let oil = floor.on(GroundSurface::Oil);
            assert!(oil.bend_speed(40.0) <= floor.bend_speed(40.0), "{shell:?}");
            assert!(oil.usable_braking() <= floor.usable_braking(), "{shell:?}");
        }
    }

    #[test]
    fn boost_helps_a_sprint() {
        let m = mobility(Shell::Dustmite);
        assert!(m.sprint(0.0, 30.0, 0.0, 1.0) > m.sprint(0.0, 30.0, 0.0, 0.0) + 5.0);
        assert!(m.sprint(0.0, 30.0, 0.4, 0.0) < m.sprint(0.0, 30.0, 0.0, 0.0));
    }
}
