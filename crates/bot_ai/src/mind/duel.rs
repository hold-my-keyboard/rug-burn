//! Duels: every class fights in its own style, circling where there is room for it.

use super::situation::open_way;
use super::{Brain, World};
use crate::field::Car;
use crate::guns;
use crate::pilot::{BoostWish, Wish};
use crate::roads::Mobility;
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::combat::CRUSH_RATIO;
use core_sim::prelude::*;

/// Fights need this much free ground; elsewhere cars stay on the road.
const FIGHTING_ROOM: f32 = 9.0;
/// Ground this much out of level (height of a unit pole on it) is no place to stand and shoot: nine
/// degrees, the gentlest ramps of the room have ten.
pub(super) const LEVEL: f32 = 0.988;
/// Speed at which a buggy circles its prey, units/s.
const CIRCLING: f32 = 34.0;
/// Seconds without a clear shot after which a standing tank looks for a better place.
pub(super) const NO_SHOT: f32 = 2.5;
/// Closer than this nobody circles somebody who can flatten them, if the own gun reaches that far.
const RESPECT: f32 = 22.0;

impl Brain {
    /// Whether there is room around the car to fight in the open.
    fn open_ground(&self, me: &Car, world: &World) -> bool {
        world.map.nearest(me.position).is_none_or(|id| {
            let place = world.map.node(id);
            place.radius >= FIGHTING_ROOM
                && !matches!(
                    place.zone,
                    NavZone::Track | NavZone::Drawers | NavZone::Bookshelf
                )
        })
    }

    /// A fight in the style of the class.
    pub(super) fn duel(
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
        let offset = contact.position - me.position;
        let distance = offset.with_y(0.0).length();
        let limits = guns::reach(me.primary, me.shell);
        let level = offset.y.abs() < 5.0;
        let seen = contact.noticed(skill);

        let open = self.open_ground(me, world);
        // A tank that can see its target has no reason to drive up to it, unless the gun does not
        // point down or up that far. On a road or a slope it shoots while it drives on.
        if me.class() == VehicleClass::Tank
            && me.armed
            && seen
            && open
            && me.up().y > LEVEL
            && self.gunner.blind_for() < NO_SHOT
            && distance < limits.best * 1.5
            && distance > 18.0
        {
            return self.stand_off(me, &foe, distance, limits.best, world, skill);
        }
        let close = contact.fresh() && level && distance < (limits.best * 2.0).clamp(45.0, 110.0);
        if !close || !open {
            return self.travel(
                me,
                motion,
                contact.position,
                35.0,
                BoostWish::Handy,
                world,
                skill,
            );
        }
        // Off the road for now; make a fresh plan when the fight moves away.
        self.heading_for = None;
        let mobility = self.mobility().on(me.ground);
        let radius = match me.class() {
            VehicleClass::Buggy => {
                // Closer than this, a slow turret cannot turn as fast as the buggy goes round. A
                // quick one always can.
                let blind = CIRCLING / foe.shell.spec().turret_speed.to_radians().max(0.5);
                let usual = limits.best * 0.55;
                let radius = if blind > 13.0 {
                    usual.min(blind)
                } else {
                    usual
                };
                radius.clamp(13.0, 34.0)
            }
            VehicleClass::Muscle => (limits.best * 0.85).clamp(14.0, 55.0),
            VehicleClass::Crawler => (limits.best * 0.6).clamp(12.0, 60.0),
            VehicleClass::BigRig => (limits.best * 0.9).clamp(24.0, 50.0),
            VehicleClass::Tank => limits.best,
            VehicleClass::Loader => (limits.best * 0.75).clamp(14.0, 55.0),
        };
        // Long cars need the room to turn, and light ones do not graze what can flatten them.
        let radius = radius.max(mobility.turn_radius(18.0) * 1.25);
        let radius = if foe.mass >= me.mass * CRUSH_RATIO {
            radius.max((RESPECT + foe.reach()).min(limits.far * 0.8))
        } else {
            radius
        };
        // Breathing in and out makes a circling car much harder to lead.
        let phase = world.field.time * 1.1 + f32::from(me.slot.0) * 2.1;
        let radius = radius * (1.0 + 0.28 * phase.sin() * skill.pace);
        self.pick_side(me, &foe, world);
        let mut wish = self.circle(me, &mobility, contact.position, foe.velocity, radius);
        let speed = mobility.bend_speed(radius.max(10.0) * 1.15).max(16.0);
        wish.speed = if distance > radius * 1.7 {
            mobility.top_speed * skill.pace
        } else {
            speed * skill.pace
        };
        if matches!(mobility.drive, DriveKind::Mecanum | DriveKind::Hover) {
            wish.face = Some(offset);
            wish.speed = mobility.top_speed * 0.55 * skill.pace;
        }
        wish
    }

    /// Changes direction now and then, and when one side is blocked.
    fn pick_side(&mut self, me: &Car, foe: &Car, world: &World) {
        if self.side_for > 0.0 {
            return;
        }
        self.side_for = self.rng.range(1.6, 4.5);
        let out = (me.position - foe.position)
            .with_y(0.0)
            .normalize_or(Vec3::X);
        let tangent = Vec3::new(-out.z, 0.0, out.x);
        let blocked = |side: f32| {
            let there = me.position + tangent * side * 26.0;
            !open_way(world.space, me.position, there)
        };
        // Keep the momentum, unless the dice or a wall say otherwise.
        let along = me.velocity.dot(tangent);
        let mut side = if along >= 0.0 { 1.0 } else { -1.0 };
        if self.rng.unit() < 0.25 {
            side = -side;
        }
        if blocked(side) {
            side = -side;
        }
        self.side = side;
    }

    /// The next point on a circle around a target.
    pub(super) fn circle(
        &self,
        me: &Car,
        mobility: &Mobility,
        center: Vec3,
        drift: Vec3,
        radius: f32,
    ) -> Wish {
        let from = (me.position - center).with_y(0.0);
        let distance = from.length().max(0.5);
        let out = from / distance;
        let tangent = Vec3::new(-out.z, 0.0, out.x) * self.side;
        let error = (distance - radius) / radius.max(1.0);
        let inward = (error * 1.3).clamp(-1.0, 2.5);
        let direction = (tangent - out * inward).normalize_or(tangent);
        // Only the direction counts, so the point stays outside of the turning circle.
        let ahead = (11.0 + me.speed() * 0.25).max(mobility.turn_radius(me.speed().max(8.0)) * 2.0);
        Wish::go(
            me.position + direction * ahead + drift.with_y(0.0) * 0.25,
            30.0,
        )
    }
}
