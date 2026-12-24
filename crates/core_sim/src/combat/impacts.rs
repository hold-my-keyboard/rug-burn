//! Collisions: ramming, crushing, broken props and hard landings.
//!
//! What counts is the speed at which two bodies came together along the contact normal, taken from
//! just before the physics step. The solver's own impulse would also count resting on something and
//! gentle pushing, and a side swipe as much as a head-on hit.

use super::blast::{Knock, kick, mark_flung};
use super::effects::Effects;
use super::parts::has_plow;
use super::roster::Roster;
use super::tuning::*;
use super::types::*;
use crate::arena::{Destructible, PropId};
use crate::fx::FxCue;
use crate::loadout::Loadout;
use crate::modes::Ghost;
use crate::shells::VehicleClass;
use crate::stats::VehicleStats;
use crate::units::TICK;
use crate::vehicle::{Tripped, Vehicle};
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// How fast everything moved just before the physics step.
#[derive(Resource, Default)]
pub struct Approach(EntityHashMap<(Vec3, Vec3)>);

impl Approach {
    /// Speed and spin of a body. Zero for whatever never moves.
    pub fn of(&self, body: Entity) -> (Vec3, Vec3) {
        self.0.get(&body).copied().unwrap_or_default()
    }
}

/// Crashes of the last moments. One crash takes several ticks; only its hardest moment counts.
#[derive(Resource, Default)]
pub struct Crashes(Vec<Crash>);

struct Crash {
    pair: (Entity, Entity),
    /// The highest closing speed so far.
    worst: f32,
    left: f32,
}

impl Crashes {
    fn tick(&mut self) {
        self.0.retain_mut(|crash| {
            crash.left -= TICK;
            crash.left > 0.0
        });
    }

    /// The closing speed that has already been paid for, and remembers the new one.
    fn note(&mut self, pair: (Entity, Entity), closing: f32) -> f32 {
        let known = self
            .0
            .iter_mut()
            .find(|c| c.pair == pair || c.pair == (pair.1, pair.0));
        match known {
            Some(crash) => {
                let before = crash.worst;
                if closing > before {
                    crash.worst = closing;
                    crash.left = CRASH_MEMORY;
                }
                before
            }
            None => {
                self.0.push(Crash {
                    pair,
                    worst: closing,
                    left: CRASH_MEMORY,
                });
                0.0
            }
        }
    }
}

type Moving = Or<(With<Vehicle>, With<Sentry>, With<PropId>)>;

pub fn remember_speeds(
    mut approach: ResMut<Approach>,
    bodies: Query<(Entity, &LinearVelocity, &AngularVelocity), Moving>,
) {
    approach.0.clear();
    approach
        .0
        .extend(bodies.iter().map(|(e, v, w)| (e, (v.0, w.0))));
}

/// Damage a collision does to one side, and whether it crushes.
///
/// `closing` is the speed at which the two came together, `brought` the share of it that came from
/// the attacker. Whoever is rammed suffers most, whoever rams gets a little of it back.
pub fn ram_damage(
    attacker: &VehicleStats,
    victim: &VehicleStats,
    closing: f32,
    brought: f32,
) -> (f32, bool) {
    // Speed change the victim suffers.
    let jolt = closing * attacker.mass / (attacker.mass + victim.mass) * RAM_BOUNCE;
    let ratio = attacker.mass / victim.mass;
    // Driving into something heavy is no crush, being driven into by it is.
    let crush = ratio >= CRUSH_RATIO && jolt * brought > CRUSH_JOLT;
    let base = (jolt - RAM_FREE_JOLT).max(0.0)
        * RAM_DAMAGE
        * attacker.ram_power
        * victim.ram_resist
        * (RAM_OWN_SHARE + (1.0 - RAM_OWN_SHARE) * brought);
    if crush {
        let steps = (ratio - CRUSH_RATIO).min(CRUSH_RATIO_CAP);
        (base * (CRUSH_BASE + CRUSH_PER_RATIO * steps), true)
    } else {
        (base.min(victim.hit_points * RAM_WORST_SHARE), false)
    }
}

type Car<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    &'a VehicleStats,
    &'a Parts,
    &'a Position,
    &'a Rotation,
    &'a mut Status,
);

/// Everything that can be on either side of a contact.
#[derive(SystemParam)]
pub struct Bodies<'w, 's> {
    cars: Query<'w, 's, Car<'static>, Without<Ghost>>,
    roster: Roster<'w, 's>,
    sentries: Query<'w, 's, &'static Sentry>,
    props:
        Query<'w, 's, (&'static ComputedMass, Has<Destructible>), (With<PropId>, Without<Vehicle>)>,
    centers: Query<
        'w,
        's,
        (
            &'static Position,
            &'static Rotation,
            &'static ComputedCenterOfMass,
        ),
    >,
}

/// A contact between two bodies, seen from the first one.
#[derive(Clone, Copy)]
struct Meeting {
    a: Entity,
    b: Entity,
    point: Vec3,
    /// From `a` to `b`.
    normal: Vec3,
    closing: f32,
    /// The share of the closing speed that `a` brought.
    brought: f32,
    /// Closing speed that was already dealt with a moment ago.
    paid: f32,
}

impl Meeting {
    fn turned(self) -> Self {
        Self {
            a: self.b,
            b: self.a,
            normal: -self.normal,
            brought: 1.0 - self.brought,
            ..self
        }
    }
}

pub fn collide(
    mut commands: Commands,
    collisions: Collisions,
    approach: Res<Approach>,
    tripped: Res<Tripped>,
    mut crashes: ResMut<Crashes>,
    mut bodies: Bodies,
    mut flung: Query<&mut Flung>,
    mut out: Effects,
) {
    crashes.tick();
    for contact in collisions.iter() {
        let (Some(a), Some(b)) = (contact.body1, contact.body2) else {
            continue;
        };
        if tripped.over(a, b) || tripped.over(b, a) {
            continue;
        }
        let impulse = contact.total_normal_impulse();
        // Contacts that are only about to touch carry no impulse.
        let Some(normal) = impulse.try_normalize() else {
            continue;
        };
        let hardest = contact
            .manifolds
            .iter()
            .flat_map(|m| m.points.iter())
            .max_by(|x, y| x.normal_impulse.total_cmp(&y.normal_impulse));
        let Some(point) = hardest.map(|p| p.point) else {
            continue;
        };
        let speed = |entity: Entity| -> f32 {
            let Some((linear, angular)) = approach.0.get(&entity) else {
                return 0.0;
            };
            let center = bodies
                .centers
                .get(entity)
                .map_or(point, |(at, turn, com)| at.0 + turn.0 * com.0);
            (linear + angular.cross(point - center)).dot(normal)
        };
        let (toward, away) = (speed(a), speed(b));
        let closing = toward - away;
        if closing < CRASH_SPEED {
            continue;
        }
        let paid = crashes.note((a, b), closing);
        if closing <= paid + 1.0 {
            continue;
        }
        let (from_a, from_b) = (toward.max(0.0), (-away).max(0.0));
        let meeting = Meeting {
            a,
            b,
            point,
            normal,
            closing,
            brought: from_a / (from_a + from_b).max(1e-3),
            paid,
        };
        let is_car = |e| bodies.cars.contains(e);
        match (is_car(a), is_car(b)) {
            (true, true) => {
                let strength = impulse.length();
                car_meets_car(&mut bodies, &meeting, strength, &mut out);
            }
            (true, false) => {
                car_meets_thing(&mut commands, &bodies, &mut flung, &meeting, &mut out);
            }
            (false, true) => {
                let meeting = meeting.turned();
                car_meets_thing(&mut commands, &bodies, &mut flung, &meeting, &mut out);
            }
            (false, false) => {}
        }
    }
}

/// A plow only helps where it is: at the nose, while it is still there.
fn ram_stats(
    car: &<Car<'static> as bevy::ecs::query::QueryData>::Item<'_, '_>,
    point: Vec3,
) -> VehicleStats {
    let (_, vehicle, loadout, stats, parts, at, turn, _) = car;
    let mut stats = **stats;
    let nose = -vehicle.spec().size.z / 2.0;
    let local = turn.0.inverse() * (point - at.0);
    if has_plow(loadout) && (parts.is_lost(PartId::Secondary) || local.z > nose * 0.6) {
        stats.ram_power /= PLOW_RAM;
    }
    stats
}

fn car_meets_car(bodies: &mut Bodies, meeting: &Meeting, strength: f32, out: &mut Effects) {
    let Ok([a, b]) = bodies.cars.get_many_mut([meeting.a, meeting.b]) else {
        return;
    };
    out.fx.write(FxCue::Ram {
        a: a.1.slot,
        b: Some(b.1.slot),
        point: meeting.point,
        normal: meeting.normal,
        strength,
    });
    // Friends bump into each other, but nobody is pressed flat or thrown by one.
    if !bodies.roster.can_hurt(Some(a.1.slot), b.1.slot) {
        return;
    }
    let a_stats = ram_stats(&a, meeting.point);
    let b_stats = ram_stats(&b, meeting.point);
    let (a_car, b_car) = (*a.1, *b.1);
    let (mut a_status, mut b_status) = (a.7, b.7);
    strike(
        meeting,
        (a_car, &a_stats),
        (b_car, &b_stats),
        &mut b_status,
        out,
    );
    let turned = meeting.turned();
    strike(
        &turned,
        (b_car, &b_stats),
        (a_car, &a_stats),
        &mut a_status,
        out,
    );
}

/// What the first car of a meeting does to the second.
fn strike(
    meeting: &Meeting,
    (by, by_stats): (Vehicle, &VehicleStats),
    (victim, stats): (Vehicle, &VehicleStats),
    status: &mut Status,
    out: &mut Effects,
) {
    let hit = |closing| ram_damage(by_stats, stats, closing, meeting.brought);
    let (amount, crush) = hit(meeting.closing);
    let amount = amount - hit(meeting.paid).0;
    if amount <= 0.0 {
        return;
    }
    out.damage.write(DealDamage {
        target: meeting.b,
        from: Some(by.slot),
        source: if crush {
            DamageSource::Crush
        } else {
            DamageSource::Ram
        },
        amount,
        point: meeting.point,
        direction: meeting.normal,
    });
    if !crush || status.shielded > 0.0 {
        return;
    }
    out.fx.write(FxCue::Crushed {
        victim: victim.slot,
        by: Some(by.slot),
        point: meeting.point,
    });
    if rolls_over(&by, &victim) {
        status.squash = 1.0;
    } else {
        status.squash = (status.squash + CRUSH_SQUASH).min(1.0);
        let along = meeting.normal.with_y(0.0).normalize_or_zero();
        let share = (meeting.closing / CRUSH_FULL_LAUNCH).min(1.0);
        out.knocks.write(Knock {
            target: meeting.b,
            impulse: (along + Vec3::Y * CRUSH_LIFT) * kick(CRUSH_LAUNCH * share, stats.mass),
            point: meeting.point,
        });
    }
}

/// Tracks and monster wheels climb what is lower than they are. Everything else throws it away.
pub fn rolls_over(by: &Vehicle, victim: &Vehicle) -> bool {
    let climbs = matches!(by.spec().class, VehicleClass::Tank | VehicleClass::Crawler);
    climbs && victim.spec().size.y < by.spec().size.y
}

/// A car against a prop, a sentry or the room. `meeting.a` is the car.
fn car_meets_thing(
    commands: &mut Commands,
    bodies: &Bodies,
    flung: &mut Query<&mut Flung>,
    meeting: &Meeting,
    out: &mut Effects,
) {
    let Ok(car) = bodies.cars.get(meeting.a) else {
        return;
    };
    let (_, vehicle, _, own_stats, ..) = car;
    let slot = vehicle.slot;
    let (stats, closing) = (*own_stats, meeting.closing);
    out.fx.write(FxCue::Ram {
        a: slot,
        b: None,
        point: meeting.point,
        normal: meeting.normal,
        strength: closing * stats.mass,
    });

    if let Ok(sentry) = bodies.sentries.get(meeting.b) {
        // No crumple zone and no crew: one good hit may finish it.
        let trailer = VehicleStats {
            mass: SENTRY_MASS,
            ram_resist: 1.0,
            hit_points: f32::INFINITY,
            ..stats
        };
        let (amount, _) = ram_damage(&stats, &trailer, closing, meeting.brought);
        if amount > 0.0 && sentry.owner != slot {
            out.damage.write(DealDamage {
                target: meeting.b,
                from: Some(slot),
                source: DamageSource::Ram,
                amount,
                point: meeting.point,
                direction: meeting.normal,
            });
        }
        return;
    }

    if let Ok((mass, breaks)) = bodies.props.get(meeting.b) {
        let speed_in = closing * meeting.brought;
        if breaks && speed_in > PROP_BREAK_SPEED {
            out.damage.write(DealDamage {
                target: meeting.b,
                from: Some(slot),
                source: DamageSource::Ram,
                amount: (speed_in - PROP_BREAK_SPEED)
                    * PROP_RAM_DAMAGE
                    * stats.ram_power
                    * (stats.mass / KICK_MASS).sqrt(),
                point: meeting.point,
                direction: meeting.normal,
            });
        }
        // Something loose flew into the car: somebody may have thrown it.
        let mass = mass.value();
        let jolt = closing * (1.0 - meeting.brought) * mass / (mass + stats.mass) * RAM_BOUNCE;
        if jolt > PROP_FREE_JOLT {
            let thrower = flung.get(meeting.b).ok().filter(|f| f.left > 0.0);
            out.damage.write(DealDamage {
                target: meeting.a,
                from: thrower.map(|f| f.by).filter(|by| *by != slot),
                source: DamageSource::Hazard,
                amount: (jolt - PROP_FREE_JOLT) * PROP_DAMAGE,
                point: meeting.point,
                direction: -meeting.normal,
            });
        } else if speed_in > PROP_FLING_SPEED {
            mark_flung(commands, flung, meeting.b, slot);
        }
        return;
    }

    // The room. Walls only make a noise; falling from the furniture hurts.
    let fall = closing - FALL_FREE_SPEED;
    if fall > 0.0 && meeting.normal.y < -0.6 {
        out.damage.write(DealDamage {
            target: meeting.a,
            from: None,
            source: DamageSource::Fall,
            amount: (fall * FALL_DAMAGE).min(stats.hit_points * FALL_WORST_SHARE),
            point: meeting.point,
            direction: Vec3::Y,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::{Loadout, PrimaryWeapon};
    use crate::shells::Shell;

    fn stats(shell: Shell) -> VehicleStats {
        VehicleStats::from_loadout(&Loadout::stock(shell))
    }

    #[test]
    fn gentle_pushing_costs_nothing() {
        let (tank, buggy) = (stats(Shell::Thimble), stats(Shell::Dustmite));
        for brought in [0.0, 0.5, 1.0] {
            assert_eq!(ram_damage(&tank, &buggy, 4.2, brought).0, 0.0);
            assert_eq!(ram_damage(&buggy, &tank, 36.0, brought).0, 0.0);
        }
    }

    #[test]
    fn a_tank_crushes_a_buggy_and_a_buggy_hurts_itself_on_a_tank() {
        let (tank, buggy) = (stats(Shell::Thimble), stats(Shell::Dustmite));
        let (hit, crush) = ram_damage(&tank, &buggy, tank.top_speed, 1.0);
        assert!(crush && hit > buggy.hit_points * 0.5, "{hit}");
        // The buggy drives into the tank: the tank barely notices, the buggy does, no crush.
        let (on_tank, _) = ram_damage(&buggy, &tank, 54.0, 1.0);
        let (on_buggy, crushed) = ram_damage(&tank, &buggy, 54.0, 0.0);
        assert!(on_tank < tank.hit_points * 0.02, "{on_tank}");
        assert!(!crushed && on_buggy > 8.0, "{on_buggy}");
    }

    /// The signature of the game: a heavy car that gets there with some speed is worth more than a
    /// long burst of nails, and the numbers know who is light.
    #[test]
    fn a_heavy_hit_is_worth_more_than_two_seconds_of_nails() {
        let nails = PrimaryWeapon::NailGatling.spec();
        let burst = 2.0 * nails.damage / nails.interval * 0.6;
        let share = |by: Shell, on: Shell, speed: f32| {
            let (amount, crush) = ram_damage(&stats(by), &stats(on), speed, 1.0);
            assert!(crush, "{by:?} into {on:?} is no crush");
            assert!(
                amount > burst,
                "{by:?} into {on:?}: {amount} against {burst}"
            );
            amount / stats(on).hit_points
        };
        let rig_on_street = share(Shell::Longhaul, Shell::Nightshift, 27.0);
        assert!((0.4..0.75).contains(&rig_on_street), "{rig_on_street}");
        let rig_on_buggy = share(Shell::Longhaul, Shell::Dustmite, 27.0);
        assert!(rig_on_buggy > rig_on_street, "{rig_on_buggy}");
        assert!(share(Shell::BigGulch, Shell::Dustmite, 27.0) > 0.5);
        assert!(share(Shell::Bulwark, Shell::Nightshift, 19.0) > 0.4);
        // Muscle cars are no juggernauts, not even head-on with everything they have.
        let (a, b) = (stats(Shell::Brickhouse), stats(Shell::Nightshift));
        let (even, crush) = ram_damage(&a, &b, a.top_speed + b.top_speed, 0.5);
        assert!(!crush && even <= b.hit_points * RAM_WORST_SHARE, "{even}");
    }

    #[test]
    fn equal_cars_need_speed_and_the_right_angle() {
        let (a, b) = (stats(Shell::Brickhouse), stats(Shell::Nightshift));
        let square = ram_damage(&a, &b, 51.0, 1.0).0;
        let swipe = ram_damage(&a, &b, 51.0 * 0.2, 1.0).0;
        assert!(square > b.hit_points * 0.1 && square < b.hit_points * 0.4);
        assert!(swipe < 1.0, "{swipe}");
    }

    #[test]
    fn one_crash_counts_once() {
        let mut crashes = Crashes::default();
        let pair = (Entity::from_bits(1), Entity::from_bits(2));
        assert_eq!(crashes.note(pair, 40.0), 0.0);
        assert_eq!(crashes.note((pair.1, pair.0), 38.0), 40.0);
        assert_eq!(crashes.note(pair, 50.0), 40.0);
        for _ in 0..((CRASH_MEMORY / TICK) as usize + 1) {
            crashes.tick();
        }
        assert_eq!(crashes.note(pair, 30.0), 0.0);
    }
}
