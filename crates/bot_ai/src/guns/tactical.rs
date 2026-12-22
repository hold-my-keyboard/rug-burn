//! When to use the tactical item. Each kind has its own good moments; a poor driver misses most of
//! them.

use crate::field::{Car, Field, Puddle};
use crate::senses::Senses;
use crate::skill::SkillProfile;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::MISSILE_CLIMB;
use core_sim::layers::ground_filter;
use core_sim::prelude::*;

/// Seconds between two thoughts about the item.
const RETHINK: f32 = 0.35;
/// Seconds the button is held down for one use.
const PRESS: f32 = 0.1;
/// Missiles need this much free way ahead and up to get out of the rack.
const LAUNCH_ROOM: f32 = 16.0;
/// Distances between which a missile is worth it: closer ones fly past, farther ones get lost.
const MISSILE_RANGE: std::ops::Range<f32> = 28.0..210.0;
/// Seconds before a missile hits at which a pulse still blinds it.
const LAST_MOMENT: f32 = 0.9;
/// Seconds before a crash at which the plow has to come out, and the farthest that may be.
const PLOW_OUT: f32 = 0.22;
const PLOW_EARLY: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Tactical {
    wait: f32,
    press: f32,
}

/// What the item's moment depends on.
pub struct Moment<'a> {
    pub me: &'a Car,
    pub item: &'a SecondaryState,
    /// Laying traps here is part of the plan.
    pub trap_here: bool,
    /// Standing where everybody else wants to be, like the capture zone.
    pub on_prized_ground: bool,
    /// Just driving into the car being hunted.
    pub ramming: bool,
}

/// Decides about `fire_secondary` for this tick.
pub fn tactical(
    state: &mut Tactical,
    moment: &Moment,
    senses: &Senses,
    skill: &SkillProfile,
    field: &Field,
    space: &SpatialQuery,
    rng: &mut SimRng,
) -> bool {
    if state.press > 0.0 {
        state.press -= TICK;
        return true;
    }
    state.wait -= TICK;
    if state.wait > 0.0 {
        return false;
    }
    // Just before a crash there is no time to think it over.
    let calm = if moment.ramming { 0.25 } else { 1.0 };
    state.wait = RETHINK * calm * rng.range(0.7, 1.3);
    let (me, item) = (moment.me, moment.item);
    if item.ammo == 0 || item.cooldown > 0.0 || !me.equipped || me.stunned {
        return false;
    }
    let good = match me.secondary {
        SecondaryWeapon::HomingMissiles => missiles(moment, senses, skill, field, space),
        SecondaryWeapon::CapMines => {
            behind_me(moment, senses, field, 45.0)
                || moment.trap_here
                || moment.on_prized_ground && item.ammo > 1 && !mined(field, me)
        }
        SecondaryWeapon::GlueDispenser | SecondaryWeapon::OilDispenser => {
            behind_me(moment, senses, field, 38.0)
                || moment.trap_here && item.ammo > 1
                || lights_up(moment, senses, field)
        }
        SecondaryWeapon::EmpShock => pulse(moment, skill, field),
        SecondaryWeapon::RamPlow => shove(moment, field),
        SecondaryWeapon::SentryTrailer => sentry(moment, senses, field),
    };
    if good && rng.unit() < skill.tactical {
        state.press = PRESS;
        return true;
    }
    false
}

fn missiles(
    moment: &Moment,
    senses: &Senses,
    skill: &SkillProfile,
    field: &Field,
    space: &SpatialQuery,
) -> bool {
    let me = moment.me;
    let Some(locked) = moment.item.lock.and_then(|slot| field.car(slot)) else {
        return false;
    };
    let offset = locked.position - me.position;
    // The best wait until the other has no boost left to jink with, unless there is plenty.
    let quick = locked.class() == VehicleClass::Buggy && locked.speed() > locked.top_speed * 0.8;
    let patient = skill.tactical < 0.9 || !quick || moment.item.ammo > 2;
    moment.item.lock_progress >= 1.0
        && field.enemies(me, locked)
        && !locked.shielded
        && senses.of(locked.slot).clear
        && MISSILE_RANGE.contains(&offset.length())
        && patient
        && room_to_launch(me, offset, space)
}

/// Below a shelf or the bed a missile climbs straight into the ceiling.
fn room_to_launch(me: &Car, toward: Vec3, space: &SpatialQuery) -> bool {
    let level = toward.with_y(0.0).normalize_or(me.forward());
    let rack = me.position + me.rotation * (me.shell.spec().rack_mount + Vec3::Y * 0.8);
    let Ok(climb) = Dir3::new(level + Vec3::Y * MISSILE_CLIMB) else {
        return false;
    };
    let filter = ground_filter().with_excluded_entities([me.entity]);
    space
        .cast_ray(rack, climb, LAUNCH_ROOM, true, &filter)
        .is_none()
}

/// Somebody is chasing: they are behind, near, and coming.
fn behind_me(moment: &Moment, senses: &Senses, field: &Field, range: f32) -> bool {
    let me = moment.me;
    if me.speed() < 12.0 {
        return false;
    }
    field.cars.iter().any(|car| {
        if !field.enemies(me, car) || !senses.of(car.slot).fresh() {
            return false;
        }
        let offset = car.position - me.position;
        let distance = offset.length();
        let behind = offset.dot(me.forward()) < -0.75 * distance;
        let coming = car.velocity.dot(-offset) > 0.6 * car.speed() * distance;
        behind && coming && (8.0..range).contains(&distance) && offset.y.abs() < 6.0
    })
}

/// Enough mines of this driver lie here already.
fn mined(field: &Field, me: &Car) -> bool {
    field
        .shots
        .iter()
        .filter(|s| s.kind == ProjectileKind::Mine && s.owner == me.slot)
        .filter(|s| s.position.distance(me.position) < 20.0)
        .count()
        >= 2
}

/// Oil and a torch: spill it when somebody is right behind, the next flame does the rest.
fn lights_up(moment: &Moment, senses: &Senses, field: &Field) -> bool {
    let me = moment.me;
    let arsonist =
        me.secondary == SecondaryWeapon::OilDispenser && me.primary == PrimaryWeapon::Torch;
    let puddle = |p: &Puddle| p.owner == me.slot && p.position.distance(me.position) < 25.0;
    arsonist
        && !field.puddles.iter().any(puddle)
        && field.cars.iter().any(|car| {
            let offset = car.position - me.position;
            field.enemies(me, car)
                && senses.of(car.slot).clear
                && offset.length() < 22.0
                && offset.dot(me.forward()) < 0.0
        })
}

fn pulse(moment: &Moment, skill: &SkillProfile, field: &Field) -> bool {
    let me = moment.me;
    let radius = SecondaryWeapon::EmpShock.spec().radius;
    // Good drivers save themselves from a missile with it.
    let hunted = field.shots.iter().any(|shot| {
        let offset = me.middle() - shot.position;
        shot.kind == ProjectileKind::Missile
            && shot.target == Some(me.slot)
            && offset.length() < radius * 0.95
            && offset.length() < shot.velocity.length() * LAST_MOMENT
    });
    if hunted && skill.dodge > 0.5 {
        return true;
    }
    let (mut foes, mut friends) = (0.0, 0.0);
    for car in &field.cars {
        if car.slot == me.slot || me.position.distance(car.position) > radius * 0.75 {
            continue;
        }
        if field.enemies(me, car) {
            // Stunning a heavy gun is worth more than stunning a buggy.
            foes += if car.stunned || car.shielded {
                0.0
            } else if car.mass > 100.0 {
                1.5
            } else {
                1.0
            };
        } else {
            friends += 1.0;
        }
    }
    foes > friends && foes >= if moment.item.ammo > 1 { 1.0 } else { 1.5 }
        || foes >= 1.0 && me.health < 0.4
}

fn shove(moment: &Moment, field: &Field) -> bool {
    let me = moment.me;
    let reach = me.shell.spec().size.z * 0.5 + SecondaryWeapon::RamPlow.spec().range * 0.8;
    field.cars.iter().any(|car| {
        let offset = car.position - me.position;
        let distance = offset.length();
        // The plow has to be out when the two meet.
        let closing = (me.velocity - car.velocity).dot(offset) / distance.max(0.5);
        let early = if moment.ramming {
            (closing * PLOW_OUT).clamp(0.0, PLOW_EARLY)
        } else {
            0.0
        };
        field.enemies(me, car)
            && !car.shielded
            && distance < reach + early + car.reach() * 0.7
            && offset.dot(me.forward()) > 0.85 * distance
            && (moment.ramming || me.speed() > 8.0 || car.speed() < 10.0)
    })
}

fn sentry(moment: &Moment, senses: &Senses, field: &Field) -> bool {
    let me = moment.me;
    let range = SecondaryWeapon::SentryTrailer.spec().radius;
    let near = field
        .cars
        .iter()
        .filter(|c| field.enemies(me, c) && senses.of(c.slot).clear)
        .filter(|c| c.position.distance(me.position) < range * 0.8)
        .count();
    near >= 2 || near >= 1 && (moment.trap_here || moment.on_prized_ground || me.health < 0.6)
}
