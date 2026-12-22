//! Staying out of harm's way: what to drive around, and swerving away from what is flying in.

use super::{Brain, World};
use crate::field::{Car, Event, Field};
use crate::pilot::{BoostWish, Obstacle, Wish};
use crate::skill::SkillProfile;
use crate::temper::scramble;
use bevy::prelude::*;
use core_sim::combat::SENTRY_HALF;
use core_sim::prelude::*;

/// Swerving needs this much free road to either side. On a shelf the fall costs more than the hit.
const SWERVING_ROOM: f32 = 8.0;

/// Seconds before a missile arrives at which to jink. It has to turn harder than it can, because
/// boosting halves how fast it follows.
const LATE_JINK: f32 = 0.42;

/// A swerve that is under way.
#[derive(Clone, Copy, Debug)]
pub struct Dodge {
    /// Seconds until it starts (the reaction) and how long it goes on.
    delay: f32,
    left: f32,
    direction: Vec3,
}

impl Brain {
    /// Mines, puddles and rolling things this driver is aware of.
    pub(super) fn obstacles(&self, me: &Car, field: &Field, skill: &SkillProfile) -> Vec<Obstacle> {
        const NEAR: f32 = 55.0;
        // Whether this bot spots this very thing: the same answer every tick.
        let spots = |position: Vec3| {
            let bits = scramble(
                u64::from(position.x.to_bits())
                    ^ u64::from(position.z.to_bits()).rotate_left(32)
                    ^ (u64::from(me.slot.0) << 7),
            );
            (bits % 1000) as f32 / 1000.0 < skill.hazard_sense
        };
        let mut found = Vec::new();
        for shot in &field.shots {
            if shot.kind == ProjectileKind::Mine
                && shot.owner != me.slot
                && shot.position.distance(me.position) < NEAR
                && spots(shot.position)
            {
                found.push(Obstacle {
                    position: shot.position,
                    radius: 7.5,
                    low: true,
                });
            }
        }
        let drive = self.mobility().drive;
        let floats = drive == DriveKind::Hover;
        for puddle in &field.puddles {
            let harmless = floats && !puddle.burning
                || puddle.surface == GroundSurface::Oil
                    && drive == DriveKind::Tracked
                    && !puddle.burning;
            if !harmless && puddle.position.distance(me.position) < NEAR && spots(puddle.position) {
                found.push(Obstacle {
                    position: puddle.position,
                    radius: puddle.radius,
                    low: true,
                });
            }
        }
        // Nobody can overlook a trailer with a gun on it, or push it aside.
        for guard in &field.guards {
            if guard.position.distance(me.position) < NEAR {
                found.push(Obstacle {
                    position: guard.position,
                    radius: SENTRY_HALF.xz().length() + 0.5,
                    low: false,
                });
            }
        }
        // Heavy vehicles roll over what would stop a buggy.
        if me.mass < 130.0 && skill.hazard_sense > 0.5 {
            for roller in &field.rollers {
                let offset = roller.position - me.position;
                if offset.length() < 35.0 && offset.y.abs() < 6.0 {
                    found.push(Obstacle {
                        position: roller.position + roller.velocity * 0.35,
                        radius: 3.0,
                        low: false,
                    });
                }
            }
        }
        found
    }

    /// Swerves out of the way of shells and missiles, if this driver is good enough to see them.
    pub(super) fn dodge(&mut self, me: &Car, wish: &mut Wish, world: &World, skill: &SkillProfile) {
        // Whoever is about to hit somebody holds the line, and so does whoever has no room.
        if wish.straight || wish.room < SWERVING_ROOM {
            self.dodge = None;
            return;
        }
        if self.dodge.is_none() && !self.route.committed() {
            self.dodge = self.incoming(me, world.field, skill);
        }
        let Some(dodge) = &mut self.dodge else { return };
        dodge.delay -= TICK;
        if dodge.delay > 0.0 {
            return;
        }
        dodge.left -= TICK;
        if dodge.left <= 0.0 {
            self.dodge = None;
            return;
        }
        wish.point = me.position + dodge.direction * 24.0;
        wish.speed = me.top_speed;
        wish.least = 0.0;
        wish.reverse = false;
        if !matches!(me.class(), VehicleClass::Tank | VehicleClass::BigRig) {
            wish.boost = BoostWish::Now;
        }
    }

    fn incoming(&mut self, me: &Car, field: &Field, skill: &SkillProfile) -> Option<Dodge> {
        // Tanks and rigs are too slow to get out of the way.
        if skill.dodge <= 0.0 || me.class() == VehicleClass::Tank {
            return None;
        }
        let mut threat = None;
        for shot in &field.shots {
            let flies = matches!(
                shot.kind,
                ProjectileKind::Shell | ProjectileKind::Saw | ProjectileKind::Missile
            );
            let friendly = field
                .car(shot.owner)
                .is_some_and(|owner| !field.enemies(me, owner));
            if !flies || friendly {
                continue;
            }
            let offset = me.middle() - shot.position;
            let closing = shot.velocity - me.velocity;
            let speed2 = closing.length_squared();
            if speed2 < 400.0 {
                continue;
            }
            let time = offset.dot(closing) / speed2;
            let miss = (offset - closing * time).length();
            let homing = shot.target == Some(me.slot);
            if (0.12..0.9).contains(&time) && (miss < 7.0 || homing) {
                // A missile turns after whoever swerves early. The last moment is the right one.
                let patience = if homing { time - LATE_JINK } else { 0.0 };
                threat = Some((shot.velocity, shot.position, patience));
                break;
            }
        }
        for event in &field.events {
            if let Event::Boom { by, from, along } = *event
                && by != me.slot
                && self.senses.of(by).clear
            {
                let offset = me.middle() - from;
                if along.angle_between(offset) < 0.12 && offset.length() > 35.0 {
                    threat = Some((along * 100.0, from, 0.0));
                }
            }
        }
        let (velocity, from, patience) = threat?;
        if self.rng.unit() > skill.dodge * 0.6 {
            // Did not see it, or did not manage. One chance per threat, roughly.
            return Some(Dodge {
                delay: 0.6,
                left: 0.01,
                direction: me.forward(),
            });
        }
        let across = velocity.cross(Vec3::Y).with_y(0.0).normalize_or(me.right());
        // The side the car already moves to is the quicker one.
        let lean = me.velocity.dot(across) + me.forward().dot(across) * 10.0
            - (from - me.position).dot(across) * 0.05;
        let side = if lean >= 0.0 { across } else { -across };
        Some(Dodge {
            delay: (skill.reaction * 0.5).max(patience),
            left: 0.55,
            direction: (side + me.forward() * 0.6).normalize_or(side),
        })
    }
}
