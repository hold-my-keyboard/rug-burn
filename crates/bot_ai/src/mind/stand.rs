//! Standing and shooting: tanks and rail guns, with the armour to the front, and never for long in
//! the same spot.

use super::situation::open_way;
use super::{Brain, World};
use crate::field::Car;
use crate::pilot::Wish;
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Seconds after which even a tank with a good shot moves to another spot. A standing target is an
/// easy one.
const SCOOT: f32 = 4.0;
/// Length of such a move, and the longest time it may take.
const SHIFT: f32 = 22.0;
const SHIFT_SECONDS: f32 = 3.0;
/// Farther away than this share of the best distance, a tank comes closer with every move.
const CLOSER: f32 = 0.6;

impl Brain {
    /// Shoots at somebody in sight and shifts the position every few seconds, towards the target
    /// while it is far away. `best` is the distance this gun likes.
    pub(super) fn stand_off(
        &mut self,
        me: &Car,
        foe: &Car,
        distance: f32,
        best: f32,
        world: &World,
        skill: &SkillProfile,
    ) -> Wish {
        let offset = foe.position - me.position;
        let toward = offset.with_y(0.0).normalize_or(me.forward());
        self.heading_for = None;
        let behind = me.position - toward * 18.0;
        if distance < 26.0 && foe.speed() > 15.0 && open_way(world.space, me.position, behind) {
            // Somebody circles inside the turret's reach: back off to keep them in front.
            let mut wish = Wish::go(behind, 30.0);
            wish.reverse = true;
            return wish;
        }
        if let Some((place, left)) = self.shift {
            let there = (place - me.position).with_y(0.0).length() < 5.0;
            if there || left <= 0.0 || self.pilot.stuck_for() > 0.6 {
                self.shift = None;
                self.rest = (me.position, 0.0);
            } else {
                self.shift = Some((place, left - TICK));
                let mut wish = Wish::go(place, me.top_speed * 0.8);
                wish.face = Some(offset);
                return wish;
            }
        }
        // Whoever is hit moves as soon as they have noticed.
        let hit = self.senses.since_hurt < 1.0 && self.rest.1 > skill.reaction * 3.0;
        let far = distance > best * CLOSER;
        if hit || self.rest.1 > SCOOT || far && self.rest.1 > SCOOT * 0.25 {
            self.side = -self.side;
            self.shift = self
                .next_spot(me, toward, far, world)
                .map(|place| (place, SHIFT_SECONDS));
            if self.shift.is_none() {
                // Nowhere to go from here. Look again in a moment.
                self.rest.1 = 0.0;
            }
        }
        Wish {
            face: Some(offset),
            ..Wish::stand(me.position)
        }
    }

    /// The next place to shoot from: to one side, and towards the target if that is far.
    fn next_spot(&self, me: &Car, toward: Vec3, far: bool, world: &World) -> Option<Vec3> {
        let side = Vec3::new(-toward.z, 0.0, toward.x) * self.side;
        let ahead = if far { 1.2 } else { 0.25 };
        [
            side + toward * ahead,
            -side + toward * ahead,
            toward,
            side - toward * 0.3,
            -side - toward * 0.3,
        ]
        .into_iter()
        // Close to the target there is no use in driving into its arms.
        .filter(|way| far || way.dot(toward) < 0.9)
        .map(|way| me.position + way.normalize_or(toward) * SHIFT)
        .find(|place| open_way(world.space, me.position, *place))
    }

    /// Waits at a spot with the armour towards the nearest threat.
    pub(super) fn guard(&mut self, me: &Car, world: &World) -> Wish {
        let threat = world
            .field
            .cars
            .iter()
            .filter(|c| world.field.enemies(me, c) && self.senses.of(c.slot).fresh())
            .map(|c| self.senses.of(c.slot).position - me.position)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        self.heading_for = None;
        Wish {
            face: threat,
            ..Wish::stand(me.position)
        }
    }
}
