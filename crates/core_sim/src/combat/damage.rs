//! Damage into health, dented parts, popped tyres and wrecks.

use super::blast::Blast;
use super::parts::{dents, exposure, has_tyres, lose_part, pop_tyre, toughness};
use super::roster::Roster;
use super::tuning::*;
use super::types::*;
use crate::arena::{Destructible, PropKind};
use crate::fx::FxCue;
use crate::loadout::{Loadout, PrimaryWeapon};
use crate::modes::Ghost;
use crate::rng::SimRng;
use crate::shells::ArmorSpec;
use crate::stats::VehicleStats;
use crate::vehicle::{SlotId, Vehicle};
use avian3d::prelude::*;
use bevy::prelude::*;

/// Armour multiplier for a hit travelling along `direction` (vehicle space).
pub fn armor_factor(armor: &ArmorSpec, direction: Vec3) -> f32 {
    let d = direction.normalize_or(Vec3::NEG_Y);
    let (x, y, z) = (d.x * d.x, d.y * d.y, d.z * d.z);
    let vertical = if d.y < 0.0 { armor.top } else { armor.under };
    let lengthwise = if d.z > 0.0 { armor.front } else { armor.rear };
    armor.side * x + vertical * y + lengthwise * z
}

/// Fire and falls do not care which side they come from.
fn comes_from_a_side(source: DamageSource) -> bool {
    !matches!(source, DamageSource::Fire | DamageSource::Fall)
}

/// What the plate on the side that is hit lets through. It does nothing against a ram: a heavy car
/// shoves the whole body, and nobody is safe from a truck because they look at it.
fn plate(armor: &ArmorSpec, direction: Vec3, source: DamageSource) -> f32 {
    match source {
        DamageSource::Ram | DamageSource::Crush => 1.0,
        _ => armor_factor(armor, direction),
    }
}

/// Who gets the credit for a hit. Falling off the desk or blowing yourself up right after somebody
/// hit you counts for them.
pub fn culprit(from: Option<SlotId>, victim: SlotId, status: &Status) -> Option<SlotId> {
    match from {
        Some(other) if other != victim => Some(other),
        _ if status.since_hit < CREDIT_SECONDS => status.last_hit_by.or(from),
        _ => from,
    }
}

type Victim<'a> = (
    &'a Vehicle,
    &'a Loadout,
    &'a VehicleStats,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a mut Health,
    &'a mut Parts,
    &'a mut Status,
);

pub fn apply_damage(
    mut requests: MessageReader<DealDamage>,
    roster: Roster,
    mut rng: ResMut<SimRng>,
    mut vehicles: Query<Victim, (Without<Sentry>, Without<Ghost>)>,
    mut sentries: Query<(&Sentry, &mut Health), Without<Vehicle>>,
    mut props: Query<(&mut Destructible, Option<&PropKind>), Without<Vehicle>>,
    mut blasts: MessageWriter<Blast>,
    mut fx: MessageWriter<FxCue>,
) {
    for hit in requests.read() {
        if !hit.amount.is_finite() || hit.amount <= 0.0 {
            continue;
        }
        if let Ok((sentry, mut health)) = sentries.get_mut(hit.target) {
            if hit.from.is_none_or(|by| roster.hostile(by, sentry.owner)) {
                health.current = (health.current - hit.amount).max(0.0);
            }
            continue;
        }
        if let Ok((mut prop, kind)) = props.get_mut(hit.target) {
            if prop.hit_points > 0.0 {
                prop.hit_points = (prop.hit_points - hit.amount).max(0.0);
                if prop.hit_points <= 0.0 {
                    fx.write(FxCue::PropBroken {
                        kind: kind.copied().unwrap_or_default(),
                        point: hit.point,
                        direction: hit.direction,
                    });
                }
            }
            continue;
        }
        let Ok((
            vehicle,
            loadout,
            stats,
            at,
            rotation,
            velocity,
            mut health,
            mut parts,
            mut status,
        )) = vehicles.get_mut(hit.target)
        else {
            continue;
        };
        if !health.alive() || status.shielded > 0.0 || !roster.can_hurt(hit.from, vehicle.slot) {
            continue;
        }
        let inverse = rotation.0.inverse();
        let local = inverse * (hit.point - at.0);
        let dents = dents(
            vehicle,
            loadout.secondary,
            &parts,
            local,
            hit.source.is_blast(),
        );
        let part = dents[0].0;
        let sided = comes_from_a_side(hit.source);
        let mut amount = hit.amount * class_factor(hit.source, vehicle.spec().class);
        // In a race the road is the opponent and falls hurt as ever, but others only disturb.
        if hit.from.is_some_and(|by| by != vehicle.slot) {
            amount *= roster.damage_share();
        }
        if sided {
            amount *=
                plate(&stats.armor, inverse * hit.direction, hit.source) * exposure(&parts, part);
        }

        let landed = amount.min(health.current);
        health.current -= landed;
        let killed = !health.alive();
        let by = culprit(hit.from, vehicle.slot, &status);
        if let Some(other) = hit.from.filter(|f| *f != vehicle.slot) {
            // Only what others do starts the clock again: a car that tumbles down the furniture for
            // half a minute was not wrecked by whoever scratched it at the top.
            status.last_hit_by = Some(other);
            status.since_hit = 0.0;
        }
        fx.write(FxCue::Hit {
            victim: vehicle.slot,
            by: hit.from,
            source: hit.source,
            amount: landed,
            point: hit.point,
            part,
            killed,
        });

        if sided {
            let fling = velocity.0 + hit.direction * PART_FLING + Vec3::Y * PART_FLING * 0.8;
            for (part, share) in dents {
                if parts.is_lost(part) {
                    continue;
                }
                let left = parts.get(part)
                    - amount * share / (health.max * toughness(part, loadout.secondary));
                parts.integrity[part as usize] = left.max(0.0);
                if left <= 0.0 {
                    lose_part(
                        part,
                        vehicle,
                        loadout,
                        &mut parts,
                        &mut status,
                        hit.point,
                        fling,
                        &mut fx,
                    );
                }
            }
        }
        let pops = match hit.source {
            DamageSource::Primary(PrimaryWeapon::NailGatling) => NAIL_POP_CHANCE,
            DamageSource::Primary(PrimaryWeapon::SawLauncher) => SAW_POP_CHANCE,
            _ => 0.0,
        };
        if part.is_hub() && has_tyres(loadout.drivetrain) && pops > 0.0 && rng.unit() < pops {
            pop_tyre(vehicle, part, &mut status, hit.point, &mut fx);
        }

        if killed {
            fx.write(FxCue::Wrecked {
                slot: vehicle.slot,
                by,
                source: hit.source,
                point: at.0,
            });
            // Shoves the neighbours and lights the oil around it, but hurts nobody.
            blasts.write(Blast {
                point: at.0 + Vec3::Y,
                radius: WRECK_BLAST_RADIUS,
                damage: 0.0,
                source: hit.source,
                from: by,
                kick: WRECK_BLAST_KICK,
                ignite: true,
                direct: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    #[test]
    fn armour_depends_on_the_side() {
        let armor = Shell::Thimble.spec().armor;
        let from_front = armor_factor(&armor, Vec3::Z);
        let from_rear = armor_factor(&armor, Vec3::NEG_Z);
        let from_above = armor_factor(&armor, Vec3::NEG_Y);
        assert!(from_front < from_rear && from_front < from_above);
    }

    #[test]
    fn plate_does_not_help_against_a_ram() {
        let armor = Shell::Bulwark.spec().armor;
        let nails = DamageSource::Primary(PrimaryWeapon::NailGatling);
        assert!(plate(&armor, Vec3::Z, nails) < 0.6);
        for side in [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y] {
            assert_eq!(plate(&armor, side, DamageSource::Ram), 1.0);
            assert_eq!(plate(&armor, side, DamageSource::Crush), 1.0);
        }
    }

    #[test]
    fn a_fall_after_a_hit_counts_for_the_shooter() {
        let (me, them) = (SlotId(1), SlotId(2));
        let mut status = Status {
            last_hit_by: Some(them),
            since_hit: 2.0,
            ..default()
        };
        assert_eq!(culprit(None, me, &status), Some(them));
        assert_eq!(culprit(Some(me), me, &status), Some(them));
        assert_eq!(culprit(Some(SlotId(3)), me, &status), Some(SlotId(3)));
        status.since_hit = CREDIT_SECONDS + 1.0;
        assert_eq!(culprit(None, me, &status), None);
        assert_eq!(culprit(Some(me), me, &status), Some(me));
    }
}
