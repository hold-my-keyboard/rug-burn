//! Ramming: what a run at somebody is worth, and driving it to the end.

use super::options::fit_to_fight;
use super::situation::{Foe, Situation, floor_below, open_way, wall_between};
use super::{Brain, World};
use crate::field::Car;
use crate::pilot::{BoostWish, Wish};
use crate::roads::Mobility;
use crate::skill::SkillProfile;
use crate::utility::{Curve, Score};
use bevy::prelude::*;
use core_sim::combat::ram_damage;
use core_sim::prelude::*;

/// Runs start no farther away than this, bumper to bumper.
const LONGEST_RUN: f32 = 80.0;
/// Shares of what the other has left that a crash has to cost: the least that is worth the dents,
/// and what is as good as it gets. Two seconds of gunfire do about a third.
const PAYS: [f32; 2] = [0.06, 0.45];
/// Quick cars without a plow only finish off who has less than this share of its health.
const WEAK: f32 = 0.35;
/// In the last stretch before the crash nothing makes the driver swerve.
const LAST_STRETCH: f32 = 20.0;
/// Whoever drives at somebody corrects all the way, so even a poor driver meets a moving target with
/// this share of the right lead. With a gun there is no correcting, see [`SkillProfile::lead`].
const LEAST_LEAD: f32 = 0.4;

/// What a run would end in.
#[derive(Clone, Copy, Debug)]
struct Crash {
    /// Shares of what the other, and this car, have left that it costs them.
    harm: f32,
    cost: f32,
    /// The other is flattened and not only pushed.
    crush: bool,
}

/// Works out a crash with the very formula of the collision. `toward` points from `me` to `foe`,
/// `run` is the free way to gather speed on, and `boost` the tank that may be used for it.
fn crash(me: &Car, foe: &Car, mobility: &Mobility, toward: Vec3, run: f32, boost: f32) -> Crash {
    let arrive = mobility.sprint(me.velocity.dot(toward).max(0.0), run, 0.0, boost);
    // Below zero it runs away.
    let coming = -foe.velocity.dot(toward);
    let closing = (arrive + coming).max(0.0);
    let brought = (arrive / (arrive + coming.max(0.0)).max(1.0)).clamp(0.0, 1.0);
    let (hit, crush) = ram_damage(&me.stats, &foe.stats, closing, brought);
    let (back, _) = ram_damage(&foe.stats, &me.stats, closing, 1.0 - brought);
    Crash {
        harm: (hit / foe.life.max(1.0)).min(1.0),
        cost: (back / me.life.max(1.0)).min(1.0),
        crush,
    }
}

fn has_plow(me: &Car) -> bool {
    me.secondary == SecondaryWeapon::RamPlow && me.equipped
}

/// How much a class likes to use its weight. Who is quick and light only does it with a plow, or to
/// finish somebody off.
fn liking(me: &Car, foe: &Car) -> f32 {
    match me.class() {
        VehicleClass::BigRig => 1.5,
        VehicleClass::Crawler => 1.35,
        VehicleClass::Tank => 1.2,
        _ if has_plow(me) => 1.15,
        VehicleClass::Muscle if foe.health < WEAK => 1.0,
        _ => 0.0,
    }
}

/// What ramming this enemy is worth.
pub fn worth(s: &Situation, foe: &Foe) -> Score {
    let nothing = Score::new(0.0);
    let (me, car) = (s.me, foe.car);
    let liking = liking(me, car);
    let offset = foe.contact.position - me.position;
    let distance = offset.with_y(0.0).length().max(0.5);
    let run = distance - me.reach() - car.reach();
    if liking <= 0.0
        || !foe.contact.clear
        || car.shielded
        || offset.y.abs() > 4.0
        || run > LONGEST_RUN
    {
        return nothing;
    }
    let toward = offset.with_y(0.0) / distance;
    let boost = if s.skill.boost > 0.3 {
        s.motion.boost
    } else {
        0.0
    };
    let crash = crash(me, car, &s.mobility, toward, run.clamp(0.0, 55.0), boost);
    // Whoever slips away sideways is hard to hit, for a tank most of all.
    let across = car.velocity.with_y(0.0).reject_from(toward).length();
    let (slow, far) = if me.class() == VehicleClass::Tank {
        (30.0, 55.0)
    } else {
        (45.0, LONGEST_RUN * 1.15)
    };
    let score = Score::new(1.3)
        .favour(liking * s.character.nerve.sqrt())
        .favour(if crash.crush { 1.25 } else { 1.0 })
        .when(
            crash.harm,
            Curve::Line {
                from: PAYS[0],
                to: PAYS[1],
            },
        )
        .times(1.0 - crash.cost * 1.5)
        // Long cars do not turn on a coin, but from far away there is time to line up.
        .when(
            me.forward().angle_between(toward),
            Curve::Line { from: 2.4, to: 0.5 },
        )
        .when(
            across,
            Curve::Line {
                from: slow,
                to: 7.0,
            },
        )
        .when(
            run,
            Curve::Line {
                from: far,
                to: far * 0.3,
            },
        )
        .times(fit_to_fight(s).max(0.6));
    // Looking for a free way costs time, so it comes last.
    if score.total() > 0.3 && !open_way(s.world.space, me.position, foe.contact.position) {
        return nothing;
    }
    score
}

impl Brain {
    /// Lines up, gathers speed, and drives through the target.
    pub(super) fn charge(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        slot: SlotId,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let Some(foe) = world.field.car(slot).copied() else {
            return Wish::stand(me.position);
        };
        let contact = *self.senses.of(slot);
        let offset = (contact.position - me.position).with_y(0.0);
        let distance = offset.length().max(0.5);
        let toward = offset / distance;
        // Meet the target where it will be, not where it is.
        let approach = (me.velocity - foe.velocity).dot(toward);
        let time = (distance / approach.max(13.0)).min(2.0);
        let lead = LEAST_LEAD + (1.0 - LEAST_LEAD) * skill.lead;
        let meeting = contact.position + foe.velocity.with_y(0.0) * time * lead;
        let aim = (meeting - me.position).with_y(0.0);
        let beyond = meeting + aim.normalize_or(toward) * 7.0;
        let run = distance - me.reach() - foe.reach();
        let lost = !contact.clear && contact.unseen > 1.0;
        // Nobody follows their prey over an edge. A wall behind it is fine, that stops both.
        let lift = Vec3::Y * 1.8;
        let safe = floor_below(world.space, beyond)
            || wall_between(world.space, meeting + lift, beyond + lift);
        if lost || !safe || !open_way(world.space, me.position, meeting) {
            let boost = BoostWish::Handy;
            return self.travel(me, motion, contact.position, 26.0, boost, world, skill);
        }
        self.heading_for = None;
        let bearing = me.forward().angle_between(aim);
        // Boost takes a car beyond its top speed, and nobody brakes on the way to a crash.
        let mut wish = Wish::go(beyond, me.top_speed * 1.6);
        wish.prey = Some(slot);
        if run < 6.0 && bearing > 1.0 && me.class() != VehicleClass::Tank {
            // Missed. Drive on, turn around with some distance, come back.
            wish.point = me.position + me.forward() * 20.0 + me.right() * self.side * 10.0;
            wish.speed = me.top_speed;
            return wish;
        }
        let tank = if skill.boost > 0.3 { motion.boost } else { 0.0 };
        let mobility = self.mobility().on(me.ground);
        let crash = crash(me, &foe, &mobility, toward, run.clamp(0.0, 55.0), tank);
        // The more there is to win, the surer the thumb.
        let sure = crash.crush && skill.boost > 0.3 || self.rng.unit() < 0.3 + skill.boost;
        if bearing < 0.22 && (2.0..65.0).contains(&run) && sure {
            wish.boost = BoostWish::Now;
        }
        wish.straight = bearing < 0.35 && run < LAST_STRETCH;
        wish
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::{car, mobility};

    /// A run of 60 units at somebody who stands still.
    fn at_rest(by: Shell, on: Shell) -> Crash {
        let (me, foe) = (car(by, Vec3::ZERO), car(on, Vec3::NEG_Z * 70.0));
        crash(&me, &foe, &mobility(by), Vec3::NEG_Z, 60.0, 0.0)
    }

    #[test]
    fn weight_decides_whether_a_run_pays() {
        for (by, on) in [
            (Shell::Longhaul, Shell::Dustmite),
            (Shell::Thimble, Shell::Dustmite),
            (Shell::Bulwark, Shell::Zipline),
        ] {
            let crash = at_rest(by, on);
            assert!(crash.crush, "{by:?} does not flatten {on:?}");
            assert!(crash.harm > PAYS[0] * 2.0, "{by:?} on {on:?}: {crash:?}");
            assert!(crash.cost < 0.2, "{by:?} on {on:?}: {crash:?}");
        }
        let hopeless = at_rest(Shell::Dustmite, Shell::Thimble);
        assert!(!hopeless.crush && hopeless.harm < PAYS[0], "{hopeless:?}");
    }

    #[test]
    fn a_target_that_runs_away_is_worth_less() {
        let me = car(Shell::Longhaul, Vec3::ZERO);
        let mut foe = car(Shell::Nightshift, Vec3::NEG_Z * 70.0);
        // Enough of it to see the difference: nobody can lose more than they have.
        foe.life = 1000.0;
        let hit = |foe: &Car| {
            let m = mobility(Shell::Longhaul);
            crash(&me, foe, &m, Vec3::NEG_Z, 60.0, 0.0).harm
        };
        let standing = hit(&foe);
        foe.velocity = Vec3::NEG_Z * 18.0;
        assert!(hit(&foe) < standing * 0.6);
        foe.velocity = Vec3::Z * 18.0;
        assert!(hit(&foe) > standing);
    }

    #[test]
    fn everybody_uses_the_weight_they_have() {
        let truck = car(Shell::Longhaul, Vec3::ZERO);
        let mut racer = car(Shell::Nightshift, Vec3::ZERO);
        let buggy = car(Shell::Dustmite, Vec3::ZERO);
        assert!(liking(&truck, &racer) > 1.0);
        racer.secondary = SecondaryWeapon::CapMines;
        let mut prey = car(Shell::Brickhouse, Vec3::ZERO);
        assert_eq!(liking(&racer, &prey), 0.0);
        prey.health = 0.2;
        assert!(liking(&racer, &prey) > 0.0, "nearly gone");
        let mut plain = buggy;
        plain.secondary = SecondaryWeapon::CapMines;
        assert_eq!(liking(&plain, &prey), 0.0);
        plain.secondary = SecondaryWeapon::RamPlow;
        assert!(liking(&plain, &prey) > 0.0, "with a plow in front");
    }
}
