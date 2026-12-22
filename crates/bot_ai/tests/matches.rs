//! Whole matches with real bots in the real room, without a window: every mode starts, scores, ends
//! and leaves nothing behind.

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::BotPlugin;
use core_sim::prelude::*;
use std::time::Duration;

/// Every mode, and the team variant of the one that has it.
const KINDS: [(GameMode, bool); 5] = [
    (GameMode::Deathmatch, false),
    (GameMode::TeamDemolition, false),
    (GameMode::KingOfTheDresser, false),
    (GameMode::KingOfTheDresser, true),
    (GameMode::RaceToKill, false),
];

fn room() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        PhysicsPlugins::default(),
        CoreSimPlugin,
        arena_bedroom::ArenaPlugin,
        BotPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.finish();
    app.cleanup();
    ticks(&mut app, 5);
    app
}

fn ticks(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

fn state(app: &App) -> &MatchState {
    app.world().resource()
}

fn start(app: &mut App, (mode, teams): (GameMode, bool), seed: u64) {
    app.world_mut().write_message(StartMatch {
        config: MatchConfig {
            minutes: 0.5,
            score_limit: 0,
            skill: BotSkill::Veteran,
            seed,
            teams,
            ..MatchConfig::for_mode(mode)
        },
        seats: Vec::new(),
    });
}

fn entities(app: &mut App) -> usize {
    app.world_mut().query::<Entity>().iter(app.world()).count()
}

/// Positions, health and scores of everybody, as bits.
fn fingerprint(app: &mut App) -> Vec<u32> {
    let world = app.world_mut();
    let mut cars: Vec<_> = world
        .query::<(&Vehicle, &Position, &Health)>()
        .iter(world)
        .map(|(v, p, h)| {
            (
                v.slot,
                p.0.to_array().map(f32::to_bits),
                h.current.to_bits(),
            )
        })
        .collect();
    cars.sort();
    let mut scores: Vec<_> = world
        .query::<(&Combatant, &Score)>()
        .iter(world)
        .map(|(c, s)| (c.slot, s.points, s.wrecks, s.deaths, s.rank))
        .collect();
    scores.sort();
    let cars = cars
        .into_iter()
        .flat_map(|(slot, [x, y, z], health)| [u32::from(slot.0), x, y, z, health]);
    let scores = scores
        .into_iter()
        .flat_map(|(slot, points, wrecks, deaths, rank)| {
            [
                slot.0.into(),
                points,
                wrecks.into(),
                deaths.into(),
                rank.into(),
            ]
        });
    cars.chain(scores).collect()
}

#[test]
fn every_mode_plays_from_the_countdown_to_the_results() {
    let mut app = room();
    ticks(&mut app, 60);
    let empty = entities(&mut app);
    let mut driven = 0.0;
    for (round, kind) in KINDS.into_iter().enumerate() {
        start(&mut app, kind, round as u64 + 1);
        ticks(&mut app, 1);
        assert_eq!(state(&app).phase, MatchPhase::Countdown, "{kind:?}");
        // Countdown, half a minute, and at most a minute of sudden death.
        let most = (95.0 * TICK_HZ) as usize;
        let mut left = most;
        while state(&app).phase != MatchPhase::Over {
            assert!(left > 0, "{kind:?} does not end: {:?}", state(&app));
            left -= 1;
            ticks(&mut app, 1);
        }
        let results = app.world().resource::<MatchResults>().clone();
        assert_eq!(results.seats.len(), 12, "{kind:?}");
        assert!(!results.awards.is_empty(), "{kind:?}");
        for seat in &results.seats {
            driven += seat.stats.distance;
        }
        let wrecks: u16 = results.seats.iter().map(|s| s.score.deaths).sum();
        println!("{kind:?}: {:.0} s, {wrecks} wrecks", results.seconds);

        app.world_mut().write_message(EndMatch);
        ticks(&mut app, 2);
        assert_eq!(state(&app).phase, MatchPhase::Idle);
        // The cars go at once, but the room may need a moment to put its broken things back.
        for _ in 0..120 {
            if entities(&mut app) == empty {
                break;
            }
            ticks(&mut app, 1);
        }
        assert_eq!(
            entities(&mut app),
            empty,
            "{kind:?} leaves something behind"
        );
    }
    // Sixty cars, half a minute each.
    assert!(driven > 60.0 * 200.0, "the bots only drove {driven} units");
}

#[test]
fn the_same_seed_plays_the_same_match() {
    let play = |kind, seed| {
        let mut app = room();
        start(&mut app, kind, seed);
        ticks(&mut app, (12.0 * TICK_HZ) as usize);
        fingerprint(&mut app)
    };
    for kind in [KINDS[0], KINDS[4]] {
        assert!(play(kind, 3) == play(kind, 3), "{kind:?} differs");
    }
}
