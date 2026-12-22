//! The facts one decision is based on.

use super::World;
use crate::field::Car;
use crate::guns;
use crate::roads::{Mobility, Reach, ZONES};
use crate::senses::{Contact, Senses};
use crate::skill::SkillProfile;
use crate::temper::Character;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::{CRUSH_RATIO, class_factor};
use core_sim::layers::Layer;
use core_sim::prelude::*;

pub struct Situation<'a, 'w, 's> {
    pub me: &'a Car,
    pub motion: &'a VehicleState,
    pub item: &'a SecondaryState,
    pub world: &'a World<'a, 'w, 's>,
    pub senses: &'a Senses,
    pub skill: &'a SkillProfile,
    pub character: &'a Character,
    pub mobility: Mobility,
    /// Seconds to everywhere.
    pub reach: Reach,
    /// Seconds since this bot was last in each zone.
    pub since_visit: [f32; ZONES],
    /// 0 = happy to hold a position, 1 = has done nothing else for a while.
    pub bored: f32,
    /// The gun is too hot to go on firing.
    pub cooling: bool,
}

/// An enemy this bot knows about.
pub struct Foe<'a> {
    pub car: &'a Car,
    pub contact: &'a Contact,
    pub distance: f32,
    /// Seconds to drive there.
    pub seconds: f32,
    pub seen: bool,
}

impl<'a> Situation<'a, '_, '_> {
    pub fn foes(&self) -> impl Iterator<Item = Foe<'a>> + '_ {
        let field = self.world.field;
        field
            .cars
            .iter()
            .filter(|car| field.enemies(self.me, car) && self.senses.of(car.slot).on_radar())
            .map(|car| {
                let contact = self.senses.of(car.slot);
                Foe {
                    car,
                    contact,
                    distance: contact.position.distance(self.me.position),
                    seconds: self.seconds_to(contact.position),
                    seen: contact.noticed(self.skill),
                }
            })
    }

    /// Seconds to drive to a point: along the roads, or straight if there is no map.
    pub fn seconds_to(&self, point: Vec3) -> f32 {
        let straight = point.distance(self.me.position) / (self.mobility.top_speed * 0.6);
        match self.world.map.nearest(point) {
            Some(node) => self.reach.seconds(node).max(straight * 0.6),
            None => straight,
        }
    }

    /// How a duel would probably end: above 1 this bot wins.
    pub fn odds(&self, foe: &Car) -> f32 {
        odds(self.me, foe)
    }

    /// Enemies that see this bot, weighted by how near they are.
    pub fn pressure(&self) -> f32 {
        self.foes()
            .filter(|f| f.contact.clear)
            .map(|f| 1.0 / (1.0 + f.distance / 60.0))
            .sum()
    }
}

/// How far around a dropped trailer it is unpleasant.
const GUARD_RANGE: f32 = 45.0;

/// Shots each side needs to finish the other.
pub fn odds(me: &Car, foe: &Car) -> f32 {
    let bite = |by: &Car, on: &Car| {
        if !by.armed {
            return 0.0;
        }
        let spec = by.primary.spec();
        // The rail has to charge before every shot.
        let charge = if by.primary == PrimaryWeapon::RailZapper {
            spec.warm_up
        } else {
            0.0
        };
        let dps = spec.damage / (spec.interval + charge).max(0.05);
        dps * class_factor(DamageSource::Primary(by.primary), on.class())
    };
    let mine = me.life / bite(foe, me).max(0.1);
    let theirs = foe.life / bite(me, foe).max(0.1);
    mine / theirs.max(0.01)
}

/// Extra seconds per node for coming near enemies that are too strong, or into the line of fire
/// when hurt.
pub fn danger(
    world: &World,
    me: &Car,
    senses: &Senses,
    care: f32,
    skill: &SkillProfile,
) -> Vec<f32> {
    let hurt = 1.0 - me.health;
    let mut fear: Vec<(Vec3, f32, f32)> = Vec::new();
    for car in &world.field.cars {
        let contact = senses.of(car.slot);
        if !world.field.enemies(me, car) || !contact.fresh() {
            continue;
        }
        let odds = odds(me, car);
        let crushes = car.mass > me.mass * CRUSH_RATIO;
        let weight = care
            * skill.caution
            * (hurt * 1.6 + if odds < 0.7 { 0.5 } else { 0.0 } + if crushes { 0.7 } else { 0.0 });
        if weight > 0.15 {
            fear.push((
                contact.position,
                guns::reach(car.primary, car.shell).best,
                weight,
            ));
        }
    }
    for guard in &world.field.guards {
        // It shoots at whatever comes near, tired or not.
        if world.field.hostile(guard, me) && !guard.dead {
            fear.push((
                guard.position,
                GUARD_RANGE,
                care * skill.caution * (0.4 + hurt),
            ));
        }
    }
    if fear.is_empty() {
        return Vec::new();
    }
    world
        .map
        .nodes
        .iter()
        .map(|node| {
            fear.iter()
                .map(|(at, range, weight)| {
                    let share = 1.0 - node.position.distance(*at) / (range + 30.0);
                    share.max(0.0) * weight * 1.5
                })
                .sum()
        })
        .collect()
}

/// Eyes of a check for a free way above the ground, and how far below the line from one end to the
/// other the ground may lie.
const LIFT: f32 = 1.8;
const DEPTH: f32 = 4.0;
/// Units between two looks at the ground.
const LOOK_DOWN: f32 = 14.0;

/// Whether a car can drive straight from one place to another: no furniture in between, and ground
/// under the wheels all the way.
pub fn open_way(space: &SpatialQuery, from: Vec3, to: Vec3) -> bool {
    let lift = Vec3::Y * LIFT;
    if wall_between(space, from + lift, to + lift) {
        return false;
    }
    let looks = (from.distance(to) / LOOK_DOWN).ceil().clamp(1.0, 9.0) as u32;
    (1..=looks).all(|i| floor_below(space, from.lerp(to, i as f32 / looks as f32)))
}

/// Whether there is ground at about this height.
pub fn floor_below(space: &SpatialQuery, spot: Vec3) -> bool {
    let filter = SpatialQueryFilter::from_mask([Layer::World]);
    space
        .cast_ray(
            spot + Vec3::Y * LIFT,
            Dir3::NEG_Y,
            LIFT + DEPTH,
            true,
            &filter,
        )
        .is_some()
}

/// Furniture between two points. Props do not count, they can be pushed or shot.
pub fn wall_between(space: &SpatialQuery, a: Vec3, b: Vec3) -> bool {
    let offset = b - a;
    let distance = offset.length();
    let Ok(direction) = Dir3::new(offset) else {
        return false;
    };
    let filter = SpatialQueryFilter::from_mask([Layer::World]);
    space
        .cast_ray(a, direction, distance, true, &filter)
        .is_some_and(|hit| hit.normal.y < 0.6)
}
