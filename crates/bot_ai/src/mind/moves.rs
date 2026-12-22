//! How each goal is driven, and the way along the roads. What happens at the end of it, in a fight or
//! in the zone, has modules of its own: `duel`, `stand`, `ram`, `zone` and `race`.

use super::duel::{LEVEL, NO_SHOT};
use super::options::Goal;
use super::{Brain, World, situation};
use crate::field::Car;
use crate::pilot::{BoostWish, Wish};
use crate::roads::route_to;
use crate::route::{Progress, Route};
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Seconds between two plans for a moving destination.
const REPLAN: f32 = 0.6;
/// Seconds without work before a bot gets restless on a vantage point. With work it stays about
/// twice as long, under fire half as long.
const RESTLESS: f32 = 10.0;
/// Nobody stays in the same place for longer than this, whatever they think they are doing there.
const ROOTED: f32 = 14.0;
/// By then a trap is laid. Whoever is still there has lost the way or has nothing to lay.
const LAID: f32 = 3.0;
/// A car has arrived at a place to stay when it is closer than this share of its length.
const ARRIVED: f32 = 0.35;
/// On level ground this is close enough. A long car would shuffle about for ever otherwise.
const THERE: f32 = 0.8;

/// Whether a car of this length may stop to wait when a place is still `left` units away: within
/// `room` or a good part of its length. On a slope (`up` is the height of a unit pole on it) it drives
/// on to the place itself, ramps are for passing.
fn close_enough(length: f32, left: f32, up: f32, room: f32) -> bool {
    left < length * ARRIVED || up > LEVEL && left < room.max(length * THERE)
}

impl Brain {
    /// Turns the current goal into this tick's wish.
    pub(super) fn pursue(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let field = world.field;
        match self.goal {
            Goal::Idle => {
                let nearest = field
                    .cars
                    .iter()
                    .filter(|c| field.enemies(me, c))
                    .map(|c| self.senses.of(c.slot).position)
                    .min_by(|a, b| a.distance(me.position).total_cmp(&b.distance(me.position)));
                match nearest {
                    Some(place) => {
                        self.travel(me, motion, place, 30.0, BoostWish::No, world, skill)
                    }
                    None => Wish::stand(me.position),
                }
            }
            Goal::Roam(node) => {
                let place = self.place(world, node, me);
                self.travel(me, motion, place, 40.0, BoostWish::Handy, world, skill)
            }
            Goal::Fight(slot) | Goal::Help(slot) => self.duel(me, motion, slot, world, skill),
            Goal::Flank(slot, node) => {
                let place = self.place(world, node, me);
                if place.distance(me.position) < 14.0 {
                    return self.duel(me, motion, slot, world, skill);
                }
                self.travel(me, motion, place, 45.0, BoostWish::Handy, world, skill)
            }
            Goal::Ram(slot) => self.charge(me, motion, slot, world, skill),
            Goal::Flee(slot, node) => {
                let place = self.place(world, node, me);
                let near = field
                    .car(slot)
                    .is_some_and(|c| c.position.distance(me.position) < 28.0);
                let boost = if near && self.rng.unit() < 0.2 + skill.boost {
                    BoostWish::Now
                } else {
                    BoostWish::Handy
                };
                self.travel(me, motion, place, 50.0, boost, world, skill)
            }
            Goal::Retreat(node) | Goal::Cover(node) => {
                // Cover hides from an enemy only at the node itself.
                let place = if matches!(self.goal, Goal::Cover(_)) {
                    self.place(world, node, me)
                } else {
                    self.lay_by(world, node, me)
                };
                if self.has_come_to(me, place, 6.0) {
                    return self.guard(me, world);
                }
                self.travel(me, motion, place, 0.0, BoostWish::Handy, world, skill)
            }
            Goal::Fetch(pad) => {
                let place = field
                    .pads
                    .iter()
                    .find(|p| p.index == pad)
                    .map_or(me.position, |p| p.position);
                self.travel(me, motion, place, 45.0, BoostWish::Handy, world, skill)
            }
            Goal::Hold(node) => {
                let place = self.lay_by(world, node, me);
                let room = world
                    .map
                    .nodes
                    .get(node as usize)
                    .map_or(3.0, |spot| spot.radius.clamp(4.0, 10.0) * 0.6);
                if self.rest.1 > ROOTED {
                    // Also if something kept it from getting all the way there.
                    self.bored = 1.0;
                }
                if self.has_come_to(me, place, room) {
                    // As long as there is something to shoot at, this is the right place, and as soon
                    // as somebody shoots back it is not.
                    let work = self.gunner.target.is_some() && self.gunner.blind_for() < NO_SHOT;
                    let under_fire = self.senses.since_hurt < 1.0;
                    self.held += match (under_fire, work) {
                        (true, _) => TICK * 2.0,
                        (false, true) => TICK * 0.5,
                        (false, false) => TICK,
                    };
                    let patience = RESTLESS * self.character.care.clamp(0.6, 1.0);
                    if self.held > patience {
                        self.bored = 1.0;
                    }
                    return self.guard(me, world);
                }
                self.travel(me, motion, place, 0.0, BoostWish::No, world, skill)
            }
            Goal::Capture => self.capture(me, motion, world, skill),
            Goal::Race => self.race(me, motion, world, skill),
            Goal::Trap(node) => {
                if self.rest.1 > LAID {
                    self.bored = 1.0;
                }
                let place = self.place(world, node, me);
                self.travel(me, motion, place, 35.0, BoostWish::No, world, skill)
            }
            Goal::Errand => self.errand(me, motion, world, skill),
        }
    }

    /// Drives given roads, start to end, again and again if something goes wrong.
    fn errand(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let map = world.map;
        let end = self
            .errand
            .as_ref()
            .and_then(|roads| map.roads.get(*roads.last()? as usize))
            .map_or(me.position, |road| map.node(road.to).position);
        if self.heading_for.is_none()
            && let (Some(roads), Some(taste)) = (&self.errand, &self.taste)
        {
            let mobility = taste.mobility;
            self.route = Route::along(map, roads, me, end, 30.0, &mobility, skill.cornering);
            self.heading_for = Some((end, map.edition));
        }
        self.follow(me, motion, end, 30.0, BoostWish::Handy, world, skill)
    }

    /// Whether the car may stop here to wait at a place, or `room` units away from it.
    fn has_come_to(&self, me: &Car, place: Vec3, room: f32) -> bool {
        let left = place.distance(me.position);
        close_enough(self.mobility().length, left, me.up().y, room)
    }

    /// Where to wait at a node: beside the road, not on it.
    fn lay_by(&self, world: &World, node: NodeId, me: &Car) -> Vec3 {
        if (node as usize) < world.map.nodes.len() {
            world.map.lay_by(node, me.shell.spec().size.x * 0.5)
        } else {
            me.position
        }
    }

    fn place(&self, world: &World, node: NodeId, me: &Car) -> Vec3 {
        world
            .map
            .nodes
            .get(node as usize)
            .map_or(me.position, |n| n.position)
    }

    /// Drives to a place along the roads. `arrive` is the speed to have there.
    pub(super) fn travel(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        place: Vec3,
        arrive: f32,
        boost: BoostWish,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let left = place.distance(me.position);
        let fits = self.heading_for.is_some_and(|(to, edition)| {
            edition == world.map.edition && to.distance(place) < 5.0 + left * 0.12
        });
        if (!fits || self.route.is_empty()) && self.plan_in <= 0.0 && !self.in_the_air(me) {
            self.plan(me, &[place], arrive, world, skill);
        }
        self.follow(me, motion, place, arrive, boost, world, skill)
    }

    /// In the middle of a jump there is nothing to change any more.
    fn in_the_air(&self, me: &Car) -> bool {
        !me.grounded && self.route.committed()
    }

    /// Finds the roads through one or more places.
    pub(super) fn plan(
        &mut self,
        me: &Car,
        places: &[Vec3],
        arrive: f32,
        world: &World,
        skill: &SkillProfile,
    ) {
        self.plan_in = REPLAN;
        let (Some(taste), Some(&first), Some(&goal)) = (&self.taste, places.first(), places.last())
        else {
            return;
        };
        let map = world.map;
        self.heading_for = Some((first, map.edition));
        let mobility = taste.mobility;
        let direct = |brain: &mut Self| {
            brain.route = Route::along(map, &[], me, first, arrive, &mobility, skill.cornering);
        };
        let lift = Vec3::Y * 1.8;
        let offset = first - me.position;
        let near = offset.length() < 32.0
            && offset.y.abs() < 2.5
            && !situation::wall_between(world.space, me.position + lift, first + lift);
        if map.is_empty() || near && places.len() == 1 {
            direct(self);
            return;
        }
        let starts: Vec<(NodeId, f32)> = map
            .entries(me.position, me.forward(), |a, b| {
                situation::wall_between(world.space, a, b)
            })
            .iter()
            .map(|(n, d)| (*n, d / (mobility.top_speed * 0.5)))
            .collect();
        let now = world.field.time;
        let mut roads = Vec::new();
        let mut from = starts;
        for place in places {
            let Some(node) = map.nearest(*place) else {
                continue;
            };
            match route_to(map, &from, node, taste, now) {
                Some(mut more) => roads.append(&mut more),
                // The rest of the course can wait; the first place has to be reachable.
                None if roads.is_empty() => {
                    direct(self);
                    self.plan_in = 1.5;
                    return;
                }
                None => break,
            }
            from = vec![(node, 0.0)];
        }
        self.route = Route::along(map, &roads, me, goal, arrive, &mobility, skill.cornering);
    }

    /// Carries on along the planned way.
    pub(super) fn follow(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        place: Vec3,
        arrive: f32,
        boost: BoostWish,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let mobility = self.mobility();
        let cruise = mobility.top_speed * skill.pace;
        let tank = if skill.boost > 0.3 { motion.boost } else { 0.0 };
        let lead = self.route.follow(me, motion.speed, tank, &mobility);
        match lead.progress {
            Progress::Going => {}
            Progress::Arrived => {
                let left = place.distance(me.position);
                if arrive <= 0.5 && left < mobility.length * ARRIVED {
                    return Wish::stand(place);
                }
                return Wish::go(place, arrive.max(12.0).min(cruise));
            }
            Progress::Lost(road) => {
                if let (Some(road), Some(taste)) = (road, self.taste.as_mut()) {
                    taste.blame(road, world.field.time + 40.0);
                }
                self.heading_for = None;
                self.route = Route::default();
                self.plan_in = self.plan_in.min(0.1);
                return Wish::go(place, cruise * 0.6);
            }
        }
        Wish {
            speed: lead.fastest.min(cruise).max(lead.slowest),
            least: lead.slowest,
            straight: lead.straight,
            reverse: lead.reverse,
            boost: if lead.boost { BoostWish::Now } else { boost },
            room: lead.room,
            from: Some(lead.from),
            ..Wish::go(lead.point, cruise)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stops_to_wait_on_a_ramp() {
        for shell in [Shell::Bulwark, Shell::Thimble, Shell::Dustmite] {
            let length = shell.spec().size.z;
            let left = length * 0.7;
            assert!(close_enough(length, left, 1.0, 3.0), "{shell:?}");
            assert!(!close_enough(length, left, 0.983, 3.0), "{shell:?}");
            // Where the way ends the goal is content, or the car would stand there and wait to
            // arrive.
            assert!(close_enough(length, length * ARRIVED * 0.99, 0.9, 3.0));
        }
    }
}
