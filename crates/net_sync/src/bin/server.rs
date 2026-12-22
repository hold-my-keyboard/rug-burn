//! The dedicated server. Runs without a window or a graphics card.
//!
//! ```text
//! rug_burn_server --name "Friday evening" --combatants 12 --skill veteran
//! ```
//!
//! Whoever joins first leads the lobby: they bring their own rules and press start. With
//! `--autostart 2` nobody leads: the match starts by itself as soon as two players are ready, and it
//! is played by the rules given here.
//!
//! Ctrl+C, `kill`, systemd and Docker end it politely: the players hear that the server closes.

use argh::FromArgs;
use avian3d::prelude::*;
use bevy::app::TerminalCtrlCHandlerPlugin;
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use end_request::EndRequest;
use net_sync::DedicatedServerPlugin;
use net_sync::protocol::messages::ServerPhase;
use net_sync::server::{Doors, Lobby, ServerSettings, start_server, stop_server};
use net_sync::traffic::Traffic;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

/// Dedicated server for RUG BURN.
#[derive(FromArgs, Debug)]
struct Args {
    /// UDP port to listen on (default 6464; 0 = any free one)
    #[argh(option, default = "net_sync::DEFAULT_PORT")]
    port: u16,
    /// address to listen on (default: all of this computer's)
    #[argh(option, default = "Ipv4Addr::UNSPECIFIED.into()")]
    bind: IpAddr,
    /// also listen for WebTransport connections on this port
    #[argh(option)]
    webtransport_port: Option<u16>,
    /// name of the server
    #[argh(option, default = "core_sim::brand::NAME.into()")]
    name: String,
    /// people at most (default 12)
    #[argh(option, default = "MAX_SLOTS")]
    players: usize,

    /// game mode: deathmatch, teams, king or race
    #[argh(option, default = "GameMode::Deathmatch", from_str_fn(parse_mode))]
    mode: GameMode,
    /// people and bots together, up to 12
    #[argh(option)]
    combatants: Option<u8>,
    /// bot skill: rookie, regular, veteran or nightmare
    #[argh(option, default = "BotSkill::Regular", from_str_fn(parse_skill))]
    skill: BotSkill,
    /// length of the match in minutes
    #[argh(option)]
    minutes: Option<f32>,
    /// score that ends the match, 0 = play the full time
    #[argh(option)]
    score: Option<u32>,
    /// random seed of the match
    #[argh(option)]
    seed: Option<u64>,

    /// start by itself when this many players are ready (default: wait for the first player)
    #[argh(option, default = "0")]
    autostart: usize,
    /// seconds the results stay up (default 20)
    #[argh(option, default = "20.0")]
    results: f32,
    /// print a line about the state of the server every so many seconds
    #[argh(option)]
    report: Option<f32>,
    /// stop after this many seconds, for tests
    #[argh(option)]
    seconds: Option<f32>,
}

fn parse_mode(text: &str) -> Result<GameMode, String> {
    Ok(match text {
        "deathmatch" => GameMode::Deathmatch,
        "teams" => GameMode::TeamDemolition,
        "king" => GameMode::KingOfTheDresser,
        "race" => GameMode::RaceToKill,
        _ => return Err("use deathmatch, teams, king or race".into()),
    })
}

fn parse_skill(text: &str) -> Result<BotSkill, String> {
    BotSkill::ALL
        .into_iter()
        .find(|skill| skill.label().eq_ignore_ascii_case(text))
        .ok_or_else(|| "use rookie, regular, veteran or nightmare".into())
}

impl Args {
    fn settings(&self) -> ServerSettings {
        let rules = MatchConfig::for_mode(self.mode);
        let config = MatchConfig {
            combatants: self.combatants.unwrap_or(rules.combatants),
            skill: self.skill,
            minutes: self.minutes.unwrap_or(rules.minutes),
            score_limit: self.score.unwrap_or(rules.score_limit),
            seed: self.seed.unwrap_or_else(rand::random),
            ..rules
        };
        ServerSettings {
            name: self.name.clone(),
            bind: self.bind,
            port: self.port,
            webtransport_port: self.webtransport_port,
            max_players: self.players,
            results_seconds: self.results.max(1.0),
            config: config.normalized(),
            autostart_players: self.autostart,
        }
    }
}

/// What systemd, Docker and `kill` send when a server shall end. Bevy only listens for Ctrl+C.
#[cfg(target_os = "linux")]
mod end_request {
    use nix::sys::signal::{SigSet, Signal};
    use nix::sys::signalfd::{SfdFlags, SignalFd};

    pub struct EndRequest(Option<SignalFd>);

    impl EndRequest {
        /// Has to come before anything starts a thread: the signal still kills a program that has a
        /// thread from before.
        pub fn listen() -> Self {
            let signals = Self::signals();
            if let Err(error) = &signals {
                eprintln!("rug_burn_server: cannot listen for SIGTERM: {error}");
            }
            Self(signals.ok())
        }

        fn signals() -> nix::Result<SignalFd> {
            let mut wanted = SigSet::empty();
            wanted.add(Signal::SIGTERM);
            wanted.thread_block()?;
            SignalFd::with_flags(&wanted, SfdFlags::SFD_NONBLOCK | SfdFlags::SFD_CLOEXEC)
        }

        pub fn came(&self) -> bool {
            let signals = self.0.as_ref();
            signals.is_some_and(|signals| matches!(signals.read_signal(), Ok(Some(_))))
        }
    }
}

/// Elsewhere there is no such signal, or it ends the program at once.
#[cfg(not(target_os = "linux"))]
mod end_request {
    pub struct EndRequest;

    impl EndRequest {
        pub fn listen() -> Self {
            Self
        }

        pub fn came(&self) -> bool {
            false
        }
    }
}

/// How often the server looks at the network and the clock. Several times per tick, so that input
/// does not lie around.
const LOOP: Duration = Duration::from_millis(4);
/// How long the players get to hear that the server closes.
const GOODBYE: Duration = Duration::from_millis(400);

fn build(settings: ServerSettings) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        LogPlugin {
            filter: format!("{DEFAULT_FILTER},{}", net_sync::LOG_FILTER),
            ..default()
        },
        TerminalCtrlCHandlerPlugin,
        TransformPlugin,
        StatesPlugin,
        AssetPlugin {
            file_path: asset_folder(),
            ..default()
        },
        bevy::mesh::MeshPlugin,
        PhysicsPlugins::default(),
    ))
    .add_plugins((
        core_sim::CoreSimPlugin,
        bot_ai::BotPlugin,
        arena_bedroom::ArenaPlugin,
        DedicatedServerPlugin { settings },
    ));
    app
}

/// Next to the program, or the one of the repository during development.
fn asset_folder() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("assets")))
        .filter(|folder| folder.is_dir())
        .map_or_else(|| "assets".into(), |f| f.to_string_lossy().into_owned())
}

/// Something to watch in a terminal.
#[derive(Resource)]
struct Report {
    every: f32,
    due: f32,
    sent: u64,
    received: u64,
    guessed: u64,
}

fn report(
    time: Res<Time<Real>>,
    mut report: ResMut<Report>,
    lobby: Option<Res<Lobby>>,
    state: Res<MatchState>,
    links: Query<&Traffic>,
    cars: Query<(), With<Vehicle>>,
    everything: Query<Entity>,
) {
    report.due -= time.delta_secs();
    let Some(lobby) = lobby.filter(|_| report.due <= 0.0) else {
        return;
    };
    let sum = |number: fn(&Traffic) -> u64| links.iter().map(number).sum::<u64>();
    let (sent, received) = (sum(|t| t.sent), sum(|t| t.received));
    let guessed = sum(|t| t.guessed);
    let seconds = report.every - report.due;
    let kbit = |now: u64, before: u64| now.saturating_sub(before) as f32 * 0.008 / seconds;
    let phase = match lobby.phase {
        ServerPhase::Lobby => "lobby".to_owned(),
        ServerPhase::Match => format!("{:?} {:.0} s", state.phase, state.clock),
    };
    info!(
        "{phase}: {} players, {} cars, {} entities, out {:.0} kbit/s, in {:.0} kbit/s, {} late inputs",
        lobby.members.len(),
        cars.iter().count(),
        everything.iter().count(),
        kbit(sent, report.sent),
        kbit(received, report.received),
        guessed.saturating_sub(report.guessed),
    );
    (report.sent, report.received, report.guessed) = (sent, received, guessed);
    report.due = report.every;
}

fn main() -> std::process::ExitCode {
    let args: Args = argh::from_env();
    let end = EndRequest::listen();
    let settings = args.settings();
    let mut app = build(settings.clone());
    if let Some(every) = args.report {
        app.insert_resource(Report {
            every: every.max(0.1),
            due: 0.0,
            sent: 0,
            received: 0,
            guessed: 0,
        })
        .add_systems(Update, report);
    }
    app.finish();
    app.cleanup();
    app.update();

    let world = app.world_mut();
    if let Err(problem) = start_server(&mut world.commands(), &settings, None) {
        eprintln!("rug_burn_server: {problem}");
        return std::process::ExitCode::FAILURE;
    }
    world.flush();

    let started = Instant::now();
    let over = |started: Instant| {
        args.seconds
            .is_some_and(|limit| started.elapsed().as_secs_f32() > limit)
    };
    while app.should_exit().is_none() && !end.came() && !over(started) {
        turn(&mut app);
    }
    let world = app.world_mut();
    world.resource_scope(|world, doors: Mut<Doors>| {
        stop_server(&mut world.commands(), &doors);
    });
    world.flush();
    let closing = Instant::now();
    while closing.elapsed() < GOODBYE {
        turn(&mut app);
    }
    std::process::ExitCode::SUCCESS
}

fn turn(app: &mut App) {
    let start = Instant::now();
    app.update();
    std::thread::sleep(LOOP.saturating_sub(start.elapsed()));
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use nix::sys::signal::{Signal, raise};

    #[test]
    fn a_request_to_end_is_heard_and_kills_nobody() {
        let end = EndRequest::listen();
        assert!(!end.came());
        raise(Signal::SIGTERM).unwrap();
        assert!(end.came());
        assert!(!end.came(), "only once");
    }
}
