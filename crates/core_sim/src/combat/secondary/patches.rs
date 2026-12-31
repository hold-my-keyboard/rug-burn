//! Glue and oil: a glob out of the rear nozzle, then a puddle that lies there for a while.
//! Glue holds, oil slides, and oil burns.

use super::super::blast::ignite_patch;
use super::super::effects::{Afflict, Affliction, Effects};
use super::super::field::{Field, Loose, Struck};
use super::super::projectiles::{heading, launch};
use super::super::status::on_the_beat;
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::FxCue;
use crate::layers::ground_filter;
use crate::loadout::SecondaryWeapon;
use crate::modes::MatchEntity;
use crate::surface::GroundSurface;
use crate::units::TICK;
use crate::vehicle::{Vehicle, Wheels};
use avian3d::prelude::*;
use bevy::prelude::*;

fn item_of(kind: ProjectileKind) -> SecondaryWeapon {
    if kind == ProjectileKind::OilGlob {
        SecondaryWeapon::OilDispenser
    } else {
        SecondaryWeapon::GlueDispenser
    }
}

pub fn spray(
    commands: &mut Commands,
    user: &User,
    kind: ProjectileKind,
    out: &mut Effects,
) -> bool {
    let from = user.at(user.vehicle.spec().rear_mount);
    let back = -user.forward();
    let speed = item_of(kind).spec().speed;
    let velocity = user.machine.velocity * GLOB_CARRY + back * speed + Vec3::Y * GLOB_LIFT;
    if user.decides {
        let glob = Projectile::new(kind, user.machine.slot, user.power);
        launch(commands, glob, from, velocity);
    }
    out.fx.write(FxCue::Fired {
        slot: user.machine.slot,
        weapon: DamageSource::Secondary(item_of(kind)),
        muzzle: from,
        direction: back,
    });
    true
}

pub fn fly_globs(
    mut commands: Commands,
    field: Field,
    mut globs: Query<
        (
            Entity,
            &Projectile,
            &Position,
            &mut Rotation,
            &mut LinearVelocity,
        ),
        Loose,
    >,
    patches: Query<(Entity, &GroundPatch)>,
    mut out: Effects,
) {
    for (entity, glob, at, mut rotation, mut velocity) in &mut globs {
        let surface = match glob.kind {
            ProjectileKind::GlueGlob => GroundSurface::Glue,
            ProjectileKind::OilGlob => GroundSurface::Oil,
            _ => continue,
        };
        velocity.0.y -= SHELL_GRAVITY * TICK;
        rotation.0 = heading(velocity.0);
        let own = field.vehicle_of(glob.owner).map(|m| m.entity);
        let step = velocity.0.length() * TICK;
        let Some(hit) = field.ray(at.0, velocity.0, step, own.as_slice()) else {
            if glob.age > SHELL_LIFE {
                commands.entity(entity).despawn();
            }
            continue;
        };
        let source = DamageSource::Secondary(item_of(glob.kind));
        out.impact(source, &hit);
        if let Struck::Machine(machine) = hit.what {
            // A face full of it.
            out.afflictions.write(Afflict {
                target: machine.entity,
                by: Some(glob.owner),
                what: if surface == GroundSurface::Oil {
                    Affliction::Oil(GLOB_HIT_SECONDS)
                } else {
                    Affliction::Glue(GLOB_HIT_SECONDS)
                },
            });
        } else if hit.normal.y < 0.5 {
            // Runs down the wall.
            velocity.0 = Vec3::Y * velocity.0.y.min(0.0) + hit.normal * 2.0;
            continue;
        }
        commands.entity(entity).despawn();
        let below = field.space().cast_ray(
            hit.point + Vec3::Y,
            Dir3::NEG_Y,
            12.0,
            true,
            &ground_filter(),
        );
        let Some(below) = below else {
            continue;
        };
        lay(
            &mut commands,
            glob,
            surface,
            hit.point + Vec3::Y * (1.0 - below.distance),
            below.normal,
            &patches,
            &mut out,
        );
    }
}

fn lay(
    commands: &mut Commands,
    glob: &Projectile,
    surface: GroundSurface,
    point: Vec3,
    normal: Vec3,
    patches: &Query<(Entity, &GroundPatch)>,
    out: &mut Effects,
) {
    let spec = item_of(glob.kind).spec();
    let radius = if glob.power >= SUPER_POWER {
        spec.radius * SUPER_SIZE
    } else {
        spec.radius
    };
    let mut mine: Vec<(f32, Entity)> = patches
        .iter()
        .filter(|(_, p)| p.owner == glob.owner)
        .map(|(entity, p)| (p.time_left, entity))
        .collect();
    if mine.len() >= PATCH_LIMIT {
        mine.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        commands.entity(mine[0].1).despawn();
    }
    let rotation = Quat::from_rotation_arc(Vec3::Y, normal);
    commands.spawn((
        Name::new(format!("{surface:?} of #{}", glob.owner.0)),
        GroundPatch {
            surface,
            owner: glob.owner,
            radius,
            time_left: spec.life,
            burning: 0.0,
            lit_by: None,
        },
        Position(point),
        Rotation(rotation),
        Transform::from_translation(point).with_rotation(rotation),
        MatchEntity,
    ));
    out.fx.write(FxCue::PatchLaid {
        surface,
        point,
        radius,
    });
}

/// Puddles act on whoever has a wheel in them, burn, spread their fire and dry up.
pub fn tend_patches(
    mut commands: Commands,
    time: Res<Time>,
    mut patches: Query<(Entity, &Position, &mut GroundPatch), Loose>,
    vehicles: Query<(Entity, &Vehicle, &Wheels, &Status, &Health)>,
    mut out: Effects,
) {
    let burning: Vec<(Vec3, f32, Option<crate::vehicle::SlotId>)> = patches
        .iter()
        .filter(|(_, _, p)| (0.0..OIL_FIRE_SECONDS - OIL_SPREAD_DELAY).contains(&p.burning))
        .filter(|(_, _, p)| p.burning > 0.0)
        .map(|(_, at, p)| (at.0, p.radius, p.lit_by))
        .collect();
    let bite = on_the_beat(&time, BURN_PULSE);
    for (entity, at, mut patch) in &mut patches {
        patch.time_left -= TICK;
        if patch.time_left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        for (fire, reach, by) in &burning {
            if fire.distance(at.0) < reach + patch.radius {
                ignite_patch(&mut patch, *by, at.0, &mut out.fx);
            }
        }
        let bites = bite && patch.burning > 0.0;
        patch.burning = (patch.burning - TICK).max(0.0);
        for (car, vehicle, wheels, status, health) in &vehicles {
            let count = vehicle.spec().wheels.len();
            let inside = wheels.each[..count].iter().any(|w| {
                let offset = w.point - at.0;
                w.contact && offset.xz().length() < patch.radius && offset.y.abs() < PATCH_HEIGHT
            });
            if !inside || !health.alive() {
                continue;
            }
            if status.burning > 0.0 {
                ignite_patch(&mut patch, status.burned_by, at.0, &mut out.fx);
            }
            let mut put = |by, what| {
                out.afflictions.write(Afflict {
                    target: car,
                    by,
                    what,
                });
            };
            if patch.burning > 0.0 {
                put(patch.lit_by, Affliction::Burn(OIL_BURN_SECONDS));
            }
            match patch.surface {
                GroundSurface::Glue => put(Some(patch.owner), Affliction::Glue(PATCH_LINGER)),
                _ => put(Some(patch.owner), Affliction::Oil(PATCH_LINGER)),
            }
            if bites {
                out.damage.write(DealDamage {
                    target: car,
                    from: patch.lit_by,
                    source: DamageSource::Fire,
                    amount: (OIL_FIRE_DPS - BURN_DPS) * BURN_PULSE,
                    point: at.0,
                    direction: Vec3::Y,
                });
            }
        }
    }
}
