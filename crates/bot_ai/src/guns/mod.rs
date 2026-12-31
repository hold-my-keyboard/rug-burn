//! Aiming and shooting. A bot sees its target a little late, guesses where it will be, swings its aim
//! there with a hand that is not perfectly steady, and pulls the trigger when the barrel (not the
//! wish) points close enough and nothing is in the way.

pub mod ballistics;
mod range;
mod tactical;

pub use range::{Reach, reach};
pub use tactical::{Moment, Tactical, tactical};

use crate::field::{Car, Field, Guard};
use crate::senses::Senses;
use crate::skill::SkillProfile;
use ballistics::{Mark, Solution, solve};
use bevy::prelude::*;
use core_sim::combat::aim::{charge_for, effective_range};
use core_sim::combat::{CANNON_BLAST, SENTRY_HALF, class_factor, muzzle};
use core_sim::layers::{shot_filter, sight_filter};
use core_sim::prelude::*;

/// Seconds between two looks at whether somebody else is the better target.
const RETHINK: f32 = 0.3;
/// How much better another target must be.
const LOYALTY: f32 = 1.3;
/// Ticks between two checks that the line of fire is clear.
const LINE_CHECK: u32 = 4;
/// Aim error added per radian/s the target moves across the view.
const TRACKING_ERROR: f32 = 0.058;
/// How quickly the hand wanders, per second.
const WOBBLE_RATE: f32 = 2.6;
/// Heat has to fall this far below the limit before firing goes on.
const COOL_DOWN: f32 = 0.35;

/// A shell that lands this close to the target is worth firing.
const NEAR_MISS: f32 = CANNON_BLAST * 0.6;
/// Nobody drops a shell this close to the own car.
const TOO_CLOSE: f32 = CANNON_BLAST * 0.8;
/// Whoever is no more than this much higher than the muzzle stands on the ground a blade rolls on.
const LEVEL: f32 = 1.5;
/// Seconds a charged rail waits for a target that slipped out of sight before it is let go.
const HOLD_CHARGE: f32 = 0.8;
/// Seconds a stream of nails or fire goes on when the barrel leaves the target.
const GRACE: f32 = 0.3;
/// Farthest target worth looking at for a missile lock.
const LOCK_RANGE: f32 = 200.0;

/// In a race a driver watches the road: only what is within this angle of the nose gets shot at.
const RACE_VIEW: f32 = 0.9;

/// Whether this place is worth a look for somebody to shoot at.
fn in_view(me: &Car, at: Vec3, field: &Field) -> bool {
    let offset = (at - me.position).with_y(0.0);
    field.mode != GameMode::RaceToKill || me.forward().with_y(0.0).angle_between(offset) < RACE_VIEW
}

#[derive(Clone, Debug)]
pub struct Gunner {
    pub target: Option<SlotId>,
    /// Seconds spent aiming at this target.
    settled: f32,
    rethink: f32,
    /// Where the hand is off by, in units of the current error.
    wobble: Vec2,
    /// World direction the bot looks along.
    pub look: Vec3,
    /// Nothing between the muzzle and the target at the last check.
    clear: bool,
    /// Letting the weapon cool.
    resting: bool,
    /// Seconds a full rail charge has been waiting for its moment.
    holding: f32,
    /// Seconds a stream weapon goes on although the barrel has just left the target.
    grace: f32,
    /// Seconds since the barrel last pointed at the target with a clear line.
    idle: f32,
    /// A dropped trailer to shoot at while there is no car to shoot at.
    guard: Option<Entity>,
}

/// Whether this is the moment to shoot.
#[derive(Clone, Copy, Debug, Default)]
struct Chance {
    /// There is a target in range, seen, and nothing in between.
    good: bool,
    /// The barrel points at it.
    lined_up: bool,
    /// How far a saw has to be charged to get there.
    charge: f32,
}

impl Default for Gunner {
    fn default() -> Self {
        Self {
            target: None,
            settled: 0.0,
            rethink: 0.0,
            wobble: Vec2::ZERO,
            look: Vec3::NEG_Z,
            clear: false,
            resting: false,
            holding: 0.0,
            grace: 0.0,
            idle: 0.0,
            guard: None,
        }
    }
}

/// The shooter's own weapon state.
#[derive(Clone, Copy)]
pub struct Arms<'a> {
    pub turret: &'a Turret,
    pub primary: &'a PrimaryState,
    pub item: &'a SecondaryState,
    pub motion: &'a VehicleState,
    pub stats: &'a VehicleStats,
}

impl Gunner {
    pub fn looking(along: Vec3) -> Self {
        Self {
            look: along,
            ..Self::default()
        }
    }

    /// Waiting for the weapon to cool down.
    pub fn cooling(&self) -> bool {
        self.resting
    }

    /// Seconds without a shot at the target although there is one: the car stands in the wrong place.
    pub fn blind_for(&self) -> f32 {
        if self.target.is_some() {
            self.idle
        } else {
            0.0
        }
    }

    /// Picks a target, moves the aim and decides about the trigger. `favourite` is whoever the bot
    /// is hunting.
    pub fn shoot(
        &mut self,
        me: &Car,
        arms: Arms,
        vehicle: &Vehicle,
        favourite: Option<SlotId>,
        anger: f32,
        senses: &Senses,
        skill: &SkillProfile,
        field: &Field,
        space: &Space,
        rng: &mut SimRng,
        input: &mut DriveInput,
    ) {
        self.rethink -= TICK;
        let gone = self
            .target
            .is_some_and(|t| field.car(t).is_none() || !senses.of(t).fresh());
        if self.rethink <= 0.0 || gone {
            self.rethink = RETHINK * rng.range(0.8, 1.2);
            let next = self.pick(me, arms.item, favourite, anger, senses, skill, field);
            let guard = if next.is_none() {
                self.nearest_guard(me, field, space)
            } else {
                None
            };
            if next != self.target || guard != self.guard {
                self.target = next;
                self.guard = guard;
                self.settled = 0.0;
                self.clear = false;
            }
        }

        let (from, barrel) = muzzle(vehicle, arms.turret, me.position, me.rotation);
        let charge = arms.primary.charge;
        let Some(target) = self.target.and_then(|t| field.car(t)).copied() else {
            self.idle += TICK;
            let guard = self
                .guard
                .and_then(|entity| field.guards.iter().find(|g| g.entity == entity));
            let chance = match guard {
                Some(guard) => {
                    self.settled += TICK;
                    self.aim_at_guard(me, from, barrel, guard, skill, field, space, rng)
                }
                None => {
                    self.look_ahead(me, favourite, senses, skill);
                    Chance::default()
                }
            };
            self.mind_the_heat(me, arms, 1.0, skill);
            input.look_along(self.look);
            input.fire_primary = self.pull(me.primary, charge, chance, skill);
            return;
        };
        let contact = senses.of(target.slot);
        let seen = contact.noticed(skill);
        if seen {
            self.settled += TICK;
        } else {
            self.settled = (self.settled - TICK * 0.7).max(0.0);
        }

        // Where the target was when the eyes last caught up, carried on by guesswork.
        let late = skill.reaction * 0.45;
        let (then, speed_then) = match field.earlier(&target, late) {
            Some(trace) if contact.clear => (trace.position, trace.velocity),
            _ => (contact.position, contact.velocity),
        };
        let feet = then + speed_then * skill.lead.clamp(0.17, 1.0) * late;
        let mark = Mark {
            feet,
            middle: feet + target.up() * target.shell.spec().size.y * 0.5,
            velocity: speed_then * skill.lead,
        };
        let Some(shot) = solve(me.primary, me.shell, from, mark) else {
            self.idle += TICK;
            self.swing(target.middle() - from, skill);
            input.look_along(self.look);
            input.fire_primary = self.pull(me.primary, charge, Chance::default(), skill);
            return;
        };

        let distance = from.distance(shot.meeting).max(1.0);
        let wish = self.with_error(from, &shot, me, target.velocity, skill, rng);
        self.swing(wish, skill);
        input.look_along(self.look);

        // The trigger goes by where the barrel points now, not by where it should point.
        let in_range = distance < reach(me.primary, me.shell).far;
        let size = target.shell.spec().size;
        let lined_up = self.lined_up(me, from, barrel, &shot, size.x.min(size.z) * 0.5, skill);
        if (field.tick + u32::from(me.slot.0)).is_multiple_of(LINE_CHECK) && lined_up && in_range {
            self.clear = self.line_is_clear(me, from, barrel, target.entity, &shot, field, space);
        }
        self.mind_the_heat(me, arms, target.health, skill);
        let chance = Chance {
            good: seen && in_range && self.clear && !target.shielded,
            lined_up,
            charge: charge_for(distance),
        };
        if chance.good && lined_up {
            self.idle = 0.0;
        } else {
            self.idle += TICK;
        }
        input.fire_primary = self.pull(me.primary, charge, chance, skill);
    }

    /// The closest hostile trailer with nothing in between.
    fn nearest_guard(&self, me: &Car, field: &Field, space: &Space) -> Option<Entity> {
        let far = reach(me.primary, me.shell).far;
        let distance = |g: &Guard| g.position.distance(me.position);
        let guard = field
            .guards
            .iter()
            .filter(|g| field.hostile(g, me) && distance(g) < far)
            .filter(|g| in_view(me, g.position, field))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        let offset = guard.position + Vec3::Y * SENTRY_HALF.y - me.middle();
        let filter = sight_filter().with_excluded_entities([guard.entity]);
        let blocked = Dir3::new(offset).ok().is_none_or(|way| {
            let length = (offset.length() - 1.0).max(0.0);
            space
                .cast_ray(me.middle(), way, length, true, &filter)
                .is_some()
        });
        (!blocked).then_some(guard.entity)
    }

    fn aim_at_guard(
        &mut self,
        me: &Car,
        from: Vec3,
        barrel: Vec3,
        guard: &Guard,
        skill: &SkillProfile,
        field: &Field,
        space: &Space,
        rng: &mut SimRng,
    ) -> Chance {
        let mark = Mark {
            feet: guard.position,
            middle: guard.position + Vec3::Y * SENTRY_HALF.y,
            velocity: Vec3::ZERO,
        };
        let Some(shot) = solve(me.primary, me.shell, from, mark) else {
            return Chance::default();
        };
        let wish = self.with_error(from, &shot, me, Vec3::ZERO, skill, rng);
        self.swing(wish, skill);
        let lined_up = self.lined_up(me, from, barrel, &shot, SENTRY_HALF.x, skill);
        Chance {
            good: self.settled > skill.reaction
                && lined_up
                && self.line_is_clear(me, from, barrel, guard.entity, &shot, field, space),
            lined_up,
            charge: charge_for(from.distance(shot.meeting)),
        }
    }

    fn mind_the_heat(&mut self, me: &Car, arms: Arms, life: f32, skill: &SkillProfile) {
        let heat = arms.motion.heat;
        // One more shot must not lock the weapon, unless this driver does not care.
        let next = heat + me.primary.spec().heat;
        let too_hot = heat > skill.heat_limit || next >= 1.0 && skill.heat_limit < 1.0;
        let nearly_done = life < 0.12 && next < 0.97;
        if arms.motion.overheated || too_hot && !nearly_done {
            self.resting = true;
        } else if heat < skill.heat_limit - COOL_DOWN || nearly_done {
            self.resting = false;
        }
    }

    /// Most weapons fire while the trigger is down. Rail and saw charge while it is down and fire
    /// when it is let go, so a charge waits for the target to come back into view.
    fn pull(
        &mut self,
        weapon: PrimaryWeapon,
        charge: f32,
        chance: Chance,
        skill: &SkillProfile,
    ) -> bool {
        if matches!(weapon, PrimaryWeapon::NailGatling | PrimaryWeapon::Torch) {
            // Spinning up takes longer than getting back on target.
            self.grace = if chance.lined_up {
                GRACE
            } else {
                (self.grace - TICK).max(0.0)
            };
            return chance.good && self.grace > 0.0 && !self.resting;
        }
        if !weapon.charges() {
            return chance.good && chance.lined_up && !self.resting;
        }
        if charge <= 0.0 {
            self.holding = 0.0;
            return chance.good && !self.resting;
        }
        let enough = if weapon == PrimaryWeapon::RailZapper {
            skill.rail_charge
        } else {
            chance.charge
        };
        if chance.good && chance.lined_up && charge >= enough {
            return false;
        }
        if charge >= 1.0 {
            self.holding += TICK;
        }
        self.holding < HOLD_CHARGE
    }

    /// Whether the barrel points at the target as well as this driver cares for.
    fn lined_up(
        &self,
        me: &Car,
        from: Vec3,
        barrel: Vec3,
        shot: &Solution,
        half: f32,
        skill: &SkillProfile,
    ) -> bool {
        let wish = shot.point - from;
        // A shell only needs the right side, and so does a blade for somebody on the ground: if it falls
        // short it rolls the rest of the way.
        let (off, extra) = match me.primary {
            PrimaryWeapon::Mortar => (level_angle(barrel, wish), NEAR_MISS * 0.5),
            PrimaryWeapon::SawLauncher if shot.meeting.y < from.y + LEVEL => {
                (level_angle(barrel, wish), 0.0)
            }
            PrimaryWeapon::Torch => (barrel.angle_between(wish), 3.5),
            _ => (barrel.angle_between(wish), 0.0),
        };
        let half = half * skill.trigger_slack + extra;
        off < (half / wish.length().max(1.0)).atan().clamp(0.006, 0.6)
    }

    fn pick(
        &self,
        me: &Car,
        item: &SecondaryState,
        favourite: Option<SlotId>,
        anger: f32,
        senses: &Senses,
        skill: &SkillProfile,
        field: &Field,
    ) -> Option<SlotId> {
        let limits = reach(me.primary, me.shell);
        let missiles = me.secondary == SecondaryWeapon::HomingMissiles && item.ammo > 0;
        let far = limits.far.max(if missiles { LOCK_RANGE } else { 0.0 });
        let mut best: Option<(f32, SlotId)> = None;
        for car in &field.cars {
            let contact = senses.of(car.slot);
            if !field.enemies(me, car) || !contact.fresh() || car.shielded {
                continue;
            }
            if !in_view(me, contact.position, field) {
                continue;
            }
            let distance = me.position.distance(contact.position);
            if distance > far * 1.15 {
                continue;
            }
            let nearness = 1.0 / (1.0 + distance / (limits.best * 1.5));
            let effect = class_factor(DamageSource::Primary(me.primary), car.class());
            // Shots needed: a car nearly gone is worth finishing.
            let nearly = 1.0 + 0.7 * (1.0 - car.health);
            let seen = if contact.noticed(skill) { 1.0 } else { 0.35 };
            let hunted = if Some(car.slot) == favourite {
                1.7
            } else {
                1.0
            };
            let grudge = 1.0 + anger * (contact.harm / 60.0 + contact.grudge * 0.6).min(1.0);
            // Swinging the turret round takes time.
            let turn = me.gun.angle_between(contact.position - me.position);
            let handy = 1.0 / (1.0 + turn * 0.25);
            let loyal = if Some(car.slot) == self.target {
                LOYALTY
            } else {
                1.0
            };
            let worth = nearness * effect * nearly * seen * hunted * grudge * handy * loyal;
            if best.is_none_or(|(top, _)| worth > top) {
                best = Some((worth, car.slot));
            }
        }
        best.map(|(_, slot)| slot)
    }

    /// The direction the hand really points: off at first, better the longer it stays on target.
    fn with_error(
        &mut self,
        from: Vec3,
        shot: &Solution,
        me: &Car,
        velocity: Vec3,
        skill: &SkillProfile,
        rng: &mut SimRng,
    ) -> Vec3 {
        let wish = shot.point - from;
        let distance = wish.length().max(1.0);
        let direction = wish / distance;
        let calm = (-self.settled / skill.aim_settle).exp();
        let across = (velocity - me.velocity).reject_from(direction).length() / distance;
        let shaky = me.spin.length() * 0.018;
        let clumsy = skill.aim_rest / 0.036;
        let error = skill.aim_rest
            + (skill.aim_first - skill.aim_rest) * calm
            + (across * TRACKING_ERROR + shaky) * clumsy.min(1.6);
        // A slowly wandering point; its spread stays around 1.
        let kick = Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        self.wobble += -self.wobble * WOBBLE_RATE * TICK + kick * (WOBBLE_RATE * 6.0 * TICK).sqrt();
        let side = direction.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(direction);
        (direction + side * self.wobble.x * error + up * self.wobble.y * error * shot.height_error)
            .normalize_or(direction)
    }

    fn swing(&mut self, wish: Vec3, skill: &SkillProfile) {
        let wish = wish.normalize_or(self.look);
        let angle = self.look.angle_between(wish);
        let step = skill.aim_swing * TICK;
        if angle <= step {
            self.look = wish;
            return;
        }
        let axis = self.look.cross(wish).normalize_or(Vec3::Y);
        self.look = (Quat::from_axis_angle(axis, step) * self.look).normalize_or(wish);
    }

    /// Nobody to shoot at: look where trouble is expected, or down the road.
    fn look_ahead(
        &mut self,
        me: &Car,
        favourite: Option<SlotId>,
        senses: &Senses,
        skill: &SkillProfile,
    ) {
        let expected = favourite
            .map(|slot| senses.of(slot))
            .filter(|c| c.fresh())
            .map(|c| c.position - me.position);
        let wish = expected.unwrap_or(me.forward());
        self.swing(wish, skill);
    }

    /// The first thing the shot would hit has to be the target, or at least nothing before it.
    fn line_is_clear(
        &self,
        me: &Car,
        from: Vec3,
        barrel: Vec3,
        target: Entity,
        shot: &Solution,
        field: &Field,
        space: &Space,
    ) -> bool {
        let Ok(ray) = Dir3::new(barrel) else {
            return false;
        };
        let throws = me.primary == PrimaryWeapon::Mortar;
        let length = if throws {
            effective_range(me.primary, me.shell)
        } else {
            from.distance(shot.point)
        };
        let filter = shot_filter().with_excluded_entities([me.entity]);
        let hit = space.cast_ray(from, ray, length, true, &filter);
        let end = hit.map_or(length, |h| h.distance);
        if throws && from.distance(from + barrel * end) < TOO_CLOSE {
            return false;
        }
        if let Some(hit) = hit {
            if hit.entity == target {
                return true;
            }
            if let Some(other) = field.cars.iter().find(|c| c.entity == hit.entity) {
                return field.enemies(me, other);
            }
        }
        if throws {
            // The shell comes down where this line ends.
            return (from + barrel * end).distance(shot.meeting) < NEAR_MISS;
        }
        // The ground right in front of the target is close enough.
        length - end < 5.0
    }
}

/// Angle between two directions as seen from above.
fn level_angle(a: Vec3, b: Vec3) -> f32 {
    let (a, b) = (a.with_y(0.0), b.with_y(0.0));
    if a.length_squared() < 1e-6 || b.length_squared() < 1e-6 {
        return 0.0;
    }
    a.angle_between(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::car;

    #[test]
    fn a_racer_shoots_only_at_what_is_ahead() {
        let me = car(Shell::Brickhouse, Vec3::ZERO);
        let mut race = Field::default();
        race.mode = GameMode::RaceToKill;
        let (ahead, beside) = (Vec3::new(8.0, 0.0, -30.0), Vec3::new(30.0, 0.0, 5.0));
        assert!(in_view(&me, ahead, &race));
        assert!(!in_view(&me, beside, &race) && !in_view(&me, Vec3::Z * 30.0, &race));
        let brawl = Field::default();
        assert!(in_view(&me, beside, &brawl) && in_view(&me, Vec3::Z * 30.0, &brawl));
    }

    #[test]
    fn a_stream_of_nails_does_not_stutter() {
        let skill = SkillProfile::of(BotSkill::Veteran);
        let mut gunner = Gunner::default();
        let mut fires = |good, lined_up| {
            gunner.pull(
                PrimaryWeapon::NailGatling,
                0.0,
                Chance {
                    good,
                    lined_up,
                    charge: 0.0,
                },
                skill,
            )
        };
        assert!(!fires(true, false), "nothing to shoot at yet");
        assert!(fires(true, true));
        assert!(fires(true, false), "off target for a moment");
        assert!(!fires(false, false), "somebody is in the way");
        let went_on = (0..60).filter(|_| fires(true, false)).count();
        assert!((10..25).contains(&went_on), "went on for {went_on} ticks");
    }

    #[test]
    fn a_rail_charges_fires_and_does_not_waste_a_charge() {
        let skill = SkillProfile::of(BotSkill::Veteran);
        let weapon = PrimaryWeapon::RailZapper;
        let good = Chance {
            good: true,
            lined_up: true,
            charge: 0.0,
        };
        let mut gunner = Gunner::default();
        assert!(gunner.pull(weapon, 0.0, good, skill), "starts to charge");
        assert!(gunner.pull(weapon, 0.5, good, skill), "goes on charging");
        assert!(!gunner.pull(weapon, 1.0, good, skill), "lets go");
        // The target is gone: wait a moment, then give up.
        let gone = Chance::default();
        assert!(gunner.pull(weapon, 1.0, gone, skill));
        let waited = (0..200)
            .filter(|_| gunner.pull(weapon, 1.0, gone, skill))
            .count();
        assert!((30..60).contains(&waited), "waited {waited} ticks");
        assert!(
            !gunner.pull(weapon, 0.0, gone, skill),
            "no target, no charge"
        );
    }

    #[test]
    fn a_saw_is_charged_as_far_as_the_target_is_away() {
        let skill = SkillProfile::of(BotSkill::Veteran);
        let pulls = |charge, wanted| {
            let chance = Chance {
                good: true,
                lined_up: true,
                charge: wanted,
            };
            Gunner::default().pull(PrimaryWeapon::SawLauncher, charge, chance, skill)
        };
        assert!(pulls(0.0, 0.0), "the trigger has to go down first");
        assert!(!pulls(0.02, 0.0), "a tap for somebody close by");
        assert!(pulls(0.5, 0.8) && !pulls(0.8, 0.8));
    }
}
