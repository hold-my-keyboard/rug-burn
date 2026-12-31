//! Ram plow. Bolted on it makes every ramming hit harder and the nose tougher (see
//! [`VehicleStats`](crate::stats::VehicleStats)); the button adds a lunge that shoves whatever is
//! in front of the blade.

use super::super::blast::{Knock, kick, mark_flung};
use super::super::effects::Effects;
use super::super::field::{Field, Machine};
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::FxCue;
use crate::loadout::{Loadout, SecondaryWeapon};
use crate::vehicle::Vehicle;
use bevy::prelude::*;

const SOURCE: DamageSource = DamageSource::Secondary(SecondaryWeapon::RamPlow);

pub fn lunge(user: &User, out: &mut Effects) -> bool {
    let forward = user.forward();
    let blade = user.at(user.vehicle.spec().front_mount);
    out.fx.write(FxCue::Fired {
        slot: user.machine.slot,
        weapon: SOURCE,
        muzzle: blade,
        direction: forward,
    });
    out.knocks.write(Knock {
        target: user.machine.entity,
        impulse: forward * SHOVE_LUNGE * user.machine.mass,
        point: user.machine.center(),
    });
    true
}

/// While the blade is thrusting, the first ones it meets are thrown forward.
pub fn shove(
    mut commands: Commands,
    field: Field,
    mut plows: Query<(Entity, &Vehicle, &Loadout, &Status, &mut SecondaryState)>,
    mut flung: Query<&mut Flung>,
    mut out: Effects,
) {
    let spec = SecondaryWeapon::RamPlow.spec();
    for (entity, vehicle, loadout, status, mut item) in &mut plows {
        if loadout.secondary != SecondaryWeapon::RamPlow || item.active <= 0.0 {
            continue;
        }
        let Some(me) = field.machine(entity) else {
            continue;
        };
        let forward = me.rotation * Vec3::NEG_Z;
        let blade = me.position + me.rotation * vehicle.spec().front_mount;
        // A box in front of the blade, a little wider than the car.
        let reached = |point: Vec3| {
            let local = me.rotation.inverse() * (point - blade);
            local.x.abs() < me.half.x + 0.8
                && (-spec.range..0.6).contains(&local.z)
                && local.y.abs() < 3.0
        };
        let throw = (forward + Vec3::Y * SHOVE_LIFT).normalize();
        let power = if status.overcharge > 0.0 {
            OVERCHARGE_FACTOR
        } else {
            1.0
        } * if status.super_item > 0.0 {
            SUPER_POWER
        } else {
            1.0
        };
        let shove = if status.super_item > 0.0 {
            SHOVE_KICK * SUPER_SIZE
        } else {
            SHOVE_KICK
        };
        let mut met = false;
        let hits: Vec<Machine> = field
            .enemies(vehicle.slot)
            .filter(|m| reached(m.nearest(blade)))
            .collect();
        for victim in hits {
            met = true;
            let point = victim.nearest(blade);
            out.knocks.write(Knock {
                target: victim.entity,
                impulse: throw * kick(shove, victim.mass),
                point,
            });
            out.damage.write(DealDamage {
                target: victim.entity,
                from: Some(vehicle.slot),
                source: SOURCE,
                amount: spec.damage * power,
                point,
                direction: forward,
            });
            out.fx.write(FxCue::Ram {
                a: vehicle.slot,
                b: (!victim.sentry).then_some(victim.slot),
                point,
                normal: forward,
                strength: shove * victim.mass,
            });
        }
        for (prop, at, mass, _) in field.props() {
            if !reached(at - forward * 1.0) {
                continue;
            }
            met = true;
            mark_flung(&mut commands, &mut flung, prop, vehicle.slot);
            out.knocks.write(Knock {
                target: prop,
                impulse: throw * kick(shove, mass),
                point: at,
            });
        }
        if met {
            item.active = 0.0;
        }
    }
}
