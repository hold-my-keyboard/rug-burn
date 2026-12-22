//! Cars that are no longer in the game although nobody wrecked them: fallen out of the room, off the
//! course, wedged in a corner or lying on the roof. They are wrecked or put back.

use super::book::{Ledger, SeatBook};
use super::config::{GameMode, MatchConfig};
use super::ground::{Field, Footprint, Pose, Start};
use super::state::{Combatant, MatchPhase, MatchState, Score};
use super::stats::SeatStats;
use super::tracking::is_tipped;
use crate::arena::ArenaInfo;
use crate::combat::{DamageSource, Health, Status};
use crate::fx::FxCue;
use crate::nav::{NavGraph, NodeId};
use crate::shells::Shell;
use crate::units::TICK;
use crate::vehicle::{DriveInput, Vehicle, VehicleState, Wheels};
use avian3d::prelude::*;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;

/// Somebody who falls out of the room this soon after a hit was pushed.
const PUSH_SECONDS: f32 = 6.0;
/// A driver who pushes the pedal and stays within this many units for this long is stuck.
const STUCK_ROOM: f32 = 3.0;
const STUCK_SECONDS: f32 = 6.0;
/// Slower than this a car is at rest.
const AT_REST: f32 = 3.0;
/// Cars right themselves after a moment. If that does not work for this long, somebody helps.
const TIPPED_SECONDS: f32 = 5.0;
/// Hold the button this long to be put back.
const RESET_HOLD: f32 = 1.2;
/// The button does not work this soon after a hit: it is no escape hatch.
const RESET_CALM: f32 = 4.0;
/// Race: this far below the course for this long is fallen off, if the way back up is longer than
/// starting again at the last gate. Nobody has to watch the fall to its end.
const FALLEN_DEPTH: f32 = 12.0;
const FALLEN_SECONDS: f32 = 0.5;
/// Units of road that a car had better drive back up on its own.
const WAY_BACK: f32 = 90.0;
/// Seconds a car that was put back cannot be hurt.
const PUT_BACK_SHIELD: f32 = 2.0;
/// Seconds to look for a free place before the car is given up.
const PATIENCE: f32 = 3.0;
/// Places on the road map that are tried, the closest ones, before the spawn points.
const ROADS_TRIED: usize = 12;

/// Whether a car hangs over an edge or on something: at rest with at most half of its wheels on the
/// ground. No pedal helps there.
fn is_hanging(vehicle: &Vehicle, motion: &VehicleState, velocity: Vec3) -> bool {
    velocity.length() < AT_REST && usize::from(motion.grounded) * 2 <= vehicle.spec().wheels.len()
}

/// Notices cars that fell, tipped over or got stuck.
pub(super) fn watch_cars(
    arena: Res<ArenaInfo>,
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    ledger: Res<Ledger>,
    mut cars: Query<(
        &Vehicle,
        &Position,
        &Rotation,
        &LinearVelocity,
        &DriveInput,
        &VehicleState,
        &mut Health,
    )>,
    mut seats: Query<(&Combatant, &Score, &mut SeatBook, &mut SeatStats)>,
    mut fx: MessageWriter<FxCue>,
) {
    let walls = arena.bounds_max != arena.bounds_min;
    let race = config.mode == GameMode::RaceToKill && !ledger.course.is_empty();
    for (vehicle, position, rotation, velocity, input, motion, mut health) in &mut cars {
        if !health.alive() {
            continue;
        }
        let p = position.0;
        // Written so that a position that is not a number counts as outside.
        let inside = p.cmpge(arena.bounds_min).all() && p.cmple(arena.bounds_max).all();
        let outside = !p.is_finite() || (walls && !inside);
        let Some((seat, score, mut book, mut stats)) =
            seats.iter_mut().find(|s| s.0.slot == vehicle.slot)
        else {
            // A car without a seat: test drives and the menu.
            continue;
        };
        if outside {
            if race && state.phase == MatchPhase::Live {
                stats.falls += u16::from(!book.rescue);
                book.rescue = true;
                continue;
            }
            let pusher = book
                .hits
                .iter()
                .filter(|h| state.elapsed - h.last < PUSH_SECONDS)
                .max_by(|a, b| a.last.total_cmp(&b.last))
                .map(|h| h.by);
            health.current = 0.0;
            fx.write(FxCue::Wrecked {
                slot: vehicle.slot,
                by: pusher,
                source: DamageSource::Fall,
                point: if p.is_finite() {
                    p
                } else {
                    book.last_pos.unwrap_or_default()
                },
            });
            continue;
        }
        if state.phase != MatchPhase::Live {
            continue;
        }

        let count = |timer: &mut f32, on: bool| {
            *timer = if on { *timer + TICK } else { 0.0 };
            *timer
        };
        book.reset_pause = (book.reset_pause - TICK).max(0.0);
        let mut rescue = false;
        let mut fallen = false;

        if book.anchor.distance(p) > STUCK_ROOM {
            book.anchor = p;
            book.stuck = 0.0;
        }
        // Who hangs somewhere need not press on, but a person has to have tried: they may have parked
        // like that. Letting go of the pedals for a moment does not start the clock anew.
        let trying = input.throttle.abs() > 0.3 || input.strafe.abs() > 0.3;
        let hanging = is_hanging(vehicle, motion, velocity.0);
        if trying || hanging && (seat.bot.is_some() || book.stuck > 0.0) {
            book.stuck += TICK;
        } else {
            book.stuck = (book.stuck - TICK * 0.5).max(0.0);
        }
        rescue |= book.stuck > STUCK_SECONDS;

        let tipped = is_tipped(rotation.0, velocity.0);
        rescue |= count(&mut book.tipped, tipped) > TIPPED_SECONDS;

        let calm = book
            .hits
            .iter()
            .all(|h| state.elapsed - h.last > RESET_CALM);
        rescue |= count(&mut book.reset_held, input.flip) > RESET_HOLD && calm;

        if race {
            let gate = score.gate as usize;
            let place = ledger.course.locate(gate, p);
            let below = place.point.y - p.y > FALLEN_DEPTH;
            fallen = count(&mut book.fallen, below) > FALLEN_SECONDS
                && starting_again_is_shorter(&ledger, &arena.nav, p, gate);
            rescue |= fallen;
        }
        if rescue && book.reset_pause <= 0.0 && !book.rescue {
            book.rescue = true;
            stats.falls += u16::from(fallen);
        }
    }
}

/// Whether a car is better off at the last gate than where it is now.
fn starting_again_is_shorter(ledger: &Ledger, nav: &NavGraph, p: Vec3, gate: usize) -> bool {
    let from_gate = ledger.course.leg_length(gate);
    // No known way from here means there is none.
    ledger
        .course
        .road(nav, p, gate)
        .is_none_or(|from_here| from_here > from_gate + WAY_BACK)
}

/// The parts of a car that change when it is lifted to another place.
#[derive(QueryData)]
#[query_data(mutable)]
pub(super) struct Body {
    entity: Entity,
    vehicle: &'static Vehicle,
    position: &'static mut Position,
    rotation: &'static mut Rotation,
    velocity: &'static mut LinearVelocity,
    spin: &'static mut AngularVelocity,
    motion: &'static mut VehicleState,
    wheels: &'static mut Wheels,
    status: &'static mut Status,
    health: &'static mut Health,
}

/// Puts the cars that need it back on the floor, or on the course and rolling.
pub(super) fn put_back(
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    ledger: Res<Ledger>,
    mut seats: Query<(&Combatant, &Score, &mut SeatBook, &mut SeatStats)>,
    mut access: ParamSet<(Field, Query<Body>)>,
    mut fx: MessageWriter<FxCue>,
) {
    if state.phase != MatchPhase::Live {
        return;
    }
    let mut waiting: Vec<_> = seats.iter_mut().filter(|s| s.2.rescue).collect();
    waiting.sort_by_key(|s| s.0.slot);
    for (seat, score, mut book, mut stats) in waiting {
        let car = access
            .p1()
            .iter()
            .find(|car| car.vehicle.slot == seat.slot && car.health.alive())
            .map(|car| (car.entity, car.vehicle.shell, car.position.0));
        let Some((entity, shell, from)) = car else {
            // Wrecked in the meantime. The next car starts fresh.
            book.rescue = false;
            continue;
        };
        let start = {
            let field = access.p0();
            let taken = field.footprints(Some(entity));
            let gate = score.gate as usize;
            let on_course = (config.mode == GameMode::RaceToKill)
                .then(|| field.on_course(shell, &ledger, &book, gate, &taken, Some(entity)))
                .flatten();
            on_course.or_else(|| nearby(&field, shell, from, &taken, entity).map(Start::standing))
        };
        let mut cars = access.p1();
        let Ok(mut car) = cars.get_mut(entity) else {
            continue;
        };
        let Some(start) = start else {
            book.waiting += TICK;
            if book.waiting > PATIENCE {
                car.health.current = 0.0;
                fx.write(FxCue::Wrecked {
                    slot: seat.slot,
                    by: None,
                    source: DamageSource::Fall,
                    point: from,
                });
            }
            continue;
        };
        let pose = start.pose;
        car.position.0 = pose.position;
        car.rotation.0 = pose.rotation;
        car.velocity.0 = start.velocity();
        car.spin.0 = Vec3::ZERO;
        *car.wheels = start.wheels(shell);
        car.motion.stuck_time = 0.0;
        car.motion.air_time = 0.0;
        car.status.shielded = car.status.shielded.max(PUT_BACK_SHIELD);
        stats.resets += 1;
        book.setbacks = book.setbacks.saturating_add(1);
        book.moved(pose.position);
        fx.write(FxCue::PutBack {
            slot: seat.slot,
            from,
            point: pose.position,
        });
    }
}

/// The closest place on the roads, or else the closest spawn point, where the car fits.
fn nearby(
    field: &Field,
    shell: Shell,
    from: Vec3,
    taken: &[Footprint],
    car: Entity,
) -> Option<Pose> {
    let nav = &field.arena.nav;
    let closest = |mut places: Vec<(Vec3, f32)>| {
        places.retain(|(p, _)| p.distance(from) > STUCK_ROOM);
        places.sort_by(|a, b| a.0.distance(from).total_cmp(&b.0.distance(from)));
        places
    };
    // Facing along the road, not into the wall beside it.
    let roads = nav.nodes.iter().enumerate().map(|(id, node)| {
        let ahead = nav
            .links_from(id as NodeId)
            .next()
            .map_or(Vec3::NEG_Z, |l| nav.node(l.to).position - node.position);
        (node.position, (-ahead.x).atan2(-ahead.z))
    });
    let spawns = field.arena.spawns.iter().map(|s| (s.position, s.yaw));
    closest(roads.collect())
        .into_iter()
        .take(ROADS_TRIED)
        .chain(closest(spawns.collect()))
        .find_map(|(place, yaw)| {
            field
                .settle(place, yaw)
                .filter(|pose| field.is_clear(shell, *pose, taken, Some(car)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::SlotId;

    #[test]
    fn a_car_on_half_of_its_wheels_hangs() {
        let tank = Vehicle {
            slot: SlotId(0),
            shell: Shell::Thimble,
        };
        let wheels = tank.spec().wheels.len() as u8;
        let on = |grounded: u8| VehicleState {
            grounded,
            ..default()
        };
        assert!(is_hanging(&tank, &on(wheels / 2), Vec3::ZERO));
        assert!(!is_hanging(&tank, &on(wheels), Vec3::ZERO));
        assert!(
            !is_hanging(&tank, &on(0), Vec3::X * 20.0),
            "a jump is not over yet"
        );
    }
}
