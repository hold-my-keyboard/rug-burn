//! Bots against bots, without a window and much faster than real time.
//!
//! ```text
//! cargo run --profile play -p bot_ai --example league -- --mode deathmatch --seeds 4
//! cargo run --profile play -p bot_ai --example league -- --mode race --seeds 4 --mixed
//! cargo run --profile play -p bot_ai --example league -- --watch 3 --minutes 1
//! cargo run --profile play -p bot_ai --example league -- --roads
//! ```
//!
//! Prints how far everybody drove, how much time was lost stuck or upside down, which roads worked,
//! what wrecked whom and who won. `--map` also paints the tracks of all cars into a picture.

mod paint;
mod report;
mod try_roads;
mod watch;

use argh::FromArgs;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::{BotPlugin, BotSet};
use core_sim::prelude::*;
use report::Report;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use watch::Log;

/// Matches of bots against bots, measured.
#[derive(FromArgs, Clone)]
struct Options {
    /// deathmatch, teams, king, race or all
    #[argh(option, default = "String::from(\"deathmatch\")")]
    mode: String,
    /// how many matches of every mode
    #[argh(option, default = "2")]
    seeds: u64,
    /// seed of the first match
    #[argh(option, default = "1")]
    first: u64,
    /// length of a match
    #[argh(option, default = "4.0")]
    minutes: f32,
    /// rookie, regular, veteran or nightmare
    #[argh(option, default = "String::from(\"veteran\")")]
    skill: String,
    /// all four skills in one match, in the same cars
    #[argh(switch)]
    mixed: bool,
    /// everybody drives this shell
    #[argh(option)]
    shell: Option<String>,
    /// how many cars
    #[argh(option, default = "12")]
    cars: u8,
    /// matches that run at the same time
    #[argh(option, default = "3")]
    jobs: usize,
    /// print what the bot in this seat does, twice per second
    #[argh(option)]
    watch: Option<u8>,
    /// with --watch: ten times per second, and the pedals too
    #[argh(switch)]
    fine: bool,
    /// write a picture of all tracks here
    #[argh(option)]
    map: Option<String>,
    /// send every shell over every ramp, jump, drop and booster instead of playing
    #[argh(switch)]
    roads: bool,
    /// the same for plain roads too
    #[argh(switch)]
    all_roads: bool,
    /// list steps and holes in the ground along all roads, without driving
    #[argh(switch)]
    bumps: bool,
    /// the same trial for one road only, as "from,to" in node numbers, and print how it is driven
    #[argh(option)]
    road: Option<String>,
}

fn modes(name: &str) -> Vec<GameMode> {
    match name {
        "deathmatch" => vec![GameMode::Deathmatch],
        "teams" => vec![GameMode::TeamDemolition],
        "king" => vec![GameMode::KingOfTheDresser],
        "race" => vec![GameMode::RaceToKill],
        _ => GameMode::ALL.to_vec(),
    }
}

fn skill(name: &str) -> BotSkill {
    BotSkill::ALL
        .into_iter()
        .find(|s| s.label().eq_ignore_ascii_case(name))
        .unwrap_or_default()
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        avian3d::PhysicsPlugins::default(),
        CoreSimPlugin,
        arena_bedroom::ArenaPlugin,
        BotPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )))
    .init_resource::<Log>()
    .add_systems(
        FixedUpdate,
        (
            watch::start_clock.before(BotSet),
            watch::stop_clock.after(BotSet),
        )
            .in_set(SimSet::Input),
    )
    .add_systems(
        FixedPostUpdate,
        watch::watch
            .after(SimPostSet::Scoring)
            .before(SimPostSet::Cleanup),
    );
    app.finish();
    app.cleanup();
    app
}

/// The one shell everybody shall drive, if any.
fn wanted(options: &Options) -> Option<Shell> {
    let name = options.shell.as_ref()?;
    Shell::ALL
        .into_iter()
        .find(|s| s.spec().name.eq_ignore_ascii_case(name))
}

/// Who plays: hand-picked seats when skills are compared, otherwise what the game itself would do.
fn seats(options: &Options, seed: u64) -> Vec<Seat> {
    let only = wanted(options);
    if !options.mixed && only.is_none() {
        return Vec::new();
    }
    (0..options.cars as usize)
        .map(|index| {
            // Every skill gets the same three cars, in another start position every match.
            let index = (index + seed as usize * 5) % options.cars as usize;
            let shell = only.unwrap_or(Shell::ALL[(index / 4 * 5 + seed as usize) % 12]);
            Seat {
                name: format!("Bot {index}"),
                loadout: Loadout::stock(shell),
                bot: Some(if options.mixed {
                    BotSkill::ALL[index % 4]
                } else {
                    skill(&options.skill)
                }),
                local: false,
            }
        })
        .collect()
}

/// An app with the arena in place.
fn ready() -> App {
    let mut app = app();
    // The arena may need a few frames to build itself.
    for _ in 0..600 {
        app.update();
        if !app.world().resource::<ArenaInfo>().spawns.is_empty() {
            break;
        }
    }
    app
}

/// One car of every shell on every road.
fn try_roads(options: &Options) {
    let mut app = ready();
    app.world_mut().write_message(StartMatch {
        config: MatchConfig {
            combatants: if options.shell.is_some() { 1 } else { 12 },
            skill: skill(&options.skill),
            minutes: 60.0,
            score_limit: 0,
            seed: options.first,
            ..MatchConfig::for_mode(GameMode::TeamDemolition)
        },
        seats: Shell::ALL
            .into_iter()
            .filter(|shell| wanted(options).is_none_or(|only| only == *shell))
            .map(|shell| Seat {
                name: shell.spec().name.into(),
                loadout: Loadout::stock(shell),
                bot: Some(skill(&options.skill)),
                local: false,
            })
            .collect(),
    });
    // The countdown, and some time to look at all surfaces.
    for _ in 0..300 {
        app.update();
    }
    let only = options.road.as_ref().and_then(|text| {
        let (from, to) = text.split_once(',')?;
        Some((from.trim().parse().ok()?, to.trim().parse().ok()?))
    });
    let choice = try_roads::Choice {
        all: options.all_roads,
        only,
    };
    if options.bumps {
        try_roads::list_bumps(&mut app);
    } else {
        try_roads::run(&mut app, choice);
    }
}

fn play(options: &Options, mode: GameMode, seed: u64) -> Log {
    let mut app = ready();
    {
        let mut log = app.world_mut().resource_mut::<Log>();
        log.watch = options.watch;
        log.fine = options.fine;
    }
    let config = MatchConfig {
        combatants: options.cars,
        skill: skill(&options.skill),
        minutes: options.minutes,
        seed,
        ..MatchConfig::for_mode(mode)
    };
    app.world_mut().write_message(StartMatch {
        config,
        seats: seats(options, seed),
    });
    let ticks = ((options.minutes * 60.0 + 10.0) * TICK_HZ as f32) as usize;
    for _ in 0..ticks {
        app.update();
        if app.world().resource::<MatchState>().phase == MatchPhase::Over {
            break;
        }
    }
    let mut log = app.world_mut().remove_resource::<Log>().unwrap_or_default();
    log.finish(app.world_mut());
    log
}

fn main() {
    let options: Options = argh::from_env();
    if options.roads || options.all_roads || options.bumps || options.road.is_some() {
        try_roads(&options);
        return;
    }
    for mode in modes(&options.mode) {
        let next = AtomicU64::new(0);
        let logs = Mutex::new(Vec::new());
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..options.jobs.min(options.seeds as usize).max(1) {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= options.seeds {
                            break;
                        }
                        let seed = options.first + index;
                        let log = play(&options, mode, seed);
                        if let Ok(mut logs) = logs.lock() {
                            logs.push((seed, log));
                        }
                    }
                });
            }
        });
        let mut logs = logs.into_inner().unwrap_or_default();
        logs.sort_by_key(|(seed, _)| *seed);
        let logs: Vec<Log> = logs.into_iter().map(|(_, log)| log).collect();
        println!(
            "\n==== {} | {} matches of {} min | {:.0} s ====",
            mode.label(),
            logs.len(),
            options.minutes,
            started.elapsed().as_secs_f32()
        );
        Report::of(&logs).print();
        if let Some(path) = &options.map {
            let path = path.replace(".png", &format!("-{}.png", mode.label().replace(' ', "-")));
            match paint::tracks(&logs, &path) {
                Ok(()) => println!("tracks: {path}"),
                Err(error) => eprintln!("could not write {path}: {error}"),
            }
        }
    }
}
