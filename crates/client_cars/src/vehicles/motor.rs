//! Revs and gears as they are heard and seen.
//!
//! The box of the simulation has up to six gears for a top speed that a toy reaches in three seconds,
//! and in a fight it changes several times a second. That suits the push and hurts the ear: a motor
//! that saws through its range three times a second is a wasp. So the sound, the dial and the exhaust
//! share a box of their own, with a few long gears, a heavy crankshaft and a driver who keeps a gear
//! for a moment.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::{Gearbox, Handling};

/// No box has more gears than this.
const GEARS: u8 = 3;
/// Share of the top speed at which the last gear ends, and the length of the first one, counted in
/// steps from one gear to the next.
const LAST_ENDS: f32 = 1.06;
const FIRST: f32 = 1.35;
/// Revs from which on the driver changes up, and under which he changes down.
const UP: f32 = 0.93;
const DOWN: f32 = 0.40;
/// Seconds he keeps a gear, and the revs under which he does not.
const KEPT: f32 = 1.0;
const LUGGING: f32 = 0.18;
/// Seconds a change takes, and what is left of the pull meanwhile.
const CHANGE: f32 = 0.16;
const LIFTED: f32 = 0.3;
/// Whole ranges per second that the crankshaft gains, loses, and swings while a gear goes in. Wheels
/// jump at every crumb, a crankshaft does not.
const GAINS: f32 = 1.6;
const LOSES: f32 = 1.1;
const SWINGS: f32 = 3.2;
/// How far an open throttle lifts the revs above what the wheels say.
const SLIP: f32 = 0.10;
/// Where the simulation and the dial begin to count: the revs of an idling motor.
const IDLE: f32 = 0.18;

/// The motor of a vehicle in a match.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Motor {
    /// 0 = idling, 1 = as fast as it turns.
    pub rev: f32,
    /// How hard it works, 0..1.
    pub load: f32,
    /// From 1.
    pub gear: u8,
    /// Seconds left of a change.
    pub shift: f32,
    /// Seconds in this gear.
    kept: f32,
}

impl Default for Motor {
    fn default() -> Self {
        Self {
            rev: 0.0,
            load: 0.0,
            gear: 1,
            shift: 0.0,
            kept: KEPT,
        }
    }
}

impl Motor {
    /// The revs as [`VehicleState::rpm`] counts them.
    pub fn rpm(&self) -> f32 {
        IDLE + (1.0 - IDLE) * self.rev
    }

    /// One frame later. The driven wheels turn at this share of the top speed.
    fn advance(&mut self, gears: u8, share: f32, load: f32, dt: f32) {
        self.kept += dt;
        self.shift = (self.shift - dt).max(0.0);
        self.gear = self.gear.clamp(1, gears);
        let revs = |gear| share / end(gear, gears);
        let settled = self.kept >= KEPT;
        if settled && self.gear < gears && revs(self.gear) > UP && load > 0.1 {
            self.gear += 1;
            self.kept = 0.0;
            self.shift = CHANGE;
        } else if revs(self.gear) < if settled { DOWN } else { LUGGING } {
            let before = self.gear;
            while self.gear > 1 && revs(self.gear) < DOWN {
                self.gear -= 1;
            }
            if self.gear != before {
                self.kept = 0.0;
                // Nobody hears a gear go in while the car brakes.
                self.shift = if load > LIFTED { CHANGE } else { 0.0 };
            }
        }
        let shifting = self.shift > 0.0;
        self.load = load * if shifting { LIFTED } else { 1.0 };
        let turns = revs(self.gear).min(1.0);
        let wanted = turns + SLIP * self.load * (1.0 - turns);
        let most = if shifting {
            SWINGS
        } else if wanted > self.rev {
            GAINS
        } else {
            LOSES
        };
        self.rev += (wanted - self.rev).clamp(-most * dt, most * dt);
    }
}

/// Share of the top speed at which a gear ends.
fn end(gear: u8, gears: u8) -> f32 {
    let steps = |gear: u8| f32::from(gear) - 1.0 + FIRST;
    LAST_ENDS * steps(gear) / steps(gears)
}

type Driven<'a> = (
    Entity,
    &'a Vehicle,
    &'a VehicleStats,
    &'a VehicleState,
    &'a Wheels,
    &'a LinearVelocity,
    &'a Status,
    Option<&'a mut Motor>,
);

pub fn turn(time: Res<Time>, mut commands: Commands, mut cars: Query<Driven>) {
    for (entity, vehicle, stats, state, wheels, velocity, status, motor) in &mut cars {
        let Some(mut motor) = motor else {
            commands.entity(entity).insert(Motor::default());
            continue;
        };
        let speed = velocity.length();
        // A car driven on another computer sends no motor, so that is guessed from how fast it moves.
        let here = state.rpm > 0.0;
        let load = if here {
            state.load
        } else {
            0.35 + 0.4 * ((speed - 1.2) / 11.0).clamp(0.0, 1.0)
        };
        let spec = vehicle.spec();
        let rim = if here && spec.drive != DriveKind::Hover {
            let each = spec.wheels.iter().zip(&wheels.each);
            each.map(|(spec, wheel)| spec.drive * spec.radius * wheel.spin_speed)
                .sum()
        } else {
            speed.max(state.drive.abs() * stats.top_speed * 0.6)
        };
        let (rim, load) = if status.emp > 0.0 {
            (0.0, 0.0)
        } else {
            (rim, load)
        };
        let gears = match Handling::of(vehicle.shell.class()).gearbox {
            Gearbox::Electric => 1,
            Gearbox::Geared(gears) => gears.min(GEARS),
        };
        let share = rim.abs() / stats.top_speed.max(1.0);
        motor.advance(gears, share, load, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Changes of gear while the wheels follow `share`, a function of the seconds, for a while.
    fn drive(motor: &mut Motor, gears: u8, seconds: f32, share: impl Fn(f32) -> f32) -> u32 {
        let mut changes = 0;
        for step in 0..(seconds / DT) as u32 {
            let before = motor.gear;
            motor.advance(gears, share(step as f32 * DT), 1.0, DT);
            changes += u32::from(motor.gear != before);
        }
        changes
    }

    #[test]
    fn it_climbs_through_all_gears_and_stays_in_the_last() {
        for gears in 1..=GEARS {
            let mut motor = Motor::default();
            let up = drive(&mut motor, gears, 4.0, |t| (t / 3.0).min(1.0));
            assert_eq!((motor.gear, up), (gears, u32::from(gears) - 1));
            assert!(motor.rev > 0.85 && motor.rev <= 1.0, "{motor:?}");
            assert_eq!(drive(&mut motor, gears, 3.0, |_| 1.0), 0);
        }
    }

    #[test]
    fn a_nervous_foot_does_not_make_it_hunt() {
        let mut motor = Motor::default();
        // The wheels jump between a third and two thirds of the top speed twice a second.
        let changes = drive(&mut motor, 3, 10.0, |t| 0.5 + 0.17 * (t * 12.5).sin());
        assert!(changes <= 4, "{changes} changes in ten seconds");
    }

    #[test]
    fn the_crankshaft_is_heavy() {
        let mut motor = Motor::default();
        drive(&mut motor, 1, 2.0, |_| 1.0);
        let fast = motor.rev;
        drive(&mut motor, 1, 0.2, |_| 0.0);
        assert!(motor.rev > fast - 0.25 && motor.rev < fast, "{motor:?}");
        drive(&mut motor, 1, 1.5, |_| 0.0);
        assert!(motor.rev < 0.15, "{motor:?}");
    }

    #[test]
    fn a_car_that_hits_a_wall_starts_in_first() {
        let mut motor = Motor::default();
        drive(&mut motor, 3, 4.0, |_| 1.0);
        assert_eq!(motor.gear, 3);
        drive(&mut motor, 3, 0.1, |_| 0.0);
        assert_eq!(motor.gear, 1);
    }
}
