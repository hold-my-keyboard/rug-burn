//! Things in flight: launching, shells and saw blades. Missiles, mines and globs have files of
//! their own.
//!
//! A projectile is a kinematic body without a collider. Its system looks ahead along the step it is
//! about to make, then the physics step moves it, so nothing passes through anything.

use super::blast::{Blast, Knock, kick};
use super::effects::Effects;
use super::field::{Field, Loose, Struck};
use super::tuning::*;
use super::types::*;
use crate::fx::{FxCue, HitMaterial};
use crate::layers::ground_filter;
use crate::loadout::PrimaryWeapon;
use crate::modes::MatchEntity;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use smallvec::SmallVec;

/// Whom a saw cut lately, with the seconds until it may cut them again.
#[derive(Component, Clone, Debug, Default)]
pub struct CutLately(SmallVec<[(Entity, f32); 4]>);

/// Puts a projectile into the world. It starts to move with the next physics step.
pub fn launch<'a>(
    commands: &'a mut Commands,
    projectile: Projectile,
    at: Vec3,
    velocity: Vec3,
) -> EntityCommands<'a> {
    let rotation = heading(velocity);
    let mut entity = commands.spawn((
        Name::new(format!("{:?} of #{}", projectile.kind, projectile.owner.0)),
        projectile,
        RigidBody::Kinematic,
        Position(at),
        Rotation(rotation),
        LinearVelocity(velocity),
        Transform::from_translation(at).with_rotation(rotation),
        MatchEntity,
    ));
    if projectile.kind == ProjectileKind::Saw {
        entity.insert(CutLately::default());
    }
    entity
}

/// Rotation that points `-Z` along a velocity.
pub fn heading(velocity: Vec3) -> Quat {
    let along = velocity.normalize_or(Vec3::NEG_Z);
    let up = if along.y.abs() > 0.99 {
        Vec3::X
    } else {
        Vec3::Y
    };
    Transform::default().looking_to(along, up).rotation
}

pub fn age_projectiles(mut projectiles: Query<&mut Projectile>) {
    for mut projectile in &mut projectiles {
        projectile.age += TICK;
    }
}

pub fn fly_shells(
    mut commands: Commands,
    field: Field,
    mut shells: Query<
        (
            Entity,
            &Projectile,
            &Position,
            &mut Rotation,
            &mut LinearVelocity,
        ),
        Loose,
    >,
    mut blasts: MessageWriter<Blast>,
    mut out: Effects,
) {
    let source = DamageSource::Primary(PrimaryWeapon::Mortar);
    for (entity, shell, at, mut rotation, mut velocity) in &mut shells {
        if shell.kind != ProjectileKind::Shell {
            continue;
        }
        velocity.0.y -= SHELL_GRAVITY * TICK;
        rotation.0 = heading(velocity.0);
        // It may not hit the roof it was fired from.
        let own = (shell.age < OWNER_GRACE)
            .then(|| field.vehicle_of(shell.owner))
            .flatten()
            .map(|m| m.entity);
        let step = velocity.0.length() * TICK;
        let hit = field.ray(at.0, velocity.0, step, own.as_slice());
        let point = match &hit {
            Some(hit) => {
                out.impact(source, hit);
                hit.point + hit.normal * 0.3
            }
            None if shell.age >= SHELL_LIFE => at.0,
            None => continue,
        };
        blasts.write(Blast {
            point,
            radius: CANNON_BLAST,
            damage: PrimaryWeapon::Mortar.spec().damage * shell.power,
            source,
            from: Some(shell.owner),
            kick: 1.0,
            ignite: true,
            direct: hit.map(|h| h.entity),
        });
        commands.entity(entity).despawn();
    }
}

/// Saw blades fly and fall. Once one touches the ground it rolls: it climbs what is lower than its axle and
/// flies on over edges. They bounce off walls and go through whoever is in the way.
pub fn ride_saws(
    mut commands: Commands,
    field: Field,
    mut blades: Query<
        (
            Entity,
            &mut Projectile,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut CutLately,
        ),
        Loose,
    >,
    mut mines: Query<(&Position, &mut Projectile), (Loose, Without<CutLately>)>,
    mut out: Effects,
) {
    let spec = PrimaryWeapon::SawLauncher.spec();
    let source = DamageSource::Primary(PrimaryWeapon::SawLauncher);
    for (entity, mut blade, mut at, mut rotation, mut velocity, mut cuts) in &mut blades {
        cuts.0.retain(|(_, left)| {
            *left -= TICK;
            *left > 0.0
        });
        if blade.age >= SAW_LIFE || blade.bounces > SAW_BOUNCES {
            out.fx.write(FxCue::Impact {
                weapon: source,
                point: at.0,
                normal: Vec3::Y,
                material: HitMaterial::Plastic,
            });
            commands.entity(entity).despawn();
            continue;
        }

        let mut going = velocity.0;
        going.y -= SAW_GRAVITY * TICK;
        // On the ground it is held its own radius above it and led along slopes. In the air nothing pulls it
        // down but its weight, however close to the ground it goes.
        let snap = if blade.grounded { SAW_GROUND_SNAP } else { 0.0 };
        let probe = at.0 + Vec3::Y * SAW_RADIUS;
        let below = field.space().cast_ray(
            probe,
            Dir3::NEG_Y,
            SAW_RADIUS * 2.0 + snap - (going.y * TICK).min(0.0),
            true,
            &ground_filter(),
        );
        let below = below
            .filter(|b| b.normal.y > SAW_STEEPEST)
            // One that is on its way up has not landed.
            .filter(|b| blade.grounded || going.dot(b.normal) < 0.0);
        blade.grounded = below.is_some();
        if let Some(ground) = below {
            at.0.y = probe.y - ground.distance + SAW_RADIUS;
            let into = going.dot(ground.normal).min(0.0);
            going -= ground.normal * into;
            let speed = going.length();
            if speed > 1.0 {
                going *= ((speed - SAW_DRAG * TICK).max(SAW_SLOWEST)) / speed;
            }
        }

        let owner = field.vehicle_of(blade.owner).map(|m| m.entity);
        let mut ignore: SmallVec<[Entity; 6]> = cuts.0.iter().map(|(e, _)| *e).collect();
        ignore.extend(owner);
        let step = going.length() * TICK;
        let reach = SAW_REACH[usize::from(blade.grounded)];
        if let Some(hit) = field.ball(SAW_RADIUS * reach, at.0, going, step, &ignore) {
            let direction = going.normalize_or(Vec3::NEG_Z);
            let friend = matches!(hit.what, Struck::Machine(m) if !field.roster.hostile(blade.owner, m.slot));
            if friend {
                cuts.0.push((hit.entity, SAW_REHIT));
            } else if hit.breakable() {
                cuts.0.push((hit.entity, SAW_REHIT));
                out.impact(source, &hit);
                out.hurt(blade.owner, source, &hit, spec.damage * blade.power);
                if let Struck::Machine(machine) = hit.what {
                    out.knocks.write(Knock {
                        target: hit.entity,
                        impulse: direction * kick(spec.knock, machine.mass),
                        point: hit.point,
                    });
                }
                going *= SAW_CUT_SLOWDOWN;
            } else if hit.normal.y <= SAW_STEEPEST {
                // On its rim it stays there. In the air it comes back from the ceiling as well.
                let wall = if blade.grounded {
                    hit.normal.with_y(0.0).normalize_or(-direction)
                } else {
                    hit.normal
                };
                let into = going.dot(wall);
                if into < 0.0 {
                    going = (going - 2.0 * into * wall) * SAW_BOUNCE_KEEP;
                    blade.bounces += 1;
                    out.impact(source, &hit);
                }
            }
        }
        for (mine_at, mut mine) in &mut mines {
            let close = mine_at.0.distance(at.0) < MINE_SAW_RADIUS;
            if mine.kind == ProjectileKind::Mine && mine.fuse <= 0.0 && close {
                mine.fuse = MINE_CHAIN_FUSE;
            }
        }
        velocity.0 = going;
        rotation.0 = heading(going);
    }
}

/// Keeps the number of projectiles in check: the oldest go first, mines last.
pub fn cap_projectiles(mut commands: Commands, projectiles: Query<(Entity, &Projectile)>) {
    let count = projectiles.iter().count();
    if count <= PROJECTILE_CAP {
        return;
    }
    let mut order: Vec<_> = projectiles
        .iter()
        .map(|(entity, p)| (p.kind == ProjectileKind::Mine, -p.age, entity))
        .collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, _, entity) in order.into_iter().take(count - PROJECTILE_CAP) {
        commands.entity(entity).despawn();
    }
}
