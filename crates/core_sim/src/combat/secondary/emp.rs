//! EMP static shock: a pulse around the car that stops motors, guns, sentries, mines and missiles.

use super::super::effects::{Afflict, Affliction, Effects};
use super::super::field::{Field, Loose};
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::{FxCue, HitMaterial};
use crate::loadout::SecondaryWeapon;
use avian3d::prelude::*;
use bevy::prelude::*;

const SOURCE: DamageSource = DamageSource::Secondary(SecondaryWeapon::EmpShock);

/// Seconds of short circuit at a distance from the coil.
pub fn stun_seconds(distance: f32) -> f32 {
    let radius = SecondaryWeapon::EmpShock.spec().radius;
    let share = (1.0 - distance / radius).clamp(0.0, 1.0);
    EMP_MIN + (EMP_MAX - EMP_MIN) * share
}

pub fn discharge(
    commands: &mut Commands,
    field: &Field,
    user: &User,
    projectiles: &mut Query<(Entity, &Position, &mut Projectile), Loose>,
    out: &mut Effects,
) -> bool {
    let spec = SecondaryWeapon::EmpShock.spec();
    let size = if user.supercharged { SUPER_SIZE } else { 1.0 };
    let radius = spec.radius * size;
    let slot = user.machine.slot;
    let coil = user.at(user.vehicle.spec().front_mount);
    out.fx.write(FxCue::EmpPulse {
        slot,
        point: coil,
        radius,
    });
    if !user.decides {
        return true;
    }
    for victim in field.enemies(slot) {
        let point = victim.nearest(coil);
        let distance = point.distance(coil);
        if distance > radius {
            continue;
        }
        // Electricity finds a way around cover, but loses strength.
        let cover = EMP_COVER + (1.0 - EMP_COVER) * field.exposure(coil, &victim);
        out.afflictions.write(Afflict {
            target: victim.entity,
            by: Some(slot),
            what: Affliction::Emp(stun_seconds(distance / size) * cover),
        });
        out.damage.write(DealDamage {
            target: victim.entity,
            from: Some(slot),
            source: SOURCE,
            amount: spec.damage * user.power * cover,
            point,
            direction: (victim.center() - coil).normalize_or(Vec3::Y),
        });
    }
    for (entity, at, mut thing) in projectiles {
        let hostile = field.roster.hostile(slot, thing.owner);
        if !hostile || at.0.distance(coil) > radius {
            continue;
        }
        match thing.kind {
            // The seeker goes dark; the motor burns on.
            ProjectileKind::Missile => thing.target = None,
            ProjectileKind::Mine => {
                out.fx.write(FxCue::Impact {
                    weapon: SOURCE,
                    point: at.0,
                    normal: Vec3::Y,
                    material: HitMaterial::Plastic,
                });
                commands.entity(entity).despawn();
            }
            _ => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shock_is_worst_next_to_the_coil() {
        assert!(stun_seconds(0.0) > stun_seconds(15.0));
        assert!((stun_seconds(0.0) - EMP_MAX).abs() < 1e-4);
        assert!((stun_seconds(500.0) - EMP_MIN).abs() < 1e-4);
    }
}
