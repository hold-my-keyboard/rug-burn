//! The motor: how hard it pushes at a speed, how it shifts, how the revs look from outside.

use super::handling::Gearbox;
use crate::stats::VehicleStats;
use crate::units::TICK;
use bevy::math::ops;

/// Reverse is slower and weaker than forward.
pub const REVERSE_SPEED: f32 = 0.55;
const REVERSE_PUSH: f32 = 0.65;
/// Revs at standstill.
const IDLE: f32 = 0.18;
/// Seconds a gear change takes, and what is left of the push meanwhile: in a sporty box, and in the
/// heavy ones, which must not lose their way on a ramp.
const SHIFT_TIME: f32 = 0.13;
const SHIFT_PUSH: [f32; 2] = [0.35, 0.85];
const SPORTY: u8 = 5;
/// Revs from which the box changes up, and under which it changes down.
const UPSHIFT: f32 = 0.95;
const DOWNSHIFT: f32 = 0.50;
/// Share of the top speed at which the first gear of a box ends.
const FIRST_GEAR: f32 = 0.24;
/// Share of the top speed over which the extra push of a torque motor fades out.
const STALL_SPEED: f32 = 0.45;
/// How fast the revs follow, per tick.
const REV_FOLLOW: f32 = 0.24;

/// Push along the nose in force units for a throttle in -1..1 at `speed` along the nose.
pub fn push(stats: &VehicleStats, speed: f32, throttle: f32) -> f32 {
    let (along, top, strength) = if throttle >= 0.0 {
        (speed, stats.top_speed, 1.0)
    } else {
        (-speed, stats.top_speed * REVERSE_SPEED, REVERSE_PUSH)
    };
    let left = (1.0 - along / top).clamp(0.0, 1.0);
    let stall = (1.0 - along / (STALL_SPEED * stats.top_speed)).clamp(0.0, 1.0);
    let torque = 1.0 + (stats.stall_push - 1.0) * stall;
    stats.drive_force * torque * ops::powf(left, stats.torque_fall) * throttle * strength
}

/// Thrust of the boost along the nose in force units. Works in the air too.
pub fn boost(stats: &VehicleStats, speed: f32) -> f32 {
    let left = (1.0 - speed / (stats.top_speed * stats.boost_top)).clamp(0.0, 1.0);
    // Full thrust until close to the boosted top speed.
    stats.boost_thrust * stats.mass * (left * 4.0).min(1.0)
}

/// Thrust of the boost along the nose of a car in flight, in force units. `weight` is what pulls it
/// down there.
pub fn rocket(stats: &VehicleStats, speed: f32, weight: f32) -> f32 {
    let left = (1.0 - speed / (stats.top_speed * stats.boost_top)).clamp(0.0, 1.0);
    stats.rocket * weight * (left * 4.0).min(1.0)
}

/// What is left of the push while the box changes gear.
pub fn shift_share(gearbox: Gearbox, shift: f32) -> f32 {
    if shift <= 0.0 {
        1.0
    } else {
        SHIFT_PUSH[usize::from(gearbox != Gearbox::Geared(SPORTY))]
    }
}

/// Speed at which a gear (1 = first) ends, as a share of the top speed.
fn redline(gear: u8, gears: u8) -> f32 {
    let step = f32::from(gear.saturating_sub(1)) / f32::from(gears.max(2) - 1);
    FIRST_GEAR + (1.0 - FIRST_GEAR) * ops::powf(step, 0.9)
}

/// Revs, gear and shift time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Revs {
    pub rpm: f32,
    pub gear: u8,
    pub shift: f32,
}

/// Revs and gear after this tick. `rim` is the speed of the driven wheels, `load` how hard the motor
/// works, 0..1.
pub fn turn_over(
    stats: &VehicleStats,
    gearbox: Gearbox,
    rim: f32,
    throttle: f32,
    load: f32,
    last: Revs,
) -> Revs {
    let share = (rim.abs() / stats.top_speed).min(1.6);
    let mut next = Revs {
        shift: (last.shift - TICK).max(0.0),
        gear: 1,
        ..last
    };
    let target = match gearbox {
        Gearbox::Electric => IDLE + (0.94 - IDLE) * share.min(1.15) + 0.06 * load,
        Gearbox::Geared(gears) => {
            let revs = |gear| share / redline(gear, gears);
            let mut gear = last.gear.clamp(1, gears);
            if throttle < 0.0 && rim <= 0.0 {
                // Reverse has one gear.
                gear = 1;
            } else if next.shift <= 0.0 {
                if revs(gear) > UPSHIFT && gear < gears {
                    gear += 1;
                    next.shift = SHIFT_TIME;
                } else if gear > 1 && revs(gear) < DOWNSHIFT && revs(gear - 1) < UPSHIFT * 0.9 {
                    gear -= 1;
                    // Changing down under braking does not interrupt anything.
                    next.shift = if throttle > 0.3 { SHIFT_TIME } else { 0.0 };
                }
            }
            next.gear = gear;
            IDLE + (0.94 - IDLE) * revs(gear).min(1.05) + 0.06 * load
        }
    };
    next.rpm = (last.rpm + (target - last.rpm) * REV_FOLLOW).clamp(0.0, 1.0);
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::{Loadout, PowerCore};
    use crate::shells::Shell;
    use crate::vehicle::Handling;

    fn stats(shell: Shell) -> VehicleStats {
        VehicleStats::from_loadout(&Loadout::stock(shell))
    }

    #[test]
    fn the_push_fades_to_nothing_at_the_top_speed() {
        let s = stats(Shell::Brickhouse);
        let at = |share: f32| push(&s, s.top_speed * share, 1.0);
        assert!(at(0.0) > at(0.6) && at(0.6) > at(0.95));
        assert!(at(1.0).abs() < 1e-3 && at(1.3).abs() < 1e-3);
        assert_eq!(push(&s, 0.0, 0.0), 0.0);
        let back = push(&s, 0.0, -1.0);
        assert!(back < 0.0 && -back < at(0.0));
        assert!(push(&s, -s.top_speed * REVERSE_SPEED, -1.0).abs() < 1e-3);
    }

    #[test]
    fn the_tow_motor_is_strong_where_it_is_slow_going() {
        let with = |core| {
            VehicleStats::from_loadout(&Loadout {
                core,
                ..Loadout::stock(Shell::BigGulch)
            })
        };
        let quick = with(PowerCore::HighRevBrushless);
        let tow = with(PowerCore::TwinMotorTorque);
        let ahead = |share: f32| {
            push(&tow, share * tow.top_speed, 1.0) / push(&quick, share * quick.top_speed, 1.0)
        };
        assert!(ahead(0.0) > 1.3 && ahead(0.15) > 1.1, "{}", ahead(0.15));
        assert!(ahead(0.8) < 0.9, "{}", ahead(0.8));
    }

    #[test]
    fn boost_goes_past_the_top_speed() {
        let s = stats(Shell::Dustmite);
        assert!(boost(&s, s.top_speed * 1.1) > 0.0);
        assert!(boost(&s, s.top_speed * s.boost_top).abs() < 1e-3);
    }

    #[test]
    fn a_geared_car_climbs_through_its_gears_and_an_electric_one_does_not() {
        for shell in [Shell::Brickhouse, Shell::Longhaul, Shell::Dustmite] {
            let s = stats(shell);
            let gearbox = Handling::of(shell.class()).gearbox;
            let mut revs = Revs {
                rpm: IDLE,
                gear: 1,
                shift: 0.0,
            };
            let mut highest = 1;
            let mut changes = 0;
            for i in 0..900 {
                let speed = s.top_speed * (i as f32 / 600.0).min(1.0);
                let before = revs.gear;
                revs = turn_over(&s, gearbox, speed, 1.0, 1.0, revs);
                changes += u32::from(revs.gear != before);
                highest = highest.max(revs.gear);
                assert!((0.0..=1.0).contains(&revs.rpm));
            }
            match gearbox {
                Gearbox::Electric => assert_eq!(highest, 1),
                Gearbox::Geared(gears) => {
                    assert_eq!(highest, gears, "{shell:?}");
                    assert_eq!(changes, u32::from(gears) - 1, "{shell:?} hunts for a gear");
                }
            }
            for i in 0..600 {
                let speed = s.top_speed * (1.0 - i as f32 / 600.0);
                revs = turn_over(&s, gearbox, speed, 0.0, 0.0, revs);
            }
            assert_eq!(revs.gear, 1, "{shell:?} stops in first");
        }
    }
}
