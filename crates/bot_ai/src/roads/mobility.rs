//! What a build can do on the road: how fast, how tight, how steep. The formulas are those of the
//! wheels themselves, boiled down to a few numbers and kept a little on the safe side. They are used
//! for choosing ways and for braking in time.

use core_sim::prelude::*;
use core_sim::vehicle::Handling;

/// Share of the hold that is counted on in corners, on wheels and on an air cushion. Weight moving
/// to the outer wheels and bumps in the road cost the rest. Measured with the example
/// `driving_table` of `core_sim`.
const CORNER_TRUST: f32 = 0.74;
const GLIDE_TRUST: f32 = 0.58;
/// The same for the brakes.
const BRAKE_TRUST: f32 = 0.70;
/// Hold of an air cushion across and along its way, compared to the table of its class.
const CUSHION: [f32; 2] = [1.25, 1.4];
/// Pull that has to be left over to count as getting up a slope, units/s².
const SPARE_PULL: f32 = 3.0;
/// How the wheels feel soft ground: this share of the drag at a crawl, all of it at this speed, for
/// a motor of this strength.
const DRAG_AT_REST: f32 = 0.35;
const DRAG_SPEED: f32 = 60.0;
const DRAG_MOTOR: f32 = 60.0;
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
    /// Distance between front and rear axle.
    wheelbase: f32,
    /// Steering lock, or pivot speed for shells that turn without steering.
    steer: f32,
}

impl Mobility {
    pub fn of(shell: Shell, tires: Drivetrain, stats: &VehicleStats) -> Self {
        let spec = shell.spec();
        let front = spec.wheels.iter().map(|w| w.pos.z).fold(0.0, f32::min);
        let rear = spec.wheels.iter().map(|w| w.pos.z).fold(0.0, f32::max);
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
        let peak = stats.grip * GRAVITY;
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
            wheelbase: (rear - front).max(1.0),
            steer: stats.steer.max(0.05),
        }
    }

    /// The same car on another ground.
    pub fn on(&self, ground: GroundSurface) -> Self {
        Self { ground, ..*self }
    }

    fn contact(&self) -> core_sim::surface::TireContact {
        self.ground.contact(self.tires)
    }

    /// Sideways hold that can be relied on here, units/s².
    fn corner_hold(&self) -> f32 {
        let trust = if self.drive == DriveKind::Hover {
            GLIDE_TRUST
        } else {
            CORNER_TRUST
        };
        self.hold * self.contact().grip * trust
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

    /// Acceleration on full throttle in units/s². `slope` is its sine, up is positive.
    pub fn pull(&self, speed: f32, slope: f32) -> f32 {
        let contact = self.contact();
        let share = (speed / self.top_speed).clamp(0.0, 1.0);
        let torque = 1.0 + (self.stall_push - 1.0) * (1.0 - share / STALL).max(0.0);
        let motor = self.acceleration * torque * (1.0 - share).powf(self.torque_fall);
        // The driven wheels push no harder than they grip.
        let flat = (1.0 - slope * slope).max(0.0).sqrt();
        let push = motor.min(self.traction * contact.grip * flat);
        push - self.resistance(speed) - GRAVITY * slope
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

    /// Radius of the tightest circle at this speed.
    pub fn turn_radius(&self, speed: f32) -> f32 {
        let speed = speed.abs();
        let slide = speed * speed / self.corner_hold().max(1.0);
        match self.drive {
            DriveKind::Wheeled => (self.wheelbase / self.steer.tan()).max(slide),
            // Turning in place, the circle is as wide as the speed makes it.
            _ => (speed / self.steer).max(slide),
        }
    }

    /// Fastest speed that still follows a bend of this radius. 0 if it is too tight at any speed.
    pub fn bend_speed(&self, radius: f32) -> f32 {
        let by_steering = match self.drive {
            DriveKind::Wheeled if radius < self.wheelbase / self.steer.tan() => 0.0,
            DriveKind::Wheeled => f32::INFINITY,
            _ => radius * self.steer,
        };
        (radius.max(0.0) * self.corner_hold())
            .sqrt()
            .min(by_steering)
            .min(self.top_speed)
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
        const BOOSTED: f32 = 95.0;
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
                road.length / min_speed.max(20.0) + 0.6 + trouble
            }
            LinkKind::Drop => {
                let fall = (-road.rise).max(0.0);
                // A long fall hurts heavy cars and everybody loses the way for a moment.
                let ache = (fall / 45.0) * (self.mass / 90.0).clamp(0.6, 2.0);
                // Nothing in the room is quicker than a booster, or the search would guess wrong.
                ((2.0 * fall / GRAVITY).sqrt() + 0.4 + ache).max(road.length / BOOSTED)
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
    fn classes_take_different_ways() {
        let jump = road(LinkKind::Jump { min_speed: 64.0 }, 14.0, 60.0, -5.0);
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
