//! The big rig's trailer: unhitched it stands on its legs and shoots on its own.

use super::super::blast::Blast;
use super::super::effects::Effects;
use super::super::field::{Field, Machine, Struck};
use super::super::status::beats;
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::FxCue;
use crate::layers::{ground_filter, sentry_layers};
use crate::loadout::SecondaryWeapon;
use crate::modes::MatchEntity;
use crate::rng::SimRng;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::prelude::*;

const SOURCE: DamageSource = DamageSource::Secondary(SecondaryWeapon::SentryTrailer);

/// Unhitches the trailer behind the rig. Refuses while there is no room for it.
pub fn drop(
    commands: &mut Commands,
    field: &Field,
    user: &User,
    others: &Query<(Entity, &Sentry)>,
    out: &mut Effects,
) -> bool {
    let me = user.machine;
    let behind = me.half.z + SENTRY_HALF.z + 0.5;
    let position = user.at(Vec3::new(0.0, 0.25, behind));
    let body = Collider::cuboid(
        SENTRY_HALF.x * 2.0,
        SENTRY_HALF.y * 1.6,
        SENTRY_HALF.z * 2.0,
    );
    let middle = position + me.rotation * Vec3::Y * (SENTRY_HALF.y + 0.3);
    let blocked = !field
        .space()
        .shape_intersections(&body, middle, me.rotation, &ground_filter())
        .is_empty();
    if blocked {
        return false;
    }
    out.fx.write(FxCue::SentryDropped {
        owner: me.slot,
        point: position,
    });
    if !user.decides {
        return true;
    }
    // One trailer per rig: a new one folds up the old one.
    for (entity, sentry) in others {
        if sentry.owner == me.slot {
            commands.entity(entity).despawn();
        }
    }
    commands.spawn((
        Name::new(format!("Sentry of #{}", me.slot.0)),
        Sentry {
            owner: me.slot,
            time_left: SecondaryWeapon::SentryTrailer.spec().life,
            yaw: std::f32::consts::PI,
            pitch: 0.0,
            cooldown: SENTRY_SETUP,
            power: user.power,
            target: None,
            disabled: 0.0,
        },
        Health::full(SENTRY_HEALTH),
        Transform::from_translation(position).with_rotation(me.rotation),
        Position(position),
        Rotation(me.rotation),
        (
            RigidBody::Dynamic,
            sentry_collider(),
            Mass(SENTRY_MASS),
            CenterOfMass(Vec3::Y * SENTRY_HALF.y * 0.5),
            NoAutoMass,
            NoAutoCenterOfMass,
            LinearVelocity(me.velocity * 0.3),
            Friction::new(1.1),
            LinearDamping(1.5),
            AngularDamping(4.0),
            sentry_layers(),
        ),
        MatchEntity,
    ));
    true
}

/// A box standing on the origin.
pub fn sentry_collider() -> Collider {
    let size = SENTRY_HALF * 2.0;
    Collider::compound(vec![(
        Vec3::Y * SENTRY_HALF.y,
        Quat::IDENTITY,
        Collider::round_cuboid(size.x - 0.3, size.y - 0.3, size.z - 0.3, 0.15),
    )])
}

/// World position the gun shoots from.
pub fn gun_position(position: Vec3, rotation: Quat) -> Vec3 {
    position + rotation * Vec3::Y * SENTRY_GUN_HEIGHT
}

/// Every sentry looks for a target, turns its gun and shoots.
pub fn watch(
    mut commands: Commands,
    // The guns look at every machine, sentries included, and then change their own state.
    mut world: ParamSet<(Query<(Entity, &mut Sentry)>, Field)>,
    bodies: Query<(&Position, &Rotation, &Health), With<Sentry>>,
    mut rng: ResMut<SimRng>,
    mut blasts: MessageWriter<Blast>,
    mut out: Effects,
) {
    let mut states: Vec<(Entity, Sentry)> = world.p0().iter().map(|(e, s)| (e, *s)).collect();
    let field = world.p1();
    for (entity, sentry) in &mut states {
        let Ok((at, rotation, health)) = bodies.get(*entity) else {
            continue;
        };
        sentry.time_left -= TICK;
        if !health.alive() || sentry.time_left <= 0.0 {
            blasts.write(farewell(sentry, at.0, !health.alive()));
            commands.entity(*entity).despawn();
            continue;
        }
        sentry.cooldown = (sentry.cooldown - TICK).max(-TICK);
        if sentry.disabled > 0.0 {
            sentry.disabled -= TICK;
        } else {
            let place = (at.0, rotation.0);
            stand_guard(&field, *entity, sentry, place, &mut rng, &mut out);
        }
    }
    let mut sentries = world.p0();
    for (entity, state) in states {
        if let Ok((_, mut sentry)) = sentries.get_mut(entity) {
            *sentry = state;
        }
    }
}

/// The end of a sentry: with a bang when it was shot apart, with a puff when its time is up.
fn farewell(sentry: &Sentry, at: Vec3, shot: bool) -> Blast {
    Blast {
        point: at + Vec3::Y * SENTRY_HALF.y,
        radius: if shot { SENTRY_BLAST } else { 2.0 },
        damage: 0.0,
        source: SOURCE,
        from: Some(sentry.owner),
        kick: if shot { 0.6 } else { 0.0 },
        ignite: shot,
        direct: None,
    }
}

fn stand_guard(
    field: &Field,
    entity: Entity,
    sentry: &mut Sentry,
    (at, rotation): (Vec3, Quat),
    rng: &mut SimRng,
    out: &mut Effects,
) {
    let spec = SecondaryWeapon::SentryTrailer.spec();
    let gun = gun_position(at, rotation);
    let in_reach = |m: &Machine| m.distance(gun) < spec.range && field.sees(gun, m.center());
    // Stays with a target while it can, looks for a new one a few times a second.
    let current = sentry
        .target
        .and_then(|slot| field.vehicle_of(slot))
        .filter(|m| in_reach(m));
    let target = match current {
        Some(target) => Some(target),
        None if beats(sentry.time_left, 0.2) => field
            .vehicles()
            .filter(|m| field.roster.hostile(sentry.owner, m.slot) && in_reach(m))
            .min_by(|a, b| a.distance(gun).total_cmp(&b.distance(gun))),
        None => None,
    };
    sentry.target = target.map(|m| m.slot);
    let Some(target) = target else {
        return;
    };
    let local = rotation.inverse() * (target.center() - gun).normalize_or(Vec3::NEG_Z);
    let step = SENTRY_TURN * TICK;
    let wanted_yaw = (-local.x).atan2(-local.z);
    let turn = wrap(wanted_yaw - sentry.yaw);
    sentry.yaw = wrap(sentry.yaw + turn.clamp(-step, step));
    let wanted_pitch = local.y.clamp(-1.0, 1.0).asin().clamp(-0.5, 0.9);
    sentry.pitch += (wanted_pitch - sentry.pitch).clamp(-step, step);
    if turn.abs() > 0.12 || sentry.cooldown > 0.0 {
        return;
    }
    let barrel =
        rotation * Quat::from_euler(EulerRot::YXZ, sentry.yaw, sentry.pitch, 0.0) * Vec3::NEG_Z;
    let jitter = rng.disc() * SENTRY_SPREAD;
    let side = barrel.any_orthonormal_vector();
    let direction = (barrel + side * jitter.x + barrel.cross(side) * jitter.y).normalize();
    let muzzle = gun + barrel * 1.4;
    let hit = field.ray(muzzle, direction, spec.range, &[entity]);
    // The rig that dropped it often stands right in front of the gun. It waits until its own side
    // is out of the line.
    let friend = |m: Machine| !field.roster.hostile(sentry.owner, m.slot);
    if hit.is_some_and(|hit| matches!(hit.what, Struck::Machine(m) if friend(m))) {
        return;
    }
    sentry.cooldown += SENTRY_INTERVAL;
    out.fx.write(FxCue::Fired {
        slot: sentry.owner,
        weapon: SOURCE,
        muzzle,
        direction,
    });
    out.fx.write(FxCue::Tracer {
        weapon: SOURCE,
        from: muzzle,
        to: muzzle + direction * hit.map_or(spec.range, |h| h.distance),
    });
    if let Some(hit) = hit {
        out.impact(SOURCE, &hit);
        out.hurt(sentry.owner, SOURCE, &hit, spec.damage * sentry.power);
    }
}

fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}
