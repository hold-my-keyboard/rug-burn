//! King of the Dresser: getting into the zone in time and staying inside.

use super::options::zone_to_hold;
use super::{Brain, World};
use crate::field::Car;
use crate::pilot::{BoostWish, Wish};
use crate::roads::Mobility;
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Cars go round the zone at this share of its radius, if they can turn that tightly, and never
/// farther out than the second one: a push or a skid must not carry them over the edge.
const RING: f32 = 0.45;
const OUTER_RING: f32 = 0.6;
/// The turning circle counts at this speed, and nobody goes round faster than the second one.
const RING_SPEED: f32 = 8.0;
const RING_LIMIT: f32 = 26.0;

/// How far from the middle of a zone a car goes round.
fn ring(zone_radius: f32, mobility: &Mobility) -> f32 {
    (zone_radius * RING)
        .max(mobility.turn_radius(RING_SPEED) * 1.15)
        .min(zone_radius * OUTER_RING)
        .max(5.0)
}

impl Brain {
    /// Gets into the zone and stays there, moving if the car can turn inside of it.
    pub(super) fn capture(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let zones = &world.arena.zones;
        if zones.is_empty() {
            return Wish::stand(me.position);
        }
        // Good drivers leave early to be at the next zone first.
        let next = zones[world.state.next_zone as usize % zones.len()].position;
        let trip = if skill.hazard_sense > 0.8 {
            next.distance(me.position) / (me.top_speed * 0.5)
        } else {
            0.0
        };
        let index = zone_to_hold(world.arena, world.state, trip);
        let zone = &zones[index];
        let offset = zone.position - me.position;
        let away = offset.with_y(0.0).length();
        let level = offset.y.abs() < 5.0;
        let mobility = self.mobility().on(me.ground);
        if matches!(me.class(), VehicleClass::Tank | VehicleClass::BigRig) {
            // Too long to go round in there: they sit in the middle of it.
            if level && away < (mobility.length * 0.8).max(6.0) {
                return self.guard(me, world);
            }
            let boost = BoostWish::Handy;
            return self.travel(me, motion, zone.position, 0.0, boost, world, skill);
        }
        let radius = ring(zone.radius, &mobility);
        let pace = (mobility.bend_speed(radius) * 0.8).clamp(9.0, RING_LIMIT) * skill.pace;
        let edge = away - zone.radius * 0.75;
        if edge > 0.0 || !level {
            let boost = BoostWish::Handy;
            let mut wish = self.travel(me, motion, zone.position, 20.0, boost, world, skill);
            if level {
                // Slow enough to stay in once there.
                let brakes = mobility.usable_braking();
                let limit = (pace * pace + 2.0 * brakes * edge.max(0.0)).sqrt();
                wish.speed = wish.speed.min(limit).max(wish.least);
                if limit < mobility.top_speed * 1.3 && wish.boost == BoostWish::Handy {
                    wish.boost = BoostWish::No;
                }
            }
            return wish;
        }
        self.heading_for = None;
        self.keep_going_round(me, -offset, &mobility);
        let mut wish = self.circle(me, &mobility, zone.position, Vec3::ZERO, radius);
        wish.speed = pace;
        // Slide around the zone facing the enemy where the shell can do that.
        wish.face = self
            .gunner
            .target
            .map(|slot| self.senses.of(slot).position - me.position);
        wish
    }

    /// Which way round the zone. Turning on the ring takes a car outside, so whoever steers with
    /// wheels goes on the way it is going until something stops it. The others may dance.
    fn keep_going_round(&mut self, me: &Car, out: Vec3, mobility: &Mobility) {
        let slides = matches!(mobility.drive, DriveKind::Mecanum | DriveKind::Hover);
        if slides {
            if self.side_for <= 0.0 {
                self.side_for = self.rng.range(2.0, 5.0);
                if self.rng.unit() < 0.5 {
                    self.side = -self.side;
                }
            }
            return;
        }
        if self.pilot.stuck_for() > 0.6 && self.side_for <= 0.0 {
            // Something is in the way.
            self.side_for = 2.0;
            self.side = -self.side;
        }
        if self.side_for <= 0.0 {
            let out = out.with_y(0.0).normalize_or(Vec3::X);
            let tangent = Vec3::new(-out.z, 0.0, out.x);
            let along = me.velocity.dot(tangent) + me.forward().dot(tangent) * 4.0;
            self.side = if along >= 0.0 { 1.0 } else { -1.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::mobility;

    #[test]
    fn whoever_goes_round_a_zone_stays_inside() {
        for shell in Shell::ALL {
            if matches!(shell.class(), VehicleClass::Tank | VehicleClass::BigRig) {
                continue;
            }
            let m = mobility(shell);
            let ring = ring(22.0, &m);
            assert!(
                (5.0..14.0).contains(&ring),
                "{shell:?} goes round at {ring}"
            );
            // Room for a skid between the ring and the edge of the zone.
            assert!(22.0 - ring > m.width * 0.8, "{shell:?}: {ring}");
        }
    }
}
