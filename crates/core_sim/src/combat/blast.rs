//! Explosions and shoves: damage that fades with distance and cover, and the push that goes with it.

use super::effects::Effects;
use super::field::{Field, Loose};
use super::tuning::*;
use super::types::*;
use crate::arena::PropId;
use crate::fx::FxCue;
use crate::stats::VehicleStats;
use crate::surface::GroundSurface;
use crate::units::TICK;
use crate::vehicle::SlotId;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Something goes off. Shells, missiles and mines write these, and arena hazards may too.
/// Handled in the same tick if written before or in
/// [`SimSet::Projectiles`](crate::schedule::SimSet::Projectiles).
#[derive(Message, Clone, Copy, Debug)]
pub struct Blast {
    pub point: Vec3,
    pub radius: f32,
    /// Damage at the centre.
    pub damage: f32,
    pub source: DamageSource,
    pub from: Option<SlotId>,
    /// Multiplier on the push.
    pub kick: f32,
    /// Sets oil in reach alight.
    pub ignite: bool,
    /// What it hit head-on: takes the full damage.
    pub direct: Option<Entity>,
}

/// A push on a body, applied before the physics step of the same tick.
#[derive(Message, Clone, Copy, Debug)]
pub struct Knock {
    pub target: Entity,
    /// Momentum in mass times units/s. See [`kick`].
    pub impulse: Vec3,
    /// Where it pushes. Off-centre pushes also spin the body, a little.
    pub point: Vec3,
}

/// Momentum for a speed kick of `speed` on a car of middling weight. Light things fly further,
/// heavy ones shrug: the kick goes with the square root of the mass.
pub fn kick(speed: f32, mass: f32) -> f32 {
    speed * (KICK_MASS * mass).sqrt()
}

/// Turns [`Knock`]s into speed. Limits keep a pile-up of explosions from launching anybody into
/// orbit, and a car that is shot at on the road.
pub fn apply_knocks(
    mut knocks: MessageReader<Knock>,
    mut bodies: Query<(Forces, &ComputedMass, Option<&VehicleStats>)>,
) {
    for knock in knocks.read() {
        if !knock.impulse.is_finite() || !knock.point.is_finite() {
            continue;
        }
        let Ok((mut forces, mass, car)) = bodies.get_mut(knock.target) else {
            continue;
        };
        let (kind, bounce) = car.map_or((1, 1.0), |car| (0, car.bounce));
        let limit = KNOCK_MAX_SPEED[kind] * mass.value();
        let impulse = (knock.impulse * bounce).clamp_length_max(limit);
        let before = forces.angular_velocity();
        forces.apply_linear_impulse_at_point(impulse, knock.point);
        let spin = (forces.angular_velocity() - before) * KNOCK_LEVER[kind];
        *forces.angular_velocity_mut() = before + spin.clamp_length_max(KNOCK_MAX_SPIN[kind]);
    }
}

pub fn explode(
    mut commands: Commands,
    field: Field,
    mut blasts: MessageReader<Blast>,
    mut flung: Query<&mut Flung>,
    mut mines: Query<(&Position, &mut Projectile), Loose>,
    mut patches: Query<(&Position, &mut GroundPatch), Loose>,
    mut out: Effects,
) {
    for blast in blasts.read() {
        out.fx.write(FxCue::Explosion {
            source: blast.source,
            point: blast.point,
            radius: blast.radius,
        });
        for victim in field.machines() {
            let direct = blast.direct == Some(victim.entity);
            let near = victim.nearest(blast.point);
            let distance = near.distance(blast.point);
            if !direct && distance >= blast.radius {
                continue;
            }
            if !field.roster.can_hurt(blast.from, victim.slot) {
                continue;
            }
            let share = if direct {
                1.0
            } else {
                (1.0 - distance / blast.radius) * field.exposure(blast.point, &victim)
            };
            if share <= 0.0 {
                continue;
            }
            let away = (victim.center() - blast.point).normalize_or(Vec3::Y);
            let own = blast.from == Some(victim.slot);
            if blast.damage > 0.0 {
                out.damage.write(DealDamage {
                    target: victim.entity,
                    from: blast.from,
                    source: blast.source,
                    amount: blast.damage * share * if own { BLAST_SELF } else { 1.0 },
                    point: near,
                    direction: away,
                });
            }
            if blast.kick > 0.0 {
                out.knocks.write(Knock {
                    target: victim.entity,
                    impulse: lifted(away) * kick(BLAST_KICK * share * blast.kick, victim.mass),
                    point: near,
                });
            }
        }
        for (entity, at, mass, breaks) in field.props() {
            let offset = at - blast.point;
            let distance = offset.length();
            if distance >= blast.radius {
                continue;
            }
            let share = 1.0 - distance / blast.radius;
            let away = offset.normalize_or(Vec3::Y);
            if breaks && blast.damage > 0.0 {
                out.damage.write(DealDamage {
                    target: entity,
                    from: blast.from,
                    source: blast.source,
                    amount: blast.damage * share,
                    point: at,
                    direction: away,
                });
            }
            out.knocks.write(Knock {
                target: entity,
                impulse: lifted(away) * kick(BLAST_TOSS * share * blast.kick, mass),
                point: at,
            });
            if let Some(by) = blast.from {
                mark_flung(&mut commands, &mut flung, entity, by);
            }
        }
        for (at, mut mine) in &mut mines {
            let near = at.0.distance(blast.point) < blast.radius * MINE_CHAIN_REACH;
            if mine.kind == ProjectileKind::Mine && mine.fuse <= 0.0 && near {
                mine.fuse = MINE_CHAIN_FUSE;
            }
        }
        if blast.ignite {
            for (at, mut patch) in &mut patches {
                if at.0.distance(blast.point) < blast.radius + patch.radius {
                    ignite_patch(&mut patch, blast.from, at.0, &mut out.fx);
                }
            }
        }
    }
}

/// Explosions throw things up as well as away.
fn lifted(away: Vec3) -> Vec3 {
    Vec3::new(away.x, away.y.max(0.0) + BLAST_LIFT, away.z).normalize_or(Vec3::Y)
}

/// Whoever set a prop in motion gets the credit for what it hits.
pub fn mark_flung(
    commands: &mut Commands,
    flung: &mut Query<&mut Flung>,
    prop: Entity,
    by: SlotId,
) {
    let mark = Flung {
        by,
        left: FLUNG_SECONDS,
    };
    match flung.get_mut(prop) {
        Ok(mut old) => *old = mark,
        Err(_) => {
            commands.entity(prop).try_insert(mark);
        }
    }
}

pub fn tick_flung(mut props: Query<&mut Flung, With<PropId>>) {
    for mut mark in &mut props {
        if mark.left > 0.0 {
            mark.left = (mark.left - TICK).max(0.0);
        }
    }
}

/// Sets an oil puddle alight. Glue does not burn.
pub fn ignite_patch(
    patch: &mut GroundPatch,
    by: Option<SlotId>,
    point: Vec3,
    fx: &mut MessageWriter<FxCue>,
) {
    if patch.surface != GroundSurface::Oil || patch.burning > 0.0 {
        return;
    }
    patch.burning = OIL_FIRE_SECONDS;
    patch.time_left = OIL_FIRE_SECONDS;
    patch.lit_by = by.or(Some(patch.owner));
    fx.write(FxCue::PatchIgnited {
        point,
        radius: patch.radius,
    });
}
