//! Race-to-Kill: gates in order, laps, positions, wrong way, and the finish.

use super::book::{Ledger, SeatBook};
use super::config::{GameMode, MatchConfig};
use super::state::{Combatant, Ghost, MatchPhase, MatchState, Score};
use crate::combat::Health;
use crate::fx::{Announcement, FxCue};
use crate::layers::Layer;
use crate::units::TICK;
use crate::vehicle::{SlotId, Vehicle};
use avian3d::prelude::*;
use bevy::prelude::*;

/// A gate counts when the car goes through it or past the post this close by.
const POST_ROOM: f32 = 4.0;
/// Slower than this nobody is driving the wrong way, just turning round.
const WRONG_WAY_SPEED: f32 = 5.5;
/// Seconds against the course until it is called, and seconds with it until that is taken back.
const WRONG_WAY_AFTER: f32 = 1.1;
const RIGHT_WAY_AFTER: f32 = 0.35;
/// Somebody this far from the course is on a road of their own.
const COURSE_REACH: f32 = 45.0;
/// This close to the course line a car is on the course itself, not below or beside it.
const ON_COURSE: f32 = 10.0;
/// When the winner is home, the others get this share of an average lap, within these limits: who
/// is on the last lap can finish it.
const CLOSING_SHARE: f32 = 1.0;
const CLOSING_SECONDS: [f32; 2] = [35.0, 110.0];
/// Nobody wants to watch bots finish for longer than this.
const CLOSING_BOTS: f32 = 14.0;

/// A car that went through a gate in this tick.
struct Passing {
    slot: SlotId,
    /// Match time, finer than a tick.
    at: f32,
}

/// Follows every racer along the course.
pub(super) fn follow_racers(
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut ledger: ResMut<Ledger>,
    cars: Query<(&Vehicle, &Position, &Rotation, &LinearVelocity, &Health)>,
    mut seats: Query<(&Combatant, &mut Score, &mut SeatBook)>,
    mut fx: MessageWriter<FxCue>,
) {
    if config.mode != GameMode::RaceToKill
        || state.phase != MatchPhase::Live
        || ledger.course.is_empty()
    {
        return;
    }
    let mut passings: Vec<Passing> = Vec::new();
    for (seat, mut score, mut book) in &mut seats {
        let Some((_, position, rotation, velocity, _)) =
            cars.iter().find(|c| c.0.slot == seat.slot && c.4.alive())
        else {
            continue;
        };
        if score.finish > 0 {
            continue;
        }
        let course = &ledger.course;
        let (gate, here) = (score.gate as usize, position.0);
        if let Some(from) = book.last_pos {
            if let Some(share) = course.crossed(gate, from, here, POST_ROOM) {
                passings.push(Passing {
                    slot: seat.slot,
                    at: state.elapsed - TICK * (1.0 - share),
                });
                continue;
            }
            let after_next = (gate + 1) % course.gates.len();
            if course.crossed(after_next, from, here, POST_ROOM).is_some() {
                book.missed_gate = true;
            }
        }
        book.progress = course.progress(score.lap, gate, here);
        let place = course.locate(gate, here);
        let speed = velocity.length();
        let along = velocity.dot(place.forward);
        let nose = (rotation.0 * Vec3::NEG_Z).dot(place.forward);
        let off = place.point.distance(here);
        if off < ON_COURSE {
            book.reached = book.reached.max(place.along);
        }
        let on_course = off < COURSE_REACH;
        let against = speed > WRONG_WAY_SPEED && along < -0.5 * speed && nose < 0.0;
        let wrong = book.missed_gate || (on_course && against);
        // Turning round, being pushed or flying backwards for a moment changes nothing.
        let patience = if score.wrong_way {
            RIGHT_WAY_AFTER
        } else {
            WRONG_WAY_AFTER
        };
        if wrong == score.wrong_way {
            book.turning = 0.0;
        } else {
            book.turning += TICK;
            if book.turning >= patience {
                score.wrong_way = wrong;
                book.turning = 0.0;
            }
        }
    }

    passings.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.slot.cmp(&b.slot)));
    for passing in &passings {
        if let Some((_, mut score, mut book)) = seats.iter_mut().find(|s| s.0.slot == passing.slot)
        {
            pass_gate(
                &config,
                &mut ledger,
                passing,
                &mut score,
                &mut book,
                &mut fx,
            );
        }
    }
    if ledger.finished == 0 {
        return;
    }
    if !state.closing {
        state.closing = true;
        let lap = state.elapsed / f32::from(config.laps.max(1));
        let [least, most] = CLOSING_SECONDS;
        state.clock = state.clock.min((lap * CLOSING_SHARE).clamp(least, most));
    }
    let people_racing = seats
        .iter()
        .any(|(seat, score, _)| seat.bot.is_none() && score.finish == 0);
    if !people_racing {
        state.clock = state.clock.min(CLOSING_BOTS);
    }
}

/// One car through its next gate: laps, gaps, the lead and the finish.
fn pass_gate(
    config: &MatchConfig,
    ledger: &mut Ledger,
    passing: &Passing,
    score: &mut Score,
    book: &mut SeatBook,
    fx: &mut MessageWriter<FxCue>,
) {
    let (by, now) = (passing.slot, passing.at);
    let count = ledger.course.gates.len();
    let gate = score.gate as usize;
    book.setbacks = 0;
    book.reached = 0.0;
    book.missed_gate = false;
    book.turning = 0.0;
    score.wrong_way = false;

    // Gates since the start, this one included.
    let passed = ledger.course.passed(score.lap, gate) + 1;
    if let Some(first) = ledger.pace.get(passed - 1) {
        score.gap = (now - first).max(0.0);
    } else {
        ledger.pace.push(now);
        score.gap = 0.0;
        let before = ledger.leader.replace(by);
        if before.is_some_and(|b| b != by) {
            fx.write(FxCue::Announce(Announcement::LeadTaken { by }));
        }
    }
    score.gate = ((gate + 1) % count) as u8;
    if gate == 0 {
        score.lap += 1;
        let time = now - score.lap_started;
        score.lap_started = now;
        if score.best_lap <= 0.0 || time < score.best_lap {
            score.best_lap = time;
        }
        // The first lap starts from a standstill and says little.
        if score.lap > 1 && (ledger.fastest_lap <= 0.0 || time < ledger.fastest_lap) {
            let first = ledger.fastest_lap <= 0.0;
            ledger.fastest_lap = time;
            if !first {
                fx.write(FxCue::Announce(Announcement::FastestLap { by }));
            }
        }
        if score.lap >= config.laps {
            ledger.finished += 1;
            score.finish = ledger.finished;
            score.finish_time = now;
            fx.write(FxCue::Announce(Announcement::Finished {
                by,
                place: score.finish,
            }));
        } else if score.lap + 1 == config.laps {
            fx.write(FxCue::Announce(Announcement::FinalLap { by }));
        } else {
            fx.write(FxCue::Announce(Announcement::Lap {
                by,
                lap: score.lap + 1,
            }));
        }
    }
    book.progress = ledger.course.start_of(score.lap, score.gate as usize);
}

/// Cars that are home leave the contest. Runs on every copy of the game.
pub(super) fn release_finishers(
    mut commands: Commands,
    seats: Query<(&Combatant, &Score)>,
    cars: Query<(Entity, &Vehicle), Without<Ghost>>,
) {
    for (entity, vehicle) in &cars {
        let home = seats
            .iter()
            .any(|(seat, score)| seat.slot == vehicle.slot && score.finish > 0);
        if home {
            // Shots, wheels and other cars look for vehicles and props, not for debris.
            commands
                .entity(entity)
                .insert((Ghost, CollisionLayers::new(Layer::Debris, [Layer::World])));
        }
    }
}
