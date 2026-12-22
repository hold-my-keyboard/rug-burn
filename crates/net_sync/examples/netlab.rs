//! Measures the network layer on a bad line, in the real arena and in real time.
//!
//! ```text
//! cargo run --profile play -p net_sync --example netlab -- --rtt 60 --jitter 5 --loss 2 --seconds 60
//! ```
//!
//! One server and several players run on threads of their own and talk over UDP on this computer. The
//! players drive like maniacs. Every second each of them notes what its connection did, and at the end
//! everybody lets go of the pedals and the copies of the world are compared.

use argh::FromArgs;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use core_sim::arena::PropHome;
use core_sim::layers::prop_layers;
use core_sim::prelude::*;
use net_sync::client::Corrected;
use net_sync::server::{Doors, ServerSettings, start_server};
use net_sync::traffic::Traffic;
use net_sync::{DedicatedServerPlugin, NetCommand, NetConditions, NetInfo, NetPlugin, NetStatus};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::{Duration, Instant};

/// Measures prediction, corrections and bandwidth over a simulated bad line.
#[derive(FromArgs, Clone, Debug)]
struct Args {
    /// players that connect (default 2)
    #[argh(option, default = "2")]
    clients: usize,
    /// cars in the match, bots included (default 12)
    #[argh(option, default = "12")]
    combatants: u8,
    /// milliseconds added to the round trip
    #[argh(option, default = "0.0")]
    rtt: f32,
    /// milliseconds of jitter in each direction
    #[argh(option, default = "0.0")]
    jitter: f32,
    /// packets lost, in percent
    #[argh(option, default = "0.0")]
    loss: f32,
    /// seconds of driving (default 30)
    #[argh(option, default = "30.0")]
    seconds: f32,
    /// toy blocks to put in the way, in front of where the cars start
    #[argh(option, default = "0")]
    blocks: u16,
    /// frames per second of the players (default 60)
    #[argh(option, default = "60.0")]
    fps: f32,
    /// one line per player and second
    #[argh(switch)]
    verbose: bool,
}

/// One second of one player.
#[derive(Clone, Debug, Default)]
struct Second {
    info: NetInfo,
    /// The largest hop of a picture that its speed does not explain, in units.
    own_hop: f32,
    other_hop: f32,
    entities: usize,
}

/// What one copy of the world says when everything has come to rest.
#[derive(Clone, Debug, Default)]
struct Room {
    cars: BTreeMap<u8, Vec3>,
    props: BTreeMap<u16, Vec3>,
    scores: BTreeMap<u8, Score>,
    clock: f32,
    /// Only on the server: ticks for which it had to guess what a player does.
    guessed: u64,
}

#[derive(Default)]
struct Shared {
    port: AtomicU16,
    /// Nobody touches the pedals any more.
    rest: AtomicBool,
    over: AtomicBool,
}

/// Side of a toy block.
const BLOCK: f32 = 3.0;

/// The same blocks with the same numbers in every copy of the room.
fn put_blocks(count: u16) -> impl Fn(Commands, Res<ArenaInfo>, Local<bool>) {
    move |mut commands, arena, mut done| {
        if *done || arena.spawns.is_empty() {
            return;
        }
        *done = true;
        for id in 0..count {
            let spawn = arena.spawns[usize::from(id) % arena.spawns.len()];
            let row = f32::from(id / arena.spawns.len() as u16);
            let turn = Quat::from_rotation_y(spawn.yaw);
            let place = spawn.position
                + turn * Vec3::NEG_Z * (14.0 + 5.0 * row)
                + Vec3::Y * (BLOCK / 2.0 + 0.1);
            commands.spawn((
                PropId(10_000 + id),
                PropHome {
                    position: place,
                    rotation: turn,
                    returns_in: 0.0,
                },
                PropKind::LetterBlock,
                RigidBody::Dynamic,
                Collider::cuboid(BLOCK, BLOCK, BLOCK),
                Mass(3.0),
                Transform::from_translation(place).with_rotation(turn),
                prop_layers(),
            ));
        }
    }
}

fn bare_app(args: &Args) -> App {
    let mut app = App::new();
    app.add_systems(Update, put_blocks(args.blocks));
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        StatesPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
        core_sim::CoreSimPlugin,
        bot_ai::BotPlugin,
        arena_bedroom::ArenaPlugin,
    ));
    app
}

fn look(world: &mut World) -> Room {
    Room {
        cars: world
            .query::<(&Vehicle, &Position)>()
            .iter(world)
            .map(|(v, p)| (v.slot.0, p.0))
            .collect(),
        props: world
            .query::<(&PropId, &Position)>()
            .iter(world)
            .map(|(id, p)| (id.0, p.0))
            .collect(),
        scores: world
            .query::<(&Combatant, &Score)>()
            .iter(world)
            .map(|(seat, score)| (seat.slot.0, *score))
            .collect(),
        clock: world.resource::<MatchState>().clock,
        guessed: world
            .query::<&Traffic>()
            .iter(world)
            .map(|t| t.guessed)
            .sum(),
    }
}

fn conditions(args: &Args) -> NetConditions {
    NetConditions {
        round_trip: Duration::from_secs_f32(args.rtt / 1000.0),
        jitter: Duration::from_secs_f32(args.jitter / 1000.0),
        loss: args.loss / 100.0,
    }
}

fn serve(args: Args, shared: Arc<Shared>) -> Room {
    let mut app = bare_app(&args);
    let settings = ServerSettings {
        bind: std::net::Ipv4Addr::LOCALHOST.into(),
        port: 0,
        config: MatchConfig {
            combatants: args.combatants,
            minutes: 60.0,
            score_limit: 0,
            ..default()
        },
        autostart_players: args.clients,
        ..default()
    };
    app.add_plugins(DedicatedServerPlugin {
        settings: settings.clone(),
    });
    app.insert_resource(conditions(&args));
    app.finish();
    app.cleanup();
    app.update();
    let world = app.world_mut();
    start_server(&mut world.commands(), &settings, None).expect("a free port");
    world.flush();
    let port = app.world().resource::<Doors>().port;
    shared.port.store(port, Ordering::Release);
    while !shared.over.load(Ordering::Acquire) {
        let start = Instant::now();
        app.update();
        std::thread::sleep(Duration::from_millis(4).saturating_sub(start.elapsed()));
    }
    look(app.world_mut())
}

/// Full throttle, wild steering, back out when stuck.
struct Maniac {
    stuck: f32,
    reverse: f32,
}

impl Maniac {
    fn drive(&mut self, t: f32, dt: f32, seed: f32, speed: f32) -> DriveInput {
        self.reverse = (self.reverse - dt).max(0.0);
        self.stuck = if speed < 3.0 { self.stuck + dt } else { 0.0 };
        if self.stuck > 1.0 {
            self.stuck = 0.0;
            self.reverse = 1.2;
        }
        let t = t + seed * 7.3;
        let steer = (t * 0.83).sin() * 0.8 + (t * 2.1).sin() * 0.3;
        let backwards = self.reverse > 0.0;
        DriveInput {
            throttle: if backwards { -1.0 } else { 1.0 },
            steer: steer.clamp(-1.0, 1.0) * if backwards { -1.0 } else { 1.0 },
            boost: (t * 0.5).sin() > 0.4,
            handbrake: (t * 0.7).sin() > 0.93,
            fire_primary: (t * 1.3).sin() > 0.0,
            ..default()
        }
    }
}

struct Outcome {
    seconds: Vec<Second>,
    corrections: Vec<f32>,
    world: Room,
    /// The longest time between two frames, which says how much this computer had to do besides.
    stall: Duration,
    status: NetStatus,
}

fn play(args: Args, number: usize, shared: Arc<Shared>) -> Outcome {
    let mut app = bare_app(&args);
    app.add_plugins(NetPlugin);
    app.insert_resource(conditions(&args));
    app.finish();
    app.cleanup();
    app.update();
    let port = loop {
        match shared.port.load(Ordering::Acquire) {
            0 => std::thread::sleep(Duration::from_millis(10)),
            port => break port,
        }
    };
    let world = app.world_mut();
    world.write_message(NetCommand::SetName(format!("Player {number}")));
    world.write_message(NetCommand::Join {
        address: format!("127.0.0.1:{port}"),
    });

    let mut outcome = Outcome {
        seconds: Vec::new(),
        corrections: Vec::new(),
        world: Room::default(),
        stall: Duration::ZERO,
        status: NetStatus::Offline,
    };
    let mut second = Second::default();
    let mut mark = Instant::now();
    let mut maniac = Maniac {
        stuck: 0.0,
        reverse: 0.0,
    };
    let mut ready = false;
    let mut last_pictures: BTreeMap<u8, (Vec3, Vec3)> = BTreeMap::new();
    let begin = Instant::now();
    let mut start = begin;
    let frame = Duration::from_secs_f32(1.0 / args.fps);
    while !shared.over.load(Ordering::Acquire) {
        outcome.stall = outcome.stall.max(start.elapsed());
        start = Instant::now();
        let world = app.world_mut();
        if !ready && matches!(world.resource::<NetStatus>(), NetStatus::Lobby { .. }) {
            ready = true;
            world.write_message(NetCommand::SetReady(true));
        }
        let live = world.resource::<MatchState>().phase == MatchPhase::Live;
        let rest = shared.rest.load(Ordering::Acquire);
        let mut own =
            world.query_filtered::<(&mut DriveInput, &LinearVelocity), With<LocalVehicle>>();
        for (mut input, velocity) in own.iter_mut(world) {
            *input = if rest || !live {
                DriveInput::default()
            } else {
                maniac.drive(
                    begin.elapsed().as_secs_f32(),
                    frame.as_secs_f32(),
                    number as f32,
                    velocity.length(),
                )
            };
        }
        app.update();

        let world = app.world_mut();
        let dt = world.resource::<Time<Virtual>>().delta_secs();
        let corrected: Vec<f32> = world
            .resource::<Messages<Corrected>>()
            .iter_current_update_messages()
            .map(|c| c.distance)
            .collect();
        if live && !rest {
            outcome.corrections.extend(corrected);
        }
        let mut pictures = BTreeMap::new();
        let mut cars = world.query::<(&Vehicle, &Transform, &LinearVelocity, Has<LocalVehicle>)>();
        for (vehicle, transform, velocity, ours) in cars.iter(world) {
            let now = (transform.translation, velocity.0);
            if let Some((from, before)) = last_pictures.get(&vehicle.slot.0) {
                let expected = (*before + now.1) * 0.5 * dt;
                let hop = (now.0 - *from - expected).length();
                // A respawn is no hop.
                if hop < 12.0 && live && !rest {
                    let worst = if ours {
                        &mut second.own_hop
                    } else {
                        &mut second.other_hop
                    };
                    *worst = worst.max(hop);
                }
            }
            pictures.insert(vehicle.slot.0, now);
        }
        last_pictures = pictures;

        if mark.elapsed() >= Duration::from_secs(1) {
            mark = Instant::now();
            second.info = world.resource::<NetInfo>().clone();
            second.entities = world.query::<Entity>().iter(world).count();
            if args.verbose {
                let i = &second.info;
                println!(
                    "player {number} {:4.0} s  ping {:5.1} ms  view {:5.1} ms  rollbacks {:5.1}/s  \
                     replayed {:6.1}/s  correction {:.2}  hop {:.2} own {:.2} others  in {:5.0} \
                     out {:4.0} kbit/s  {} entities",
                    begin.elapsed().as_secs_f32(),
                    i.ping_ms,
                    i.view_delay_ms,
                    i.rollbacks_per_second,
                    i.replayed_ticks_per_second,
                    i.correction,
                    second.own_hop,
                    second.other_hop,
                    i.received_kbit,
                    i.sent_kbit,
                    second.entities,
                );
            }
            if live && !rest {
                outcome.seconds.push(std::mem::take(&mut second));
            } else {
                second = Second::default();
            }
        }
        std::thread::sleep(frame.saturating_sub(start.elapsed()));
    }
    outcome.world = look(app.world_mut());
    outcome.status = app.world().resource::<NetStatus>().clone();
    outcome
}

/// Memory this process uses, in megabytes.
fn memory() -> f32 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: f32 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0.0);
    pages * 4096.0 / 1_048_576.0
}

fn percentile(values: &mut [f32], share: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * share).round() as usize]
}

fn main() {
    let args: Args = argh::from_env();
    let shared = Arc::new(Shared::default());
    let server = {
        let (args, shared) = (args.clone(), shared.clone());
        std::thread::spawn(move || serve(args, shared))
    };
    let players: Vec<_> = (0..args.clients)
        .map(|number| {
            let (args, shared) = (args.clone(), shared.clone());
            std::thread::spawn(move || play(args, number, shared))
        })
        .collect();

    // Connecting, the countdown and the first seconds of the clocks finding each other.
    std::thread::sleep(Duration::from_secs(10));
    let before = memory();
    let mut driven = 0.0;
    while driven < args.seconds {
        let step = (args.seconds - driven).min(60.0);
        std::thread::sleep(Duration::from_secs_f32(step));
        driven += step;
        println!("after {driven:4.0} s: {:.0} MB", memory());
    }
    let after = memory();
    shared.rest.store(true, Ordering::Release);
    std::thread::sleep(Duration::from_secs(5));
    shared.over.store(true, Ordering::Release);

    let truth = server.join().expect("the server finished");
    println!(
        "\nround trip +{} ms, jitter {} ms, loss {} %, {} players, {} cars, {:.0} s of driving",
        args.rtt, args.jitter, args.loss, args.clients, args.combatants, args.seconds
    );
    println!("inputs that came too late: {} ticks", truth.guessed);
    for (number, player) in players.into_iter().enumerate() {
        let mut outcome = player.join().expect("the player finished");
        let n = outcome.seconds.len().max(1) as f32;
        let mean = |f: &dyn Fn(&Second) -> f32| outcome.seconds.iter().map(f).sum::<f32>() / n;
        let most = |f: &dyn Fn(&Second) -> f32| outcome.seconds.iter().map(f).fold(0.0, f32::max);
        println!("player {number}, {n} seconds:");
        println!(
            "  ping {:.1} ms, view delay {:.0} ms",
            mean(&|s| s.info.ping_ms),
            mean(&|s| s.info.view_delay_ms)
        );
        println!(
            "  rollbacks {:.2}/s (worst second {:.0}), replayed ticks {:.1}/s",
            mean(&|s| s.info.rollbacks_per_second),
            most(&|s| s.info.rollbacks_per_second),
            mean(&|s| s.info.replayed_ticks_per_second)
        );
        let count = outcome.corrections.len();
        println!(
            "  corrections: {count}, half below {:.2}, 95 % below {:.2}, largest {:.2} units",
            percentile(&mut outcome.corrections, 0.5),
            percentile(&mut outcome.corrections, 0.95),
            percentile(&mut outcome.corrections, 1.0),
        );
        println!(
            "  hops on screen: own car {:.2} mean of the worst per second, {:.2} at most; others {:.2}, {:.2}",
            mean(&|s| s.own_hop),
            most(&|s| s.own_hop),
            mean(&|s| s.other_hop),
            most(&|s| s.other_hop)
        );
        println!(
            "  received {:.0} kbit/s (worst second {:.0}), sent {:.0} kbit/s",
            mean(&|s| s.info.received_kbit),
            most(&|s| s.info.received_kbit),
            mean(&|s| s.info.sent_kbit)
        );
        println!("  {}", difference(&truth, &outcome.world));
        println!(
            "  longest stall {:.2} s, in the end: {:?}",
            outcome.stall.as_secs_f32(),
            outcome.status
        );
    }
    println!("memory {before:.0} MB at the start, {after:.0} MB at the end");
}

/// How far the copy of a player is from the truth of the server.
fn difference(truth: &Room, copy: &Room) -> String {
    let farthest = |a: Vec<(Vec3, Option<Vec3>)>| {
        a.iter()
            .filter_map(|(a, b)| b.map(|b| a.distance(b)))
            .fold(0.0, f32::max)
    };
    let cars = farthest(
        truth
            .cars
            .iter()
            .map(|(id, p)| (*p, copy.cars.get(id).copied()))
            .collect(),
    );
    let props = farthest(
        truth
            .props
            .iter()
            .map(|(id, p)| (*p, copy.props.get(id).copied()))
            .collect(),
    );
    format!(
        "at rest: {} of {} cars known, farthest {cars:.2} units off; props {} of {}, {props:.2} off; \
         scores {}; clock {:+.2} s",
        copy.cars.len(),
        truth.cars.len(),
        copy.props.len(),
        truth.props.len(),
        if truth.scores == copy.scores {
            "equal"
        } else {
            "DIFFERENT"
        },
        copy.clock - truth.clock,
    )
}
