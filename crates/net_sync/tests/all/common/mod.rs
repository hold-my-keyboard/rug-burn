//! A small room, servers and clients in one process, talking over UDP on this computer.
#![allow(dead_code, reason = "every test file uses a part of this")]

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use core_sim::arena::{ArenaInfo, PickupPad, PropHome, SpawnPoint};
use core_sim::layers::{prop_layers, world_layers};
use core_sim::prelude::*;
use net_sync::server::{Doors, ServerSettings};
use net_sync::{DedicatedServerPlugin, NetCommand, NetPlugin, NetStatus};
use std::time::{Duration, Instant};

/// How an app of a test keeps time.
#[derive(Clone, Copy, PartialEq)]
pub enum Pace {
    /// Every update is one tick, as fast as the computer can.
    Fast,
    /// The clock on the wall.
    Real,
}

/// Side of a toy block.
pub const BLOCK: f32 = 3.0;

fn build_room(mut commands: Commands, mut info: ResMut<ArenaInfo>) {
    let half = Vec3::new(120.0, 2.0, 120.0);
    let mut block = |center: Vec3, half: Vec3| {
        commands.spawn((
            RigidBody::Static,
            Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
            Transform::from_translation(center),
            GroundSurface::Hardwood,
            world_layers(),
        ));
    };
    block(Vec3::NEG_Y * half.y, half);
    for side in [-1.0, 1.0] {
        block(
            Vec3::new(side * 120.0, 10.0, 0.0),
            Vec3::new(2.0, 12.0, 122.0),
        );
        block(
            Vec3::new(0.0, 10.0, side * 120.0),
            Vec3::new(122.0, 12.0, 2.0),
        );
    }
    // Two rows of toy blocks across the middle, one on top of the other.
    for id in 0..16u16 {
        let place = Vec3::new(
            f32::from(id % 8) * 6.0 - 21.0,
            BLOCK * (0.5 + f32::from(id / 8)),
            0.0,
        );
        commands.spawn((
            PropId(id),
            PropHome {
                position: place,
                rotation: Quat::IDENTITY,
                returns_in: 0.0,
            },
            RigidBody::Dynamic,
            Collider::cuboid(BLOCK, BLOCK, BLOCK),
            Mass(3.0),
            Transform::from_translation(place),
            GroundSurface::Hardwood,
            prop_layers(),
        ));
    }
    let pad = PickupPad {
        position: Vec3::new(0.0, 0.0, -60.0),
        kind: PickupKind::Boost,
        air: false,
    };
    info.pickups = vec![pad];
    commands.spawn((
        Pickup {
            pad: 0,
            kind: pad.kind,
            air: false,
            cooldown: 0.0,
        },
        Transform::from_translation(pad.position),
    ));
    info.name = "Test room";
    info.bounds_min = Vec3::new(-125.0, -20.0, -125.0);
    info.bounds_max = Vec3::new(125.0, 200.0, 125.0);
    info.spawns = (0..12)
        .map(|i| {
            let angle = i as f32 / 12.0 * std::f32::consts::TAU;
            SpawnPoint {
                position: Vec3::new(angle.sin(), 0.0, angle.cos()) * 80.0,
                yaw: angle,
                team: None,
                grid: Some(i as u8),
            }
        })
        .collect();
}

/// The game without anything to look at.
fn bare_app(pace: Pace) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        StatesPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
        core_sim::CoreSimPlugin,
        bot_ai::BotPlugin,
    ));
    // `RUST_LOG=info cargo test -p net_sync ...` shows what the peers have to say.
    if std::env::var_os("RUST_LOG").is_some() {
        app.add_plugins(bevy::log::LogPlugin::default());
    }
    if pace == Pace::Fast {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )));
    }
    app.add_systems(Startup, build_room);
    app
}

pub struct Peer(pub App);

impl Peer {
    fn start(mut app: App) -> Self {
        app.finish();
        app.cleanup();
        app.update();
        Self(app)
    }

    /// A dedicated server on a free port of this computer.
    pub fn server(pace: Pace, settings: ServerSettings) -> Self {
        let mut app = bare_app(pace);
        let settings = ServerSettings {
            bind: std::net::Ipv4Addr::LOCALHOST.into(),
            port: 0,
            ..settings
        };
        app.add_plugins(DedicatedServerPlugin {
            settings: settings.clone(),
        });
        let mut peer = Self::start(app);
        let world = peer.0.world_mut();
        net_sync::server::start_server(&mut world.commands(), &settings, None).unwrap();
        world.flush();
        peer.0.update();
        peer
    }

    /// The game of a player who is not connected to anything yet.
    pub fn player(pace: Pace, name: &str) -> Self {
        let mut app = bare_app(pace);
        app.insert_resource(ServerSettings {
            bind: std::net::Ipv4Addr::LOCALHOST.into(),
            ..default()
        });
        app.add_plugins(NetPlugin);
        let mut peer = Self::start(app);
        peer.ask(NetCommand::SetName(name.into()));
        peer
    }

    pub fn ask(&mut self, command: NetCommand) {
        self.0.world_mut().write_message(command);
        self.0.update();
    }

    pub fn port(&self) -> u16 {
        self.0.world().resource::<Doors>().port
    }

    pub fn join(&mut self, port: u16) {
        self.ask(NetCommand::Join {
            address: format!("127.0.0.1:{port}"),
        });
    }

    pub fn status(&self) -> &NetStatus {
        self.0.world().resource::<NetStatus>()
    }

    pub fn state(&self) -> &MatchState {
        self.0.world().resource::<MatchState>()
    }

    /// Slot and position of every car in this copy of the match.
    pub fn cars(&mut self) -> Vec<(SlotId, Vec3)> {
        let world = self.0.world_mut();
        let mut cars: Vec<_> = world
            .query::<(&Vehicle, &Position)>()
            .iter(world)
            .map(|(v, p)| (v.slot, p.0))
            .collect();
        cars.sort_by_key(|(slot, _)| *slot);
        cars
    }

    pub fn car(&mut self, slot: SlotId) -> Option<Vec3> {
        self.cars()
            .into_iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, p)| p)
    }

    /// Where the car of a seat is drawn.
    pub fn picture(&mut self, slot: SlotId) -> Option<Vec3> {
        let world = self.0.world_mut();
        world
            .query::<(&Vehicle, &Transform)>()
            .iter(world)
            .find(|(v, _)| v.slot == slot)
            .map(|(_, t)| t.translation)
    }

    /// Number and place of every toy block.
    pub fn blocks(&mut self) -> Vec<(PropId, Vec3)> {
        let world = self.0.world_mut();
        let mut blocks: Vec<_> = world
            .query::<(&PropId, &Position)>()
            .iter(world)
            .map(|(id, p)| (*id, p.0))
            .collect();
        blocks.sort_by_key(|(id, _)| *id);
        blocks
    }

    /// Changes something on this peer directly, like the simulation would.
    pub fn set<C: Component<Mutability = bevy::ecs::component::Mutable>>(
        &mut self,
        pick: impl Fn(&C) -> bool,
        change: impl Fn(&mut C),
    ) {
        let world = self.0.world_mut();
        for mut it in world.query::<&mut C>().iter_mut(world) {
            if pick(&it) {
                change(&mut it);
            }
        }
    }

    pub fn all<C: Component + Clone>(&mut self) -> Vec<C> {
        let world = self.0.world_mut();
        world.query::<&C>().iter(world).cloned().collect()
    }

    pub fn results(&self) -> &MatchResults {
        self.0.world().resource::<MatchResults>()
    }

    pub fn seats(&mut self) -> Vec<Combatant> {
        let world = self.0.world_mut();
        let mut seats: Vec<_> = world.query::<&Combatant>().iter(world).cloned().collect();
        seats.sort_by_key(|seat| seat.slot);
        seats
    }

    /// The seat this player drives.
    pub fn slot(&mut self) -> Option<SlotId> {
        let world = self.0.world_mut();
        world
            .query_filtered::<&Combatant, With<LocalPlayer>>()
            .iter(world)
            .next()
            .map(|seat| seat.slot)
    }

    /// Presses the pedals of the car at this computer.
    pub fn drive(&mut self, input: DriveInput) {
        let world = self.0.world_mut();
        let mut cars = world.query_filtered::<&mut DriveInput, With<LocalVehicle>>();
        for mut wish in cars.iter_mut(world) {
            *wish = input;
        }
    }
}

/// Holds the car on course for a point.
pub fn head_for(peer: &mut Peer, goal: Vec3, throttle: f32) {
    let world = peer.0.world_mut();
    let mut cars =
        world.query_filtered::<(&Position, &Rotation, &mut DriveInput), With<LocalVehicle>>();
    for (position, rotation, mut wish) in cars.iter_mut(world) {
        let way = rotation.0.inverse() * (goal - position.0);
        *wish = DriveInput {
            throttle,
            steer: way.x.atan2(-way.z).clamp(-1.0, 1.0),
            ..default()
        };
    }
}

pub fn in_lobby(peer: &Peer) -> bool {
    matches!(peer.status(), NetStatus::Lobby { .. })
}

/// Two players who have found the server and each other.
pub fn two_in_the_lobby(server: &mut Peer, pace: Pace) -> (Peer, Peer) {
    let port = server.port();
    let mut ann = Peer::player(pace, "Ann");
    let mut bob = Peer::player(pace, "Bob");
    ann.join(port);
    until(&mut [server, &mut ann], "Ann in the lobby", 900, |p| {
        in_lobby(p[1])
    });
    bob.join(port);
    until(
        &mut [server, &mut ann, &mut bob],
        "both see each other",
        900,
        |p| {
            p[1..].iter().all(|peer| match peer.status() {
                NetStatus::Lobby { players, .. } => players.len() == 2,
                _ => false,
            })
        },
    );
    (ann, bob)
}

/// Runs until everybody has the same number of cars, a seat of their own, and a green light.
#[track_caller]
pub fn until_live(peers: &mut [&mut Peer], cars: usize) {
    until(peers, "a green light for everybody", 1200, |p| {
        p.iter_mut().enumerate().all(|(i, peer)| {
            let seated = i == 0 || peer.slot().is_some();
            seated && peer.cars().len() == cars && peer.state().phase == MatchPhase::Live
        })
    });
}

/// Runs everybody side by side until something is true. Returns the number of rounds it took.
#[track_caller]
pub fn until(
    peers: &mut [&mut Peer],
    what: &str,
    rounds: usize,
    mut done: impl FnMut(&mut [&mut Peer]) -> bool,
) -> usize {
    for round in 0..rounds {
        step(peers);
        if done(peers) {
            return round;
        }
    }
    let all: Vec<_> = peers
        .iter()
        .map(|p| p.0.world().get_resource::<NetStatus>().cloned())
        .collect();
    panic!("{what} did not happen within {rounds} rounds; the players see {all:#?}");
}

pub fn step(peers: &mut [&mut Peer]) {
    let start = Instant::now();
    for peer in peers.iter_mut() {
        peer.0.update();
    }
    let real = peers
        .iter()
        .any(|p| !p.0.world().contains_resource::<TimeUpdateStrategy>() || is_real(p));
    if real {
        let frame = Duration::from_micros(8_333);
        std::thread::sleep(frame.saturating_sub(start.elapsed()));
    }
}

fn is_real(peer: &Peer) -> bool {
    matches!(
        peer.0.world().resource::<TimeUpdateStrategy>(),
        TimeUpdateStrategy::Automatic
    )
}

pub fn run(peers: &mut [&mut Peer], rounds: usize) {
    for _ in 0..rounds {
        step(peers);
    }
}
