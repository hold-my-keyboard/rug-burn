//! Homing micro-missiles.
//!
//! They climb out of the rack, then steer by proportional navigation: turn with the line of sight,
//! which leads the target by itself. They can only turn so fast. A quick car that boosts and jinks at
//! the last moment gets out of the way, a tank does not. Behind furniture the seeker loses the target.
//! Without a target they level out and fly to the spot the driver looked at.

use super::super::aim::in_cone;
use super::super::blast::Blast;
use super::super::effects::Effects;
use super::super::field::{Field, Loose};
use super::super::projectiles::{heading, launch};
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::FxCue;
use crate::loadout::SecondaryWeapon;
use crate::units::TICK;
use crate::vehicle::{SlotId, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;

const SOURCE: DamageSource = DamageSource::Secondary(SecondaryWeapon::HomingMissiles);

/// What a missile steers by.
#[derive(Component, Clone, Copy, Debug)]
pub struct Seeker {
    /// Seconds it has not seen its target.
    blind: f32,
    /// What the driver looked at when it left. Without a target it flies there.
    goal: Vec3,
}

/// The first thing on the driver's line of sight, or a point far away on it.
fn under_the_crosshair(field: &Field, user: &User) -> Vec3 {
    let me = user.machine;
    let eye = me.position + me.rotation * (Vec3::Y * me.half.y * 2.0);
    let far = SecondaryWeapon::HomingMissiles.spec().range;
    let seen = field.ray(eye, user.aim, far, &[me.entity]);
    eye + user.aim * seen.map_or(far, |hit| hit.distance)
}

pub fn fire(
    commands: &mut Commands,
    field: &Field,
    user: &User,
    target: Option<SlotId>,
    ammo: u8,
    out: &mut Effects,
) -> bool {
    let spec = user.vehicle.spec();
    // Tubes alternate left and right.
    let side = if ammo.is_multiple_of(2) { 0.3 } else { -0.3 };
    let tube = Vec3::new(side, 0.7, 0.0) * spec.mount_scale;
    let from = user.at(spec.rack_mount + tube);
    let level = user.aim.with_y(0.0).normalize_or(user.forward());
    let direction = (level + Vec3::Y * MISSILE_CLIMB).normalize();
    let mut missile = Projectile::new(ProjectileKind::Missile, user.machine.slot, user.power);
    missile.target = target;
    if user.decides {
        let velocity = direction * MISSILE_LAUNCH_SPEED;
        let seeker = Seeker {
            blind: 0.0,
            goal: under_the_crosshair(field, user),
        };
        launch(commands, missile, from, velocity).insert(seeker);
    }
    out.fx.write(FxCue::Fired {
        slot: user.machine.slot,
        weapon: SOURCE,
        muzzle: from,
        direction,
    });
    true
}

/// How fast the nose turns, as a rotation vector in radians/s, to meet a target.
pub fn steer(offset: Vec3, velocity: Vec3, target_velocity: Vec3, turn_rate: f32) -> Vec3 {
    let range2 = offset.length_squared().max(1.0);
    let sight_rate = offset.cross(target_velocity - velocity) / range2;
    let nose = velocity.normalize_or_zero();
    // Navigation alone keeps a wrong heading that happens to lead the sight line nowhere; a little
    // direct pursuit turns the nose towards the target after launch.
    let pursuit = nose.cross(offset.normalize_or_zero());
    (sight_rate * MISSILE_NAV_GAIN + pursuit * MISSILE_PURSUIT).clamp_length_max(turn_rate)
}

pub fn guide(
    mut commands: Commands,
    field: Field,
    dodging: Query<(&Vehicle, &VehicleState)>,
    mut missiles: Query<
        (
            Entity,
            &mut Projectile,
            &mut Seeker,
            &Position,
            &mut Rotation,
            &mut LinearVelocity,
        ),
        Loose,
    >,
    mut blasts: MessageWriter<Blast>,
    mut out: Effects,
) {
    let spec = SecondaryWeapon::HomingMissiles.spec();
    for (entity, mut missile, mut seeker, at, mut rotation, mut velocity) in &mut missiles {
        missile.armed = missile.age >= MISSILE_ARM_TIME;
        let burn = (missile.age / MISSILE_BURN_TIME).min(1.0);
        let speed = MISSILE_LAUNCH_SPEED + (spec.speed - MISSILE_LAUNCH_SPEED) * burn;
        let mut nose = velocity.0.normalize_or(Vec3::NEG_Z);

        let target = missile.target.and_then(|slot| field.vehicle_of(slot));
        let mut near = None;
        if let Some(target) = target.filter(|_| missile.armed) {
            let center = target.center();
            let seen = in_cone(at.0, nose, center, MISSILE_SEEKER_CONE) && field.sees(at.0, center);
            seeker.blind = if seen { 0.0 } else { seeker.blind + TICK };
            if seeker.blind > MISSILE_BLIND_TIME {
                missile.target = None;
            } else if seen {
                let boosting = dodging
                    .iter()
                    .any(|(v, s)| v.slot == target.slot && s.boosting);
                let turn_rate =
                    MISSILE_TURN_RATE * if boosting { MISSILE_BOOST_DODGE } else { 1.0 };
                let offset = center - at.0;
                // Come in from above while far away, so that it does not scrape along the rug.
                let climb = (offset.length() * MISSILE_CRUISE).min(MISSILE_CRUISE_MAX);
                let turn = steer(
                    offset + Vec3::Y * climb,
                    nose * speed,
                    target.velocity,
                    turn_rate,
                );
                nose = (Quat::from_scaled_axis(turn * TICK) * nose).normalize_or(nose);
            }
            if target.distance(at.0) < MISSILE_PROXIMITY {
                near = Some(target.entity);
            }
        } else if missile.armed {
            // Nobody to chase. Without this it would climb for the rest of its life. Once it is
            // past the spot, it flies straight on.
            let offset = seeker.goal - at.0;
            if offset.dot(nose) > 0.0 {
                let turn = steer(offset, nose * speed, Vec3::ZERO, MISSILE_TURN_RATE);
                nose = (Quat::from_scaled_axis(turn * TICK) * nose).normalize_or(nose);
            }
        }
        velocity.0 = nose * speed;
        rotation.0 = heading(nose);

        let own = (missile.age < OWNER_GRACE)
            .then(|| field.vehicle_of(missile.owner))
            .flatten()
            .map(|m| m.entity);
        let hit = field.ray(at.0, nose, speed * TICK, own.as_slice());
        if let Some(hit) = &hit {
            out.impact(SOURCE, hit);
        }
        let over = missile.age >= spec.life;
        if hit.is_none() && near.is_none() && !over {
            continue;
        }
        blasts.write(Blast {
            point: hit.map_or(at.0, |h| h.point + h.normal * 0.3),
            radius: spec.radius,
            damage: spec.damage * missile.power,
            source: SOURCE,
            from: Some(missile.owner),
            kick: MISSILE_KICK,
            ignite: true,
            direct: hit.map(|h| h.entity).or(near),
        });
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closest approach to a target that moves by `path`.
    fn closest(path: impl Fn(f32) -> (Vec3, Vec3), turn_rate: f32) -> f32 {
        let mut at = Vec3::new(0.0, 3.0, 0.0);
        let mut nose = Vec3::new(0.0, 0.33, -1.0).normalize();
        let speed = SecondaryWeapon::HomingMissiles.spec().speed;
        let mut best = f32::INFINITY;
        for tick in 0..240 {
            let (target, velocity) = path(tick as f32 * TICK);
            let turn = steer(target - at, nose * speed, velocity, turn_rate);
            nose = Quat::from_scaled_axis(turn * TICK) * nose;
            at += nose * speed * TICK;
            best = best.min(at.distance(target));
        }
        best
    }

    #[test]
    fn navigation_meets_a_crossing_car() {
        let miss = closest(
            |t| {
                let velocity = Vec3::new(45.0, 0.0, 0.0);
                (Vec3::new(-40.0, 1.0, -110.0) + velocity * t, velocity)
            },
            MISSILE_TURN_RATE,
        );
        assert!(miss < 3.0, "missed by {miss}");
    }

    #[test]
    fn a_missile_that_turns_slowly_misses_a_jink() {
        let jink = |t: f32| {
            // Straight at first, then a hard turn away just before the hit.
            let start = Vec3::new(0.0, 1.0, -70.0);
            if t < 0.6 {
                (
                    start + Vec3::new(0.0, 0.0, -40.0) * t,
                    Vec3::new(0.0, 0.0, -40.0),
                )
            } else {
                let side = Vec3::new(66.0, 0.0, 0.0);
                (start + Vec3::new(0.0, 0.0, -24.0) + side * (t - 0.6), side)
            }
        };
        let miss = closest(jink, MISSILE_TURN_RATE * MISSILE_BOOST_DODGE);
        assert!(miss > MISSILE_PROXIMITY, "still hit: {miss}");
    }
}
