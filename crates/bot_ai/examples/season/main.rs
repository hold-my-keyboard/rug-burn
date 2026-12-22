//! Whole matches with the rules of the game, one after the other in the same room, without a window.
//!
//! ```text
//! cargo run --profile play -p bot_ai --example season                       # three of every mode
//! cargo run --profile play -p bot_ai --example season -- race king --matches 5
//! cargo run --profile play -p bot_ai --example season -- teams --tables     # final tables, awards
//! ```
//!
//! Where the `league` measures how the bots drive, this shows how the matches go: how they end, how
//! long they last, how close they are, what the announcer says, where cars had to be put back.

mod tally;

use argh::FromArgs;
use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::BotPlugin;
use core_sim::prelude::*;
use std::time::{Duration, Instant};
use tally::Tally;

/// Whole matches with the rules of the game.
#[derive(FromArgs)]
struct Options {
    /// deathmatch, teams, king, kingteams, race; nothing = all of them
    #[argh(positional)]
    modes: Vec<String>,
    /// how many matches of each
    #[argh(option, default = "3")]
    matches: u64,
    /// rookie, regular, veteran or nightmare
    #[argh(option, default = "String::from(\"regular\")")]
    skill: String,
    /// seed of the first match
    #[argh(option, default = "1")]
    seed: u64,
    /// how many cars
    #[argh(option)]
    cars: Option<u8>,
    /// minutes instead of what the mode brings along
    #[argh(option)]
    minutes: Option<f32>,
    /// score limit instead of what the mode brings along
    #[argh(option)]
    limit: Option<u32>,
    /// laps instead of what the mode brings along
    #[argh(option)]
    laps: Option<u8>,
    /// print the final table and the awards of every match
    #[argh(switch)]
    tables: bool,
    /// tell calls, wrecks and put backs as they happen
    #[argh(switch)]
    story: bool,
}

const KINDS: [(&str, GameMode, bool); 5] = [
    ("deathmatch", GameMode::Deathmatch, false),
    ("teams", GameMode::TeamDemolition, false),
    ("king", GameMode::KingOfTheDresser, false),
    ("kingteams", GameMode::KingOfTheDresser, true),
    ("race", GameMode::RaceToKill, false),
];

fn app() -> App {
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
    )))
    .init_resource::<Tally>()
    .add_systems(FixedPostUpdate, tally::watch.after(SimPostSet::Cleanup));
    app.finish();
    app.cleanup();
    app
}

/// Plays one match to its end.
fn play(app: &mut App, config: MatchConfig) -> MatchResults {
    let most = config.time_limit() + 120.0;
    app.world_mut().write_message(StartMatch {
        config,
        seats: Vec::new(),
    });
    for _ in 0..(most * TICK_HZ as f32) as usize {
        app.update();
        if app.world().resource::<MatchState>().phase == MatchPhase::Over {
            break;
        }
    }
    let results = app.world().resource::<MatchResults>().clone();
    app.world_mut().write_message(EndMatch);
    app.update();
    results
}

fn main() {
    let options: Options = argh::from_env();
    let skill = BotSkill::ALL
        .into_iter()
        .find(|s| s.label().eq_ignore_ascii_case(&options.skill))
        .unwrap_or_default();
    let mut app = app();
    for (name, mode, teams) in KINDS {
        if !options.modes.is_empty() && !options.modes.iter().any(|m| m == name) {
            continue;
        }
        app.insert_resource(Tally::new(options.story));
        let began = Instant::now();
        let defaults = MatchConfig::for_mode(mode).with_teams(teams);
        for seed in options.seed..options.seed + options.matches {
            let config = MatchConfig {
                skill,
                seed,
                combatants: options.cars.unwrap_or(defaults.combatants),
                minutes: options.minutes.unwrap_or(defaults.minutes),
                score_limit: options.limit.unwrap_or(defaults.score_limit),
                laps: options.laps.unwrap_or(defaults.laps),
                ..defaults.clone()
            };
            let results = play(&mut app, config.clone());
            if options.tables {
                println!("  {name}, seed {seed}, {:.0} s", results.seconds);
                tally::table(&results);
            }
            app.world_mut()
                .resource_mut::<Tally>()
                .add(&config, &results);
        }
        app.world().resource::<Tally>().print(name, began.elapsed());
    }
}
