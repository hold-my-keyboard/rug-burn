//! Whole matches without a window: twelve simple drivers, every mode, from the countdown to the
//! results and back.

mod rules;
mod stage;

use core_sim::prelude::*;
use stage::{Drivers, Stage, person};

fn rules(mode: GameMode, seed: u64) -> MatchConfig {
    MatchConfig {
        seed,
        ..MatchConfig::for_mode(mode)
    }
}

fn count(calls: &[Announcement], what: impl Fn(&Announcement) -> bool) -> usize {
    calls.iter().filter(|c| what(c)).count()
}

/// Plays a match to the end, checks what every match has in common, and restarts.
fn whole_match(config: MatchConfig) -> Stage {
    let mut stage = Stage::new();
    stage.start(config.clone(), vec![person("Robin", Shell::Brickhouse)]);
    assert_eq!(stage.state().phase, MatchPhase::Countdown);
    assert_eq!(stage.seats().len(), 12);
    let began = std::time::Instant::now();
    let length = stage.play(config.time_limit() + 70.0);
    let calls = stage.calls();
    let wrecks = stage.log().wrecked.len();
    println!(
        "{}: {length:.0} s in {:.1} s, {wrecks} wrecks, {} put back, {:?}",
        config.mode.label(),
        began.elapsed().as_secs_f32(),
        stage.log().put_back.len(),
        stage.state(),
    );
    use Announcement as A;
    assert_eq!(
        calls[..4],
        [A::Countdown(3), A::Countdown(2), A::Countdown(1), A::Go]
    );
    assert_eq!(count(&calls, |c| matches!(c, A::MatchOver { .. })), 1);

    let results = stage.results().clone();
    assert_eq!(results.seats.len(), 12);
    let places: Vec<u8> = results.seats.iter().map(|s| s.place).collect();
    assert_eq!(places, (1..=12).collect::<Vec<u8>>());
    if results.has_teams {
        assert!(results.winning_team.is_some() && results.winner.is_none());
    } else {
        assert_eq!(results.winner, Some(results.seats[0].slot));
    }
    let deaths: u16 = results.seats.iter().map(|s| s.score.deaths).sum();
    assert_eq!(usize::from(deaths), wrecks);
    for award in &results.awards {
        let name = &results.seat(award.slot).unwrap().name;
        println!("  {}: {name}. {}", award.title(), award.line);
    }
    for seat in &results.seats {
        println!(
            "  {:2} {:16} {:2} wrecks {:2} deaths {:3} points, {:.0} units",
            seat.place,
            seat.name,
            seat.score.wrecks,
            seat.score.deaths,
            seat.score.points,
            seat.stats.distance
        );
        assert!(seat.stats.distance > 300.0, "{} never drove", seat.name);
    }

    stage.end();
    stage.check_empty();
    stage.start(config, vec![]);
    stage.wait_for_go();
    assert_eq!(stage.seats().len(), 12);
    assert!(stage.scores().values().all(|s| s.points == 0));
    stage
}

#[test]
fn deathmatch() {
    whole_match(MatchConfig {
        minutes: 4.0,
        score_limit: 12,
        ..rules(GameMode::Deathmatch, 1)
    });
}

#[test]
fn team_demolition() {
    whole_match(MatchConfig {
        minutes: 4.0,
        score_limit: 25,
        ..rules(GameMode::TeamDemolition, 2)
    });
}

#[test]
fn king_of_the_dresser() {
    whole_match(MatchConfig {
        minutes: 1.5,
        ..rules(GameMode::KingOfTheDresser, 3)
    });
}

#[test]
fn king_of_the_dresser_in_teams() {
    whole_match(MatchConfig {
        minutes: 1.5,
        teams: true,
        ..rules(GameMode::KingOfTheDresser, 4)
    });
}

#[test]
fn race_to_kill() {
    whole_match(rules(GameMode::RaceToKill, 5));
}

#[test]
fn the_same_seed_plays_the_same_match() {
    let play = |mode, seed| {
        let mut stage = Stage::new();
        stage.start(rules(mode, seed), vec![]);
        stage.seconds(16.0);
        stage.fingerprint()
    };
    for mode in GameMode::ALL {
        let first = play(mode, 7);
        assert!(first == play(mode, 7), "{mode:?} differs between two runs");
    }
    let mode = GameMode::Deathmatch;
    assert!(play(mode, 7) != play(mode, 8), "the seed changes nothing");
}

#[test]
fn ten_matches_in_a_row_leave_nothing_behind() {
    let mut stage = Stage::new();
    for round in 0..10u64 {
        let mode = GameMode::ALL[round as usize % 4];
        stage.start(rules(mode, round), vec![]);
        stage.seconds(8.0);
        assert_eq!(stage.seats().len(), 12);
        if round % 3 == 2 {
            // The next match may start on top of this one.
            continue;
        }
        stage.end();
        stage.check_empty();
    }
}

#[test]
fn twelve_big_rigs_fit_on_every_kind_of_start() {
    for mode in [
        GameMode::Deathmatch,
        GameMode::TeamDemolition,
        GameMode::RaceToKill,
    ] {
        for mut stage in [Stage::new(), Stage::unmarked()] {
            stage.world().insert_resource(Drivers::Nobody);
            let seats = (0..12)
                .map(|i| person(&format!("Rig {i}"), Shell::Longhaul))
                .collect();
            stage.start(rules(mode, 3), seats);
            stage.ticks(2);
            assert_eq!(stage.cars().len(), 12, "{mode:?}");
            let before: Vec<_> = (0..12).map(|i| stage.position(i)).collect();
            stage.seconds(3.0);
            for (i, from) in before.into_iter().enumerate() {
                let moved = stage.position(i as u8).distance(from);
                assert!(moved < 1.0, "{mode:?}: rig {i} moved {moved}");
            }
        }
    }
}
