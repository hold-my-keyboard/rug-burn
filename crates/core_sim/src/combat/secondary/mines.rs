//! Cap mines: dropped behind the car, armed after a moment, beep when somebody comes near.

use super::super::blast::Blast;
use super::super::effects::Effects;
use super::super::field::{Field, Loose};
use super::super::projectiles::launch;
use super::super::status::beats;
use super::super::tuning::*;
use super::super::types::*;
use super::User;
use crate::fx::FxCue;
use crate::layers::ground_filter;
use crate::loadout::SecondaryWeapon;
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::prelude::*;

const SOURCE: DamageSource = DamageSource::Secondary(SecondaryWeapon::CapMines);

pub fn drop(
    commands: &mut Commands,
    user: &User,
    others: &Query<(Entity, &Position, &mut Projectile), Loose>,
    out: &mut Effects,
) -> bool {
    let slot = user.machine.slot;
    // The oldest of mine makes room for a new one.
    let mut mine: Vec<(f32, Entity)> = others
        .iter()
        .filter(|(_, _, p)| p.kind == ProjectileKind::Mine && p.owner == slot)
        .map(|(entity, _, p)| (p.age, entity))
        .collect();
    if user.decides && mine.len() >= MINE_LIMIT {
        mine.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        commands.entity(mine[0].1).despawn();
    }
    let from = user.at(user.vehicle.spec().rear_mount);
    let back = -user.forward();
    let velocity = user.machine.velocity * MINE_CARRY + back * MINE_TOSS + Vec3::Y * 5.0;
    if user.decides {
        let mine = Projectile::new(ProjectileKind::Mine, slot, user.power);
        // Supercharged, three at a time across the whole road.
        let side = user.machine.rotation * Vec3::X * MINE_TOSS * 1.6;
        let ways: &[f32] = if user.supercharged {
            &[-1.0, 0.0, 1.0]
        } else {
            &[0.0]
        };
        for way in ways {
            launch(commands, mine, from, velocity + side * *way);
        }
    }
    out.fx.write(FxCue::Fired {
        slot,
        weapon: SOURCE,
        muzzle: from,
        direction: back,
    });
    true
}

pub fn tend(
    mut commands: Commands,
    field: Field,
    mut mines: Query<
        (
            Entity,
            &mut Projectile,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
        ),
        Loose,
    >,
    mut blasts: MessageWriter<Blast>,
    mut out: Effects,
) {
    let spec = SecondaryWeapon::CapMines.spec();
    let ground = ground_filter();
    for (entity, mut mine, mut at, mut rotation, mut velocity) in &mut mines {
        if mine.kind != ProjectileKind::Mine {
            continue;
        }
        if mine.age >= spec.life {
            commands.entity(entity).despawn();
            continue;
        }
        if !mine.grounded {
            velocity.0.y -= SHELL_GRAVITY * TICK;
            let step = velocity.0 * TICK;
            let Ok((along, length)) = Dir3::new_and_length(step) else {
                continue;
            };
            let hit = field.space().cast_ray(at.0, along, length, true, &ground);
            if let Some(hit) = hit {
                if hit.normal.y > 0.5 {
                    at.0 += along * hit.distance;
                    rotation.0 = Quat::from_rotation_arc(Vec3::Y, hit.normal);
                    velocity.0 = Vec3::ZERO;
                    mine.grounded = true;
                } else {
                    // Slides down whatever it was thrown against.
                    velocity.0 = Vec3::Y * velocity.0.y.min(0.0);
                }
            }
        } else if beats(mine.age, 0.5) {
            // The block it lay on may have been driven away.
            let below =
                field
                    .space()
                    .cast_ray(at.0 + Vec3::Y * 0.5, Dir3::NEG_Y, 1.5, true, &ground);
            mine.grounded = below.is_some();
        }

        if !mine.armed && mine.grounded && mine.age >= MINE_ARM_TIME {
            mine.armed = true;
            out.fx.write(FxCue::MineArmed { point: at.0 });
        }
        if mine.fuse > 0.0 {
            mine.fuse -= TICK;
            if mine.fuse <= 0.0 {
                blasts.write(Blast {
                    point: at.0 + Vec3::Y * 0.4,
                    radius: spec.radius,
                    damage: spec.damage * mine.power,
                    source: SOURCE,
                    from: Some(mine.owner),
                    kick: MINE_KICK,
                    ignite: true,
                    direct: None,
                });
                commands.entity(entity).despawn();
            }
            continue;
        }
        if !mine.armed {
            continue;
        }
        let nearest = field
            .enemies(mine.owner)
            .filter(|m| !m.sentry)
            .map(|m| m.distance(at.0))
            .fold(f32::INFINITY, f32::min);
        if nearest < MINE_TRIGGER {
            mine.fuse = MINE_FUSE;
            out.fx.write(FxCue::MineBeep { point: at.0 });
        } else if nearest < MINE_WARNING && beats(mine.age, MINE_BEEP_PERIOD) {
            out.fx.write(FxCue::MineBeep { point: at.0 });
        }
    }
}
