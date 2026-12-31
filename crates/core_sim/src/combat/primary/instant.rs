//! Weapons that hit in the tick they fire: nails, the rail beam and the torch.

use super::super::aim::damage_at;
use super::super::blast::{Knock, ignite_patch, kick};
use super::super::effects::{Afflict, Affliction, Effects};
use super::super::field::{Field, Loose, Machine, Strike, Struck};
use super::super::tuning::*;
use super::super::types::*;
use super::Shot;
use crate::fx::{FxCue, HitMaterial};
use avian3d::prelude::*;
use bevy::prelude::*;
use smallvec::SmallVec;

type Mines<'w, 's, 'a, 'b> = Query<'w, 's, (&'a Position, &'b mut Projectile), Loose>;

/// One nail: a straight line that fades with distance.
pub fn nail(field: &Field, shot: &Shot, mines: &mut Mines, decides: bool, out: &mut Effects) {
    let spec = shot.weapon.spec();
    let hit = field.shot(shot.shooter, shot.from, shot.direction, spec.range, &[]);
    let length = hit.map_or(spec.range, |h| h.distance);
    tracer(shot, shot.from + shot.direction * length, out);
    if decides {
        trip_mines(mines, shot, length, MINE_SHOT_RADIUS);
    }
    if let Some(hit) = hit {
        out.impact(shot.source(), &hit);
        if decides {
            let amount = spec.damage * shot.power * damage_at(shot.weapon, length);
            land(field, shot, &hit, amount, out);
        }
    }
}

/// The rail beam: goes through light cover, stops at the first machine or wall, then jumps to a
/// second machine near the first.
pub fn rail(field: &Field, shot: &Shot, mines: &mut Mines, decides: bool, out: &mut Effects) {
    let spec = shot.weapon.spec();
    let amount = spec.damage * shot.power;
    let mut ignore: SmallVec<[Entity; RAIL_PIERCES]> = SmallVec::new();
    let mut travelled = 0.0;
    let mut struck = None;
    for _ in 0..=RAIL_PIERCES {
        let from = shot.from + shot.direction * travelled;
        let left = spec.range - travelled;
        let Some(hit) = field.shot(shot.shooter, from, shot.direction, left, &ignore) else {
            travelled = spec.range;
            break;
        };
        travelled += hit.distance;
        out.impact(shot.source(), &hit);
        if decides {
            land(field, shot, &hit, amount, out);
        }
        match hit.what {
            Struck::Prop {
                hit_points: Some(left),
            } if left <= RAIL_PIERCE_HIT_POINTS => ignore.push(hit.entity),
            Struck::Machine(machine) => {
                struck = Some((machine, hit.point));
                break;
            }
            _ => break,
        }
    }
    tracer(shot, shot.from + shot.direction * travelled, out);
    if decides {
        trip_mines(mines, shot, travelled, MINE_SHOT_RADIUS);
        if let Some((first, point)) = struck {
            arc(field, shot, &first, point, amount * RAIL_ARC_SHARE, out);
        }
    }
}

/// The charge jumps from the first machine to the nearest other enemy in reach.
fn arc(field: &Field, shot: &Shot, first: &Machine, from: Vec3, amount: f32, out: &mut Effects) {
    let second = field
        .enemies(shot.slot)
        .filter(|m| m.entity != first.entity && m.distance(from) < RAIL_ARC_REACH)
        .filter(|m| field.sees(from, m.center()))
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let Some(second) = second else {
        return;
    };
    let point = second.nearest(from);
    let direction = (second.center() - from).normalize_or(Vec3::Y);
    let source = shot.source();
    out.fx.write(FxCue::Tracer {
        weapon: source,
        from,
        to: point,
    });
    out.fx.write(FxCue::Impact {
        weapon: source,
        point,
        normal: -direction,
        material: HitMaterial::Vehicle,
    });
    out.damage.write(DealDamage {
        target: second.entity,
        from: Some(shot.slot),
        source,
        amount,
        point,
        direction,
    });
}

/// One pulse of the torch: everything in the cone that is not behind cover burns.
/// The flame of the torch for one tick, `stretch` times as long as usual.
pub fn flame(
    field: &Field,
    shot: &Shot,
    stretch: f32,
    patches: &mut Query<(&Position, &mut GroundPatch), Loose>,
    mines: &mut Mines,
    out: &mut Effects,
) {
    let spec = shot.weapon.spec();
    let range = spec.range * stretch;
    for victim in field.enemies(shot.slot) {
        let now = victim;
        let victim = field.as_seen_by(shot.shooter, victim);
        let point = victim.nearest(shot.from);
        let distance = point.distance(shot.from);
        if distance > range || !in_flame(shot, victim.center(), victim.radius()) {
            continue;
        }
        if !field.sees(shot.from, victim.center()) {
            continue;
        }
        let toward = (victim.center() - shot.from).normalize_or(shot.direction);
        out.fx.write(FxCue::Impact {
            weapon: shot.source(),
            point,
            normal: -toward,
            material: HitMaterial::Vehicle,
        });
        out.damage.write(DealDamage {
            target: victim.entity,
            from: Some(shot.slot),
            source: shot.source(),
            amount: spec.damage * shot.power * damage_at(shot.weapon, distance / stretch),
            point: now.position
                + now.rotation * (victim.rotation.inverse() * (point - victim.position)),
            direction: toward,
        });
        out.afflictions.write(Afflict {
            target: victim.entity,
            by: Some(shot.slot),
            what: Affliction::Burn(TORCH_BURN_SECONDS),
        });
    }
    for (prop, at, _, breaks) in field.props() {
        let offset = at - shot.from;
        let distance = offset.length();
        if !breaks || distance >= range || !in_flame(shot, at, 1.0) {
            continue;
        }
        // What stands in front of it takes the heat.
        let first = field.ray(shot.from, offset, distance, &[shot.shooter]);
        if first.is_none_or(|hit| hit.entity == prop) {
            out.damage.write(DealDamage {
                target: prop,
                from: Some(shot.slot),
                source: shot.source(),
                amount: spec.damage * shot.power,
                point: at,
                direction: shot.direction,
            });
        }
    }
    for (at, mut patch) in patches {
        let reach = range + patch.radius;
        if at.0.distance(shot.from) < reach && in_flame(shot, at.0, patch.radius) {
            ignite_patch(&mut patch, Some(shot.slot), at.0, &mut out.fx);
        }
    }
    trip_mines(mines, shot, range * 0.8, MINE_FLAME_RADIUS);
}

/// Whether something of this size touches the flame cone (its length is checked by the caller).
fn in_flame(shot: &Shot, point: Vec3, radius: f32) -> bool {
    let offset = point - shot.from;
    let distance = offset.length();
    if distance <= radius {
        return true;
    }
    let width = shot.weapon.spec().spread + (radius / distance).asin();
    shot.direction.angle_between(offset) <= width
}

fn tracer(shot: &Shot, to: Vec3, out: &mut Effects) {
    out.fx.write(FxCue::Tracer {
        weapon: shot.source(),
        from: shot.from,
        to,
    });
}

/// Damage and a nudge for whatever a straight shot hit.
fn land(field: &Field, shot: &Shot, hit: &Strike, amount: f32, out: &mut Effects) {
    out.hurt(shot.slot, shot.source(), hit, amount);
    let mass = match hit.what {
        Struck::Machine(machine) if field.roster.can_hurt(Some(shot.slot), machine.slot) => {
            machine.mass
        }
        Struck::Prop { .. } => PROP_KNOCK_MASS,
        _ => return,
    };
    out.knocks.write(Knock {
        target: hit.entity,
        impulse: hit.target_direction * kick(shot.weapon.spec().knock, mass),
        point: hit.target_point,
    });
}

/// Mines have no body to hit, but a shot that passes close enough sets them off.
fn trip_mines(mines: &mut Mines, shot: &Shot, length: f32, radius: f32) {
    for (at, mut mine) in mines {
        if mine.kind != ProjectileKind::Mine || !mine.grounded || mine.fuse > 0.0 {
            continue;
        }
        let offset = at.0 - shot.from;
        let along = offset.dot(shot.direction);
        let aside = (offset - shot.direction * along).length();
        if (0.0..length + radius).contains(&along) && aside < radius {
            mine.fuse = MINE_CHAIN_FUSE;
        }
    }
}
