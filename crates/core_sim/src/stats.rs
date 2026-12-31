//! Turns a [`Loadout`] into the numbers the simulation drives with.
//!
//! Every part trades something away: there is no build that is best at everything.

use crate::combat::PLOW_RAM;
use crate::loadout::{Drivetrain, Loadout, PowerCore, PrimaryWeapon, SecondaryWeapon};
use crate::shells::{ArmorSpec, DriveKind, Shell};
use crate::vehicle::Handling;
use bevy::prelude::*;

/// Friction of an average tyre on hardwood. Toy tyres are soft and toy cars are light for their
/// size: they could corner at almost three times their weight. The steering asks for a good deal less
/// (see [`turn_rate`](crate::vehicle::turn_rate)), so a car only slides when its driver wants it to.
const BASE_GRIP: f32 = 2.8;

/// Final, derived numbers of one build. Recomputed from the loadout, never saved or sent.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct VehicleStats {
    /// How this build moves: the shell's way, or on tracks when track pods are fitted.
    pub drive: DriveKind,
    pub mass: f32,
    /// units/s on hardwood without boost.
    pub top_speed: f32,
    /// units/s² at a standstill: the motor push over this build's mass.
    pub acceleration: f32,
    /// units/s² of braking.
    pub braking: f32,
    /// Motor push at a standstill in mass x units/s². Fitting heavier parts lowers the acceleration,
    /// not this.
    pub drive_force: f32,
    /// Exponent of the fade towards the top speed: lower keeps the push up for longer.
    pub torque_fall: f32,
    /// Push multiplier at a standstill that fades out by 45 % of the top speed (1 = none).
    pub stall_push: f32,
    /// Seconds the motor needs to follow the throttle.
    pub throttle_lag: f32,
    /// Top speed multiplier while boosting.
    pub boost_top: f32,
    /// Peak tyre friction coefficient before the surface multiplier.
    pub grip: f32,
    /// Steering lock in radians, or pivot speed in radians/s for tracked, roller and hover builds.
    pub steer: f32,
    /// How fast a wheeled build turns at full stick in radians/s, rolling slowly and at top speed, as
    /// long as its tyres and its steering lock allow it.
    pub turn: [f32; 2],
    /// The same with the handbrake on.
    pub tight: f32,
    /// How quickly the steering follows the stick: a multiplier on the class.
    pub quick: f32,
    /// How heavy the car feels: a multiplier on the gravity it alone is under.
    pub weight: f32,
    /// How much crashes, shots and blasts throw it around: a multiplier.
    pub bounce: f32,
    /// How far the wheels are helped up a step, in units on top of what they roll over by themselves.
    pub climb: f32,
    pub hit_points: f32,
    pub armor: ArmorSpec,

    /// Boost thrust in units/s².
    pub boost_thrust: f32,
    /// Push of the boost in flight, in weights of the car. See [`Air::rocket`](crate::vehicle::Air).
    pub rocket: f32,
    /// Seconds of boost in a full tank.
    pub boost_seconds: f32,
    /// Seconds to refill the tank from empty.
    pub boost_refill: f32,

    /// Heat added per second at full throttle, as a share of the overheat limit.
    pub engine_heat: f32,
    /// Share of the overheat limit shed per second.
    pub cooling: f32,

    /// Outgoing ram and crush damage multiplier.
    pub ram_power: f32,
    /// Incoming ram and crush damage multiplier.
    pub ram_resist: f32,
    /// Main weapon cooldown multiplier (lower fires faster).
    pub fire_interval: f32,
    /// Turret speed in radians/s.
    pub turret_speed: f32,
}

/// Pivot speed in radians/s of a weightless shell on track pods, and what each gram takes off.
const PIVOT_SPEED: f32 = 2.6;
const PIVOT_WEIGHT: f32 = 0.004;

/// Grams of parts: heavier shells carry heavier versions of the same item.
fn part_scale(shell: Shell) -> f32 {
    0.55 + shell.spec().mass / 260.0
}

/// Mass of the recommended build. The shell table's acceleration is quoted for it.
fn stock_mass(shell: Shell) -> f32 {
    shell.spec().mass + Loadout::stock(shell).used().weight * part_scale(shell)
}

impl VehicleStats {
    pub fn from_loadout(loadout: &Loadout) -> Self {
        let spec = loadout.shell.spec();
        let used = loadout.used();
        let limit = loadout.limit();

        let mass = spec.mass + used.weight * part_scale(loadout.shell);
        let handling = Handling::of(spec.class);

        let mut stats = Self {
            drive: spec.drive,
            mass,
            top_speed: spec.top_speed,
            acceleration: spec.acceleration,
            braking: handling.brake,
            drive_force: spec.acceleration * stock_mass(loadout.shell),
            torque_fall: 0.42,
            stall_push: 1.0,
            throttle_lag: 0.06,
            boost_top: 1.5,
            grip: BASE_GRIP * spec.grip,
            steer: spec.steer_degrees.to_radians(),
            turn: handling.turn,
            tight: handling.drift.tight,
            quick: 1.0,
            weight: 1.0,
            bounce: 1.0,
            climb: handling.climb,
            hit_points: spec.hit_points,
            armor: spec.armor,
            boost_thrust: spec.acceleration * 1.1 + 16.0,
            rocket: handling.air.rocket,
            boost_seconds: 5.0,
            boost_refill: 6.0,
            engine_heat: 0.035,
            // Running close to the heat limit leaves little cooling to spare.
            cooling: 0.16 + 0.10 * (1.0 - used.heat / limit.heat),
            ram_power: 1.0,
            ram_resist: 1.0,
            fire_interval: 1.0,
            turret_speed: spec.turret_speed.to_radians(),
        };

        match loadout.drivetrain {
            Drivetrain::Slick => stats.top_speed *= 1.03,
            Drivetrain::Knobby => {
                stats.top_speed *= 0.93;
                stats.climb *= 1.35;
            }
            Drivetrain::Treads => {
                // The shells that come with tracks are already specified as tracked.
                if spec.drive != DriveKind::Tracked {
                    stats.drive = DriveKind::Tracked;
                    stats.steer = PIVOT_SPEED - PIVOT_WEIGHT * mass;
                    stats.top_speed *= 0.76;
                    stats.drive_force *= 0.9;
                    stats.climb *= 1.6;
                    stats.ram_resist *= 0.88;
                }
            }
            Drivetrain::HoverPads => {}
        }

        match loadout.core {
            PowerCore::HighRevBrushless => {
                // Instant torque that keeps pulling towards the top.
                stats.drive_force *= 1.16;
                stats.top_speed *= 1.02;
                stats.engine_heat *= 1.9;
                stats.torque_fall = 0.36;
                stats.throttle_lag = 0.03;
            }
            PowerCore::TwinMotorTorque => {
                // Lazy to spin up, then shoves anything: a third more push than the brushless from a
                // standstill, which is where glue, steep ramps and other cars keep it.
                stats.drive_force *= 0.96;
                stats.stall_push = 1.65;
                stats.torque_fall = 0.60;
                stats.throttle_lag = 0.28;
                stats.ram_power *= 1.22;
                stats.engine_heat *= 0.8;
            }
            PowerCore::NitroCapacitor => {
                stats.drive_force *= 0.95;
                stats.top_speed *= 0.97;
                stats.boost_thrust *= 1.55;
                stats.boost_seconds *= 1.25;
                stats.boost_top = 1.65;
                stats.engine_heat *= 1.15;
            }
        }

        if loadout.secondary == SecondaryWeapon::RamPlow {
            stats.ram_power *= PLOW_RAM;
            stats.armor.front *= 0.72;
            stats.top_speed *= 0.97;
        }
        if loadout.primary == PrimaryWeapon::Mortar {
            stats.turret_speed *= 0.85;
        }

        // Spare battery power recharges boost and spins weapons a little faster.
        let spare = ((limit.power - used.power) / limit.power).clamp(0.0, 0.6);
        stats.boost_refill *= 1.0 - 0.5 * spare;
        stats.fire_interval *= 1.0 - 0.18 * spare;
        // A heavier build with the same motor is slower to get going.
        stats.acceleration = stats.drive_force / stats.mass;
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    fn stats(change: impl Fn(&mut Loadout)) -> VehicleStats {
        let mut loadout = Loadout::stock(Shell::Brickhouse);
        change(&mut loadout);
        VehicleStats::from_loadout(&loadout)
    }

    #[test]
    fn every_upgrade_costs_something() {
        let slick = stats(|l| l.drivetrain = Drivetrain::Slick);
        let knobby = stats(|l| l.drivetrain = Drivetrain::Knobby);
        let treads = stats(|l| l.drivetrain = Drivetrain::Treads);
        assert!(slick.top_speed > knobby.top_speed && knobby.top_speed > treads.top_speed);
        assert!(treads.mass > slick.mass && treads.ram_resist < slick.ram_resist);

        let brushless = stats(|l| l.core = PowerCore::HighRevBrushless);
        let twin = stats(|l| l.core = PowerCore::TwinMotorTorque);
        let nitro = stats(|l| l.core = PowerCore::NitroCapacitor);
        assert!(brushless.acceleration > nitro.acceleration);
        assert!(brushless.top_speed > twin.top_speed && brushless.throttle_lag < twin.throttle_lag);

        assert!(brushless.engine_heat > twin.engine_heat);
        assert!(twin.ram_power > brushless.ram_power && twin.mass > nitro.mass);
        assert!(nitro.boost_thrust > brushless.boost_thrust);

        let plow = stats(|l| l.secondary = SecondaryWeapon::RamPlow);
        assert!(plow.ram_power > slick.ram_power && plow.mass > slick.mass);
    }

    #[test]
    fn the_speed_ladder_matches_the_classes() {
        let top = |s: Shell| VehicleStats::from_loadout(&Loadout::stock(s)).top_speed;
        assert!(top(Shell::Nightshift) > top(Shell::BigGulch));
        assert!(top(Shell::Dustmite) > top(Shell::BigGulch));
        assert!(top(Shell::Longhaul) > top(Shell::Thimble));
        assert!(
            Shell::ALL
                .into_iter()
                .all(|s| top(s) >= top(Shell::Bulwark))
        );
    }
}
