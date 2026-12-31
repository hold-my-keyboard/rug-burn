//! Status effects: fire, short circuits, glue, oil, shields.

use super::effects::{Afflict, Affliction};
use super::roster::Roster;
use super::tuning::*;
use super::types::*;
use crate::fx::FxCue;
use crate::shells::DriveKind;
use crate::units::TICK;
use crate::vehicle::{Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;

/// Whether the clock of the simulation passes a multiple of `period` in this tick. For things that
/// bite again and again: the timer of a fire will not do, it is renewed while the flame lasts.
pub fn on_the_beat(time: &Time, period: f32) -> bool {
    let (now, period) = (time.elapsed_secs_f64(), f64::from(period));
    (now / period).floor() != ((now - f64::from(TICK)) / period).floor()
}

/// Whether a timer that counts evenly passes a multiple of `period` in this tick.
pub fn beats(left: f32, period: f32) -> bool {
    left > 0.0 && (left / period).floor() != ((left - TICK) / period).floor()
}

pub fn tick_status(
    time: Res<Time>,
    mut vehicles: Query<(Entity, &Vehicle, &Position, &Health, &mut Status)>,
    mut damage: MessageWriter<DealDamage>,
) {
    let bite = on_the_beat(&time, BURN_PULSE);
    for (entity, vehicle, at, health, mut status) in &mut vehicles {
        if bite && status.burning > 0.0 && health.alive() {
            damage.write(DealDamage {
                target: entity,
                from: status.burned_by,
                source: DamageSource::Fire,
                amount: BURN_DPS * BURN_PULSE,
                point: at.0 + Vec3::Y * vehicle.spec().size.y * 0.7,
                direction: Vec3::NEG_Y,
            });
        }
        let tick = |t: &mut f32| *t = (*t - TICK).max(0.0);
        tick(&mut status.emp);
        tick(&mut status.emp_guard);
        tick(&mut status.glued);
        tick(&mut status.oiled);
        tick(&mut status.shielded);
        tick(&mut status.overcharge);
        tick(&mut status.super_gun);
        tick(&mut status.super_item);
        tick(&mut status.burning);
        status.squash = (status.squash - TICK * SQUASH_RECOVERY).max(0.0);
        status.since_hit += TICK;
        if status.burning <= 0.0 {
            status.burned_by = None;
        }
        if status.shielded <= 0.0 {
            status.star = false;
        }
    }
}

pub fn apply_afflictions(
    mut requests: MessageReader<Afflict>,
    roster: Roster,
    mut vehicles: Query<(&Vehicle, &Position, &mut Status, &mut VehicleState)>,
    mut sentries: Query<&mut Sentry, Without<Vehicle>>,
    mut fx: MessageWriter<FxCue>,
) {
    for request in requests.read() {
        // A trailer has nothing to burn and stands still anyway, but its gun runs on batteries.
        if let Ok(mut sentry) = sentries.get_mut(request.target) {
            let hostile = request.by.is_none_or(|by| roster.hostile(by, sentry.owner));
            if hostile && matches!(request.what, Affliction::Emp(_)) {
                sentry.disabled = SENTRY_EMP;
            }
            continue;
        }
        let Ok((vehicle, at, mut status, mut state)) = vehicles.get_mut(request.target) else {
            continue;
        };
        if status.shielded > 0.0 || !roster.can_hurt(request.by, vehicle.slot) {
            continue;
        }
        // An air cushion does not care what is spilled on the floor.
        let floats = vehicle.spec().drive == DriveKind::Hover;
        match request.what {
            Affliction::Burn(seconds) => {
                if status.burning <= 0.0 {
                    fx.write(FxCue::Ignited {
                        slot: vehicle.slot,
                        by: request.by,
                        point: at.0,
                    });
                }
                if seconds >= status.burning {
                    status.burned_by = request.by.or(status.burned_by);
                    status.burning = seconds;
                }
            }
            Affliction::Emp(seconds) => {
                let resisted = if status.emp_guard > 0.0 {
                    EMP_GUARD_SHARE
                } else {
                    1.0
                };
                let seconds = seconds * resisted;
                if seconds > status.emp {
                    status.emp = seconds;
                    status.emp_guard = seconds + EMP_GUARD_SECONDS;
                    state.boost *= 1.0 - EMP_BOOST_DRAIN;
                }
            }
            Affliction::Glue(seconds) if !floats => status.glued = status.glued.max(seconds),
            Affliction::Oil(seconds) if !floats => status.oiled = status.oiled.max(seconds),
            // Nothing happened to it, so nobody gets the credit for what happens next.
            Affliction::Glue(_) | Affliction::Oil(_) => continue,
        }
        if let Some(by) = request.by.filter(|by| *by != vehicle.slot) {
            status.last_hit_by = Some(by);
            status.since_hit = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_beats_ten_times_a_second() {
        let mut left: f32 = 3.0;
        let mut beat_count = 0;
        while left > 0.0 {
            beat_count += u32::from(beats(left, 0.1));
            left -= TICK;
        }
        assert!((29..=31).contains(&beat_count), "{beat_count}");
    }
}
