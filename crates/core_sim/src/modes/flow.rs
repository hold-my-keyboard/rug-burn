//! The course of a match: start, countdown, clock, ranking, and who has won.

use super::book::{Ledger, SeatBook};
use super::config::{GameMode, MatchConfig};
use super::course::Course;
use super::results::MatchResults;
use super::state::{
    Combatant, EndMatch, Ghost, MatchEntity, MatchPhase, MatchState, Score, StartMatch,
};
use super::stats::SeatStats;
use super::{king, roster};
use crate::arena::{ArenaInfo, ResetArena};
use crate::combat::{GroundPatch, Projectile, Sentry};
use crate::fx::{Announcement, FxCue};
use crate::loadout::{Loadout, SecondaryWeapon};
use crate::rng::SimRng;
use crate::units::TICK;
use crate::vehicle::{DriveInput, Simulated, SlotId};
use bevy::prelude::*;
use std::cmp::Ordering;

/// Seconds before the green light. The half gives everybody a moment to look around before "3".
const COUNTDOWN: f32 = 3.5;
/// Somebody alone in the room (a test drive) has nobody to wait for.
const COUNTDOWN_ALONE: f32 = 0.5;
/// A tie gets this many seconds to be broken. Then the finer points of the ranking decide.
const SUDDEN_DEATH: f32 = 60.0;
/// Below this many points the lead is only an accident and not worth a call.
const LEAD_WORTH: u32 = 3;

/// Everything that belongs to a match and has to go when it ends.
type Leftovers = Or<(
    With<MatchEntity>,
    With<Projectile>,
    With<GroundPatch>,
    With<Sentry>,
)>;

pub(super) fn end_match(
    mut commands: Commands,
    mut requests: MessageReader<EndMatch>,
    leftovers: Query<Entity, Leftovers>,
    mut state: ResMut<MatchState>,
    mut results: ResMut<MatchResults>,
    mut ledger: ResMut<Ledger>,
) {
    if requests.read().last().is_none() {
        return;
    }
    for entity in &leftovers {
        commands.entity(entity).despawn();
    }
    *state = MatchState::default();
    *results = MatchResults::default();
    // Also forgets a match that was waiting for the arena.
    *ledger = Ledger::default();
}

pub(super) fn start_match(
    mut commands: Commands,
    mut requests: MessageReader<StartMatch>,
    leftovers: Query<Entity, Leftovers>,
    arena: Res<ArenaInfo>,
    mut config: ResMut<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut results: ResMut<MatchResults>,
    mut ledger: ResMut<Ledger>,
    mut rng: ResMut<SimRng>,
    mut reset: MessageWriter<ResetArena>,
) {
    let Some(request) = requests.read().last().cloned().or(ledger.request.take()) else {
        return;
    };
    if arena.spawns.is_empty() {
        // The arena is still being built. Its owner may take a few seconds for that.
        ledger.request = Some(request);
        return;
    }
    for entity in &leftovers {
        commands.entity(entity).despawn();
    }
    reset.write(ResetArena);
    let rules = request.config.clone().normalized();
    *rng = SimRng::seeded(rules.seed);
    *results = MatchResults::default();
    *ledger = Ledger::new(rules.seed);
    ledger.spawn_used = vec![f32::NEG_INFINITY; arena.spawns.len()];
    if rules.mode == GameMode::RaceToKill {
        ledger.course = Course::new(&arena.checkpoints, &arena.nav);
        if ledger.course.is_empty() {
            warn!("this arena has no race course, the race is only a deathmatch");
        }
    }

    let seats = roster::plan(&rules, &request.seats, &mut ledger.rng);
    let grid = roster::grid_order(&seats, &mut ledger.rng);
    let alone = seats.len() == 1 && rules.mode != GameMode::RaceToKill;
    for (index, (planned, place)) in seats.into_iter().zip(grid).enumerate() {
        let gate = ledger.course.first_gate();
        roster::spawn_seat(&mut commands, SlotId(index as u8), planned, place, gate);
    }
    *state = MatchState {
        phase: MatchPhase::Countdown,
        clock: if alone { COUNTDOWN_ALONE } else { COUNTDOWN },
        ..default()
    };
    if rules.mode == GameMode::KingOfTheDresser {
        king::place_first_zone(&mut state, &rules, &arena, &mut ledger.rng);
    }
    *config = rules;
}

/// Runs the clocks and gives the signals that depend on nothing else.
pub(super) fn run_clock(
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut fx: MessageWriter<FxCue>,
) {
    if matches!(state.phase, MatchPhase::Idle | MatchPhase::Over) {
        return;
    }
    let before = state.clock;
    state.advance(TICK);
    let passed = |second: f32| before > second && state.clock <= second;
    match state.phase {
        MatchPhase::Countdown => {
            for count in (1..=3u8).filter(|n| passed(f32::from(*n))) {
                fx.write(FxCue::Announce(Announcement::Countdown(count)));
            }
            if state.clock <= 0.0 {
                state.phase = MatchPhase::Live;
                state.clock = config.time_limit();
                fx.write(FxCue::Announce(Announcement::Go));
            }
        }
        MatchPhase::Live
            if passed(MatchState::LAST_MINUTE)
                && config.has_last_minute()
                && !state.closing
                && !state.sudden_death =>
        {
            fx.write(FxCue::Announce(Announcement::OneMinuteLeft));
        }
        _ => {}
    }
}

/// Nobody drives before the green light or after the final whistle, a car on its victory lap does
/// not shoot, and at the start of a race nobody does. Runs on every copy of the game, between the
/// drivers and everything that obeys them.
pub(super) fn hold_cars(
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    mut cars: Query<(&mut DriveInput, Option<&Loadout>, Has<Ghost>), With<Simulated>>,
) {
    let locked = matches!(state.phase, MatchPhase::Countdown | MatchPhase::Over);
    let truce = state.weapons_locked_for(&config) > 0.0;
    for (mut input, loadout, ghost) in &mut cars {
        if locked {
            *input = DriveInput {
                handbrake: true,
                aim_yaw: input.aim_yaw,
                aim_pitch: input.aim_pitch,
                ..default()
            };
        } else if ghost || truce {
            input.fire_primary = false;
            input.fire_secondary = false;
            // The same key that hops and digs lets go of the trailer with the gun on it.
            let trailer = loadout.is_some_and(|l| l.secondary == SecondaryWeapon::SentryTrailer);
            if ghost || trailer {
                input.action = false;
            }
        }
    }
}

/// Keeps everybody's rank, and calls changes at the top. A race calls its own, at the gates.
pub(super) fn rank_seats(
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    mut ledger: ResMut<Ledger>,
    mut seats: Query<(&Combatant, &mut Score, &SeatBook)>,
    mut fx: MessageWriter<FxCue>,
) {
    if !matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live) {
        return;
    }
    let mut order: Vec<(SlotId, Score, f32)> = seats
        .iter()
        .map(|(seat, score, book)| (seat.slot, *score, book.progress))
        .collect();
    order.sort_by(|a, b| compare(config.mode, a, b));
    for (seat, mut score, _) in &mut seats {
        let place = order.iter().position(|o| o.0 == seat.slot);
        let rank = place.map_or(0, |p| p as u8 + 1);
        // Only touched when it changes, so that it is only sent when it changes.
        if score.rank != rank {
            score.rank = rank;
        }
    }

    if state.phase != MatchPhase::Live || config.mode == GameMode::RaceToKill {
        return;
    }
    if config.has_teams() {
        let [first, second] = state.team_score;
        if first == second || first.max(second) < LEAD_WORTH {
            return;
        }
        let team = u8::from(second > first);
        let before = ledger.leading_team.replace(team);
        if before.is_some_and(|b| b != team) {
            fx.write(FxCue::Announce(Announcement::TeamLeadTaken { team }));
        }
    } else if let [(by, best, _), rest @ ..] = &order[..]
        && best.points >= LEAD_WORTH
        && best.points > rest.first().map_or(0, |second| second.1.points)
    {
        let before = ledger.leader.replace(*by);
        if before.is_some_and(|b| b != *by) {
            fx.write(FxCue::Announce(Announcement::LeadTaken { by: *by }));
        }
    }
}

/// Who is ahead of whom. Never equal, so that no two seats share a rank.
fn compare(mode: GameMode, a: &(SlotId, Score, f32), b: &(SlotId, Score, f32)) -> Ordering {
    let ((slot_a, a, progress_a), (slot_b, b, progress_b)) = (a, b);
    let main = match mode {
        GameMode::RaceToKill => {
            // Not home yet sorts behind everybody who is.
            let place = |s: &Score| if s.finish == 0 { u8::MAX } else { s.finish };
            place(a)
                .cmp(&place(b))
                .then(progress_b.total_cmp(progress_a))
        }
        GameMode::KingOfTheDresser => b.zone_seconds.total_cmp(&a.zone_seconds),
        GameMode::Deathmatch | GameMode::TeamDemolition => b.points.cmp(&a.points),
    };
    main.then(b.wrecks.cmp(&a.wrecks))
        .then(a.deaths.cmp(&b.deaths))
        .then(b.assists.cmp(&a.assists))
        .then(slot_a.cmp(slot_b))
}

/// One side of the contest: a seat, or a team.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Side {
    points: u32,
    /// Who wins if nothing breaks a tie: the lowest. No two sides have the same.
    standing: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    PlayOn,
    SuddenDeath,
    /// The side with this index has won.
    Won(usize),
}

/// Everything about the end of a match that is decided by points.
fn verdict(sides: &[Side], limit: u32, time_is_up: bool, sudden_death: bool) -> Verdict {
    let most = sides.iter().map(|s| s.points).max().unwrap_or(0);
    let mut front = sides.iter().enumerate().filter(|(_, s)| s.points == most);
    let (Some((first, _)), second) = (front.next(), front.next()) else {
        return Verdict::PlayOn;
    };
    let alone = second.is_none();
    if alone && (time_is_up || sudden_death || (limit > 0 && most >= limit)) {
        return Verdict::Won(first);
    }
    if !time_is_up {
        return Verdict::PlayOn;
    }
    if !sudden_death {
        return Verdict::SuddenDeath;
    }
    let winner = sides
        .iter()
        .enumerate()
        .filter(|(_, s)| s.points == most)
        .min_by_key(|(_, s)| s.standing);
    Verdict::Won(winner.map_or(first, |(i, _)| i))
}

/// Ends the match when it is decided.
pub(super) fn judge(
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    ledger: Res<Ledger>,
    seats: Query<(&Combatant, &Score, &SeatStats)>,
    mut fx: MessageWriter<FxCue>,
) {
    if state.phase != MatchPhase::Live || seats.is_empty() {
        return;
    }
    let time_is_up = state.clock <= 0.0;
    let mut sorted: Vec<_> = seats.iter().collect();
    sorted.sort_by_key(|s| s.0.slot);
    let decision = if config.mode == GameMode::RaceToKill && !ledger.course.is_empty() {
        let everybody_home = ledger.finished as usize >= sorted.len();
        if everybody_home || time_is_up {
            sorted
                .iter()
                .position(|s| s.1.rank == 1)
                .map_or(Verdict::PlayOn, Verdict::Won)
        } else {
            Verdict::PlayOn
        }
    } else {
        let sides: Vec<Side> = if config.has_teams() {
            // Level to the end: the team that lost fewer cars, then the one that did more damage.
            let mut deaths = [0u32; 2];
            let mut damage = [0.0f32; 2];
            for (seat, score, stats) in &sorted {
                deaths[seat.team as usize & 1] += u32::from(score.deaths);
                damage[seat.team as usize & 1] += stats.damage_dealt;
            }
            let second_is_better = deaths[1]
                .cmp(&deaths[0])
                .then(damage[0].total_cmp(&damage[1]))
                .is_lt();
            [0, 1]
                .map(|team| Side {
                    points: state.team_score[team],
                    standing: u8::from((team == 0) == second_is_better),
                })
                .to_vec()
        } else {
            sorted
                .iter()
                .map(|(_, score, _)| Side {
                    points: score.points,
                    standing: score.rank,
                })
                .collect()
        };
        verdict(&sides, config.score_limit, time_is_up, state.sudden_death)
    };
    match decision {
        Verdict::PlayOn => {}
        Verdict::SuddenDeath => {
            state.sudden_death = true;
            state.clock = SUDDEN_DEATH;
            fx.write(FxCue::Announce(Announcement::SuddenDeath));
        }
        Verdict::Won(side) => {
            if config.has_teams() {
                state.winning_team = Some(side as u8);
            } else {
                state.winner = sorted.get(side).map(|s| s.0.slot);
            }
            state.phase = MatchPhase::Over;
            state.clock = 0.0;
            fx.write(FxCue::Announce(Announcement::MatchOver {
                winner: state.winner,
                team: state.winning_team,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(points: &[u32]) -> Vec<Side> {
        points
            .iter()
            .map(|p| Side {
                points: *p,
                ..default()
            })
            .collect()
    }

    #[test]
    fn a_match_ends_at_the_limit_with_somebody_alone_in_front() {
        assert_eq!(verdict(&sides(&[3, 9]), 10, false, false), Verdict::PlayOn);
        assert_eq!(verdict(&sides(&[3, 10]), 10, false, false), Verdict::Won(1));
        assert_eq!(
            verdict(&sides(&[10, 10]), 10, false, false),
            Verdict::PlayOn,
            "two at the limit in the same tick"
        );
        assert_eq!(verdict(&sides(&[3, 50]), 0, false, false), Verdict::PlayOn);
    }

    #[test]
    fn a_tie_goes_to_sudden_death_and_the_next_point_wins() {
        assert_eq!(verdict(&sides(&[4, 2]), 10, true, false), Verdict::Won(0));
        assert_eq!(
            verdict(&sides(&[4, 4, 1]), 10, true, false),
            Verdict::SuddenDeath
        );
        assert_eq!(
            verdict(&sides(&[4, 4, 1]), 10, false, true),
            Verdict::PlayOn
        );
        assert_eq!(
            verdict(&sides(&[4, 5, 1]), 10, false, true),
            Verdict::Won(1)
        );
    }

    #[test]
    fn a_tie_that_survives_sudden_death_goes_to_the_better_rank() {
        let mut level = sides(&[4, 4, 3, 4]);
        for (side, standing) in level.iter_mut().zip([3, 2, 1, 4]) {
            side.standing = standing;
        }
        assert_eq!(verdict(&level, 10, true, true), Verdict::Won(1));
        assert_eq!(verdict(&sides(&[0, 0]), 10, true, true), Verdict::Won(0));
    }

    #[test]
    fn racers_who_are_home_stay_in_front_of_everybody_else() {
        let racer = |slot, finish, progress| {
            let score = Score {
                finish,
                ..default()
            };
            (SlotId(slot), score, progress)
        };
        let mut order = [
            racer(0, 0, 900.0),
            racer(1, 2, 950.0),
            racer(2, 0, 990.0),
            racer(3, 1, 940.0),
        ];
        order.sort_by(|a, b| compare(GameMode::RaceToKill, a, b));
        assert_eq!(order.map(|o| o.0.0), [3, 1, 2, 0]);
    }
}
