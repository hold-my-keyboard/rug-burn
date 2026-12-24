//! Race-to-Kill: the course first, everything else on the way.

use super::situation::open_way;
use super::{Brain, World};
use crate::field::Car;
use crate::pilot::{BoostWish, Wish};
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::arena::Checkpoint;
use core_sim::prelude::*;

/// Gates planned ahead: enough to take a bend at a gate with the next one in mind.
const LOOK_AHEAD: usize = 3;
/// The point aimed at lies this far behind the gate, so it is crossed and not only touched.
const THROUGH: f32 = 7.0;
/// A car this close to its gate and already behind the line has driven past the posts. It goes back
/// to a point this far before the gate and comes again.
const MISSED: f32 = 50.0;
const RUN_IN: f32 = 14.0;
/// Beside the posts it goes on back until it is this far before the line.
const CLEAR_OF_IT: f32 = 6.0;

/// Whether a car at `at` went by the gate, on the same level, without going through.
fn missed(gate: &Checkpoint, at: Vec3) -> bool {
    let forward = gate.forward.with_y(0.0).normalize_or_zero();
    let offset = at - gate.position;
    let along = offset.dot(forward);
    let aside = (offset.with_y(0.0) - forward * along).length();
    offset.length() < MISSED
        && offset.y.abs() < 3.0
        && (along > 0.5 || along > -CLEAR_OF_IT && aside > gate.half_width)
}

impl Brain {
    pub(super) fn race(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let gates = &world.arena.checkpoints;
        if gates.is_empty() {
            return Wish::stand(me.position);
        }
        let next = world.score.gate as usize % gates.len();
        let past = |index: usize| {
            let gate = &gates[index % gates.len()];
            gate.position + gate.forward.with_y(0.0).normalize_or_zero() * THROUGH
        };
        let gate = &gates[next];
        if missed(gate, me.position) {
            let before = gate.position - gate.forward.with_y(0.0).normalize_or_zero() * RUN_IN;
            if open_way(world.space, me.position, before) {
                // The road map leads to the gate, but not around its posts.
                self.heading_for = None;
                return Wish::go(before, me.top_speed * 0.6);
            }
        }
        let place = past(next);
        let fits = self
            .heading_for
            .is_some_and(|(to, edition)| edition == world.map.edition && to.distance(place) < 1.0);
        let flying = !me.grounded && self.route.committed();
        if (!fits || self.route.is_empty()) && self.plan_in <= 0.0 && !flying {
            let places: Vec<Vec3> = (0..LOOK_AHEAD.min(gates.len()))
                .map(|i| past(next + i))
                .collect();
            self.plan(me, &places, 40.0, world, skill);
            // A new gate must not have to wait.
            self.plan_in = 0.25;
        }
        self.follow(me, motion, place, 40.0, BoostWish::Handy, world, skill)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gate_that_was_missed_is_noticed() {
        let gate = Checkpoint {
            position: Vec3::ZERO,
            forward: Vec3::X,
            half_width: 10.0,
        };
        let missed = |x: f32, y: f32, z: f32| missed(&gate, Vec3::new(x, y, z));
        assert!(!missed(-20.0, 0.0, 0.0), "still ahead");
        assert!(!missed(-3.0, 0.0, 4.0), "between the posts, about to cross");
        assert!(missed(8.0, 0.0, 18.0), "past the post");
        assert!(missed(-2.0, 0.0, 18.0), "beside the post, on the way back");
        assert!(!missed(-9.0, 0.0, 18.0), "far enough back to try again");
        // On the far side of the room the course may well lead round from behind.
        assert!(!missed(120.0, 0.0, 0.0));
        assert!(!missed(8.0, 30.0, 0.0), "a level above");
    }
}
