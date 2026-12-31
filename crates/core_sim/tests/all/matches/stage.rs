//! A small arena, simple drivers and an eye on everything that must never happen.

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use core_sim::arena::{Checkpoint, PickupPad, SpawnPoint, ZoneSpot};
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::time::Duration;

/// Radius of the ring road the races use.
pub const RING: f32 = 130.0;
const GATES: usize = 8;
const RING_NODES: usize = 32;

fn on_ring(turn: f32, radius: f32) -> Vec3 {
    let (sin, cos) = (turn * TAU).sin_cos();
    Vec3::new(sin * radius, 0.0, -cos * radius)
}

/// Heading that faces along a direction.
pub fn yaw_of(direction: Vec3) -> f32 {
    (-direction.x).atan2(-direction.z)
}

/// Facts about the test arena. `marked` adds team starts and a race grid.
fn info(marked: bool) -> ArenaInfo {
    let mut spawns: Vec<SpawnPoint> = (0..14)
        .map(|i| {
            let turn = i as f32 / 14.0;
            let position = on_ring(turn, if i % 2 == 0 { 175.0 } else { 85.0 });
            SpawnPoint {
                position,
                yaw: yaw_of(-position),
                team: None,
                grid: None,
            }
        })
        .collect();
    if marked {
        for team in [0u8, 1] {
            for i in 0..6 {
                let x = if team == 0 { -205.0 } else { 205.0 };
                spawns.push(SpawnPoint {
                    position: Vec3::new(x, 0.0, i as f32 * 16.0 - 40.0),
                    yaw: yaw_of(Vec3::NEG_X * x),
                    team: Some(team),
                    grid: None,
                });
            }
        }
        for place in 0..12u8 {
            let row = f32::from(place / 2);
            let side = if place % 2 == 0 { -5.0 } else { 5.0 };
            spawns.push(SpawnPoint {
                position: Vec3::new(-12.0 - row * 14.0, 0.0, -RING + side),
                yaw: yaw_of(Vec3::X),
                team: None,
                grid: Some(place),
            });
        }
    }
    let mut nav = NavGraph::default();
    for i in 0..RING_NODES {
        nav.nodes.push(NavNode {
            position: on_ring(i as f32 / RING_NODES as f32, RING),
            radius: 8.0,
            zone: NavZone::Floor,
            vantage: 0.0,
            cover: 0.0,
        });
        let next = (i + 1) % RING_NODES;
        for (from, to) in [(i, next), (next, i)] {
            nav.links.push(NavLink {
                from: from as NodeId,
                to: to as NodeId,
                kind: LinkKind::Drive,
                width: 20.0,
            });
        }
    }
    ArenaInfo {
        name: "Test Room",
        bounds_min: Vec3::new(-260.0, -20.0, -230.0),
        bounds_max: Vec3::new(260.0, 200.0, 230.0),
        spawns,
        pickups: vec![PickupPad {
            position: Vec3::new(0.0, 0.0, 30.0),
            kind: PickupKind::Boost,
            air: false,
        }],
        zones: [(0.0, 0.0), (110.0, 60.0), (-100.0, -70.0), (30.0, 120.0)]
            .into_iter()
            .map(|(x, z)| ZoneSpot {
                name: "Spot",
                position: Vec3::new(x, 0.0, z),
                radius: 22.0,
            })
            .collect(),
        lanes: Vec::new(),
        checkpoints: (0..GATES)
            .map(|i| {
                let turn = i as f32 / GATES as f32;
                Checkpoint {
                    position: on_ring(turn, RING),
                    forward: on_ring(turn + 0.25, 1.0),
                    half_width: 24.0,
                }
            })
            .collect(),
        nav,
    }
}

/// Everything the cues said, sorted out for the tests.
#[derive(Resource, Default)]
pub struct Log {
    pub calls: Vec<(f32, Announcement)>,
    pub spawned: Vec<(SlotId, Vec3)>,
    pub put_back: Vec<(SlotId, Vec3, Vec3)>,
    pub wrecked: Vec<(SlotId, Option<SlotId>)>,
    pub assists: Vec<(SlotId, SlotId)>,
    pub answers: Vec<SeatAssigned>,
}

fn keep_log(
    state: Res<MatchState>,
    mut log: ResMut<Log>,
    mut cues: MessageReader<FxCue>,
    mut answers: MessageReader<SeatAssigned>,
) {
    for cue in cues.read() {
        match *cue {
            FxCue::Announce(call) => log.calls.push((state.elapsed, call)),
            FxCue::Spawned { slot, point } => log.spawned.push((slot, point)),
            FxCue::PutBack { slot, from, point } => log.put_back.push((slot, from, point)),
            FxCue::Wrecked { slot, by, .. } => log.wrecked.push((slot, by)),
            FxCue::Assist { slot, victim } => log.assists.push((slot, victim)),
            _ => {}
        }
    }
    log.answers.extend(answers.read().copied());
}

/// How the test drivers drive. Seats without a driver stand still.
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub enum Drivers {
    Nobody,
    Everybody,
}

/// What a test driver remembers.
#[derive(Component, Default)]
struct Habit {
    stuck: f32,
    reverse: f32,
}

fn give_habits(mut commands: Commands, cars: Query<Entity, (With<Vehicle>, Without<Habit>)>) {
    for car in &cars {
        commands.entity(car).insert(Habit::default());
    }
}

/// Points at the goal of the mode, shoots at the closest enemy, backs up when stuck.
fn drive(
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    arena: Res<ArenaInfo>,
    drivers: Res<Drivers>,
    seats: Query<(&Combatant, &Score)>,
    mut cars: ParamSet<(
        Query<(&Vehicle, &Position)>,
        Query<(
            &Vehicle,
            &Position,
            &Rotation,
            &LinearVelocity,
            &mut DriveInput,
            &mut Habit,
        )>,
    )>,
) {
    if *drivers == Drivers::Nobody || state.phase != MatchPhase::Live {
        return;
    }
    let seat_of: BTreeMap<SlotId, (&Combatant, &Score)> =
        seats.iter().map(|(c, s)| (c.slot, (c, s))).collect();
    let mut others: Vec<(SlotId, Vec3)> = cars.p0().iter().map(|(v, p)| (v.slot, p.0)).collect();
    others.sort_by_key(|o| o.0);
    for (vehicle, position, rotation, velocity, mut input, mut habit) in &mut cars.p1() {
        let Some((seat, score)) = seat_of.get(&vehicle.slot) else {
            continue;
        };
        let here = position.0;
        let enemy = others
            .iter()
            .filter(|(slot, _)| {
                *slot != seat.slot
                    && !seat_of
                        .get(slot)
                        .is_some_and(|(other, _)| seat.is_ally(other, &config))
            })
            .min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)))
            .map(|(_, p)| *p);
        let goal = match config.mode {
            GameMode::RaceToKill if !arena.checkpoints.is_empty() => {
                // Along the ring, everybody in a lane of their own.
                let turn = here.x.atan2(-here.z) / TAU;
                let lane = f32::from(vehicle.slot.0 % 5) * 5.0 - 10.0;
                on_ring(turn + 0.05, RING + lane)
            }
            GameMode::KingOfTheDresser => arena.zones[state.zone as usize].position,
            _ => enemy.unwrap_or(Vec3::ZERO),
        };
        let nose = rotation.0 * Vec3::NEG_Z;
        let right = rotation.0 * Vec3::X;
        let to_goal = goal - here;
        let angle = to_goal.dot(right).atan2(to_goal.dot(nose));
        // Not all equally fast, so that somebody wins.
        let pace = 0.75 + 0.02 * f32::from(vehicle.slot.0);
        *input = DriveInput {
            steer: (angle * 1.6).clamp(-1.0, 1.0),
            throttle: if angle.abs() > 2.2 { -0.6 } else { pace },
            aim_yaw: input.aim_yaw,
            aim_pitch: input.aim_pitch,
            ..default()
        };
        if config.mode == GameMode::KingOfTheDresser && to_goal.length() < 8.0 {
            input.throttle = 0.0;
            input.handbrake = true;
        }
        if habit.reverse > 0.0 {
            habit.reverse -= TICK;
            input.throttle = -1.0;
            input.steer = -input.steer;
        } else if input.throttle.abs() > 0.3 && velocity.length() < 3.0 {
            habit.stuck += TICK;
            if habit.stuck > 1.0 {
                *habit = Habit {
                    stuck: 0.0,
                    reverse: 0.9,
                };
            }
        } else {
            habit.stuck = 0.0;
        }
        if let Some(enemy) = enemy {
            input.look_along(enemy + Vec3::Y - here - Vec3::Y * vehicle.spec().primary_mount.y);
            input.fire_primary = enemy.distance(here) < 110.0;
        }
        let _ = score;
    }
}

/// The app under test.
pub struct Stage {
    pub app: App,
    /// Entities in an empty arena.
    empty: usize,
}

impl Stage {
    /// An arena with team starts and a race grid.
    pub fn new() -> Self {
        Self::with(info(true))
    }

    /// An arena that marks neither team starts nor a race grid.
    pub fn unmarked() -> Self {
        Self::with(info(false))
    }

    fn with(info: ArenaInfo) -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::state::app::StatesPlugin,
            PhysicsPlugins::default(),
            CoreSimPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )))
        .insert_resource(Drivers::Everybody)
        .init_resource::<Log>()
        .add_systems(
            FixedUpdate,
            (give_habits, drive).chain().in_set(SimSet::Input),
        )
        .add_systems(FixedPostUpdate, keep_log.after(SimPostSet::Cleanup));
        let mut solid = |x: f32, y: f32, z: f32, size: Vec3| {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_xyz(x, y, z),
                GroundSurface::Hardwood,
                world_layers(),
            ));
        };
        solid(0.0, -5.0, 0.0, Vec3::new(500.0, 10.0, 440.0));
        for side in [-1.0, 1.0] {
            solid(side * 245.0, 30.0, 0.0, Vec3::new(10.0, 80.0, 440.0));
            solid(0.0, 30.0, side * 215.0, Vec3::new(500.0, 80.0, 10.0));
        }
        for (x, z) in [(45.0, 20.0), (-50.0, 35.0), (-30.0, -50.0), (60.0, -45.0)] {
            solid(x, 6.0, z, Vec3::splat(12.0));
        }
        app.insert_resource(info);
        app.finish();
        app.cleanup();
        let mut stage = Self { app, empty: 0 };
        // Some engine entities appear with the first ticks.
        stage.ticks(3);
        stage.empty = stage.entities();
        stage
    }

    pub fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    pub fn entities(&mut self) -> usize {
        self.world()
            .query::<Entity>()
            .iter(self.app.world())
            .count()
    }

    pub fn state(&self) -> &MatchState {
        self.app.world().resource::<MatchState>()
    }

    pub fn results(&self) -> &MatchResults {
        self.app.world().resource::<MatchResults>()
    }

    pub fn log(&self) -> &Log {
        self.app.world().resource::<Log>()
    }

    pub fn clear_log(&mut self) {
        *self.world().resource_mut::<Log>() = Log::default();
    }

    pub fn calls(&self) -> Vec<Announcement> {
        self.log().calls.iter().map(|(_, call)| *call).collect()
    }

    pub fn send<M: Message>(&mut self, message: M) {
        self.world().write_message(message);
    }

    pub fn start(&mut self, config: MatchConfig, seats: Vec<Seat>) {
        self.clear_log();
        self.send(StartMatch { config, seats });
        self.ticks(1);
    }

    pub fn end(&mut self) {
        self.send(EndMatch);
        self.ticks(1);
    }

    pub fn ticks(&mut self, count: usize) {
        for _ in 0..count {
            self.app.update();
        }
    }

    pub fn seconds(&mut self, seconds: f32) {
        self.ticks((seconds * TICK_HZ as f32).round() as usize);
    }

    /// Runs until the green light.
    pub fn wait_for_go(&mut self) {
        for _ in 0..600 {
            if self.state().phase == MatchPhase::Live {
                return;
            }
            self.ticks(1);
        }
        panic!("the match does not start: {:?}", self.state());
    }

    /// Plays to the end, checking every tick, and returns the match length.
    pub fn play(&mut self, limit: f32) -> f32 {
        let seats = self.seats();
        for _ in 0..(limit * TICK_HZ as f32) as usize {
            self.ticks(1);
            self.check(&seats);
            if self.state().phase == MatchPhase::Over {
                return self.state().elapsed;
            }
        }
        panic!("no end after {limit} seconds: {:?}", self.state());
    }

    pub fn seats(&mut self) -> Vec<SlotId> {
        let mut seats: Vec<SlotId> = self
            .world()
            .query::<&Combatant>()
            .iter(self.app.world())
            .map(|c| c.slot)
            .collect();
        seats.sort();
        seats
    }

    /// Score sheet by slot.
    pub fn scores(&mut self) -> BTreeMap<SlotId, Score> {
        self.world()
            .query::<(&Combatant, &Score)>()
            .iter(self.app.world())
            .map(|(c, s)| (c.slot, *s))
            .collect()
    }

    pub fn combatant(&mut self, slot: SlotId) -> Combatant {
        self.world()
            .query::<&Combatant>()
            .iter(self.app.world())
            .find(|c| c.slot == slot)
            .cloned()
            .unwrap_or_else(|| panic!("no seat {slot:?}"))
    }

    /// Cars by slot.
    pub fn cars(&mut self) -> BTreeMap<SlotId, Entity> {
        self.world()
            .query::<(Entity, &Vehicle)>()
            .iter(self.app.world())
            .map(|(e, v)| (v.slot, e))
            .collect()
    }

    pub fn car(&mut self, slot: u8) -> Entity {
        self.cars()
            .get(&SlotId(slot))
            .copied()
            .unwrap_or_else(|| panic!("seat {slot} has no car"))
    }

    pub fn position(&mut self, slot: u8) -> Vec3 {
        let car = self.car(slot);
        self.get::<Position>(car).0
    }

    pub fn get<C: Component>(&self, entity: Entity) -> &C {
        self.app
            .world()
            .get::<C>(entity)
            .unwrap_or_else(|| panic!("{entity} has no {}", std::any::type_name::<C>()))
    }

    /// Lifts a car somewhere else, facing along a heading.
    pub fn place(&mut self, slot: u8, to: Vec3, yaw: f32) {
        let car = self.car(slot);
        let mut car = self.world().entity_mut(car);
        car.get_mut::<Position>().unwrap().0 = to;
        car.get_mut::<Rotation>().unwrap().0 = Quat::from_rotation_y(yaw);
        car.get_mut::<LinearVelocity>().unwrap().0 = Vec3::ZERO;
        car.get_mut::<AngularVelocity>().unwrap().0 = Vec3::ZERO;
    }

    /// Takes the last hit point of a car, the way the combat code reports it.
    pub fn wreck(&mut self, victim: u8, by: Option<u8>, source: DamageSource) {
        let car = self.car(victim);
        let point = self.position(victim);
        self.world().get_mut::<Health>(car).unwrap().current = 0.0;
        self.send(FxCue::Wrecked {
            slot: SlotId(victim),
            by: by.map(SlotId),
            source,
            point,
        });
    }

    /// What must be true in every tick of a match.
    pub fn check(&mut self, seats: &[SlotId]) {
        let elapsed = self.state().elapsed;
        assert_eq!(self.seats(), seats, "seats changed at {elapsed}");
        let mut slots: Vec<SlotId> = self
            .world()
            .query::<&Vehicle>()
            .iter(self.app.world())
            .map(|v| v.slot)
            .collect();
        slots.sort();
        let total = slots.len();
        slots.dedup();
        assert_eq!(slots.len(), total, "a seat with two cars at {elapsed}");
        let waiting: Vec<(SlotId, f32)> = self
            .world()
            .query::<(&Combatant, &RespawnTimer)>()
            .iter(self.app.world())
            .filter(|(c, _)| !slots.contains(&c.slot))
            .map(|(c, t)| (c.slot, t.0))
            .collect();
        for (slot, timer) in waiting {
            // Whoever holds the zone in a team match waits five seconds, everybody else three.
            assert!(timer <= 5.1, "{slot:?} waits {timer} seconds");
        }
        let mut ranks: Vec<u8> = self.scores().values().map(|s| s.rank).collect();
        ranks.sort();
        let expected: Vec<u8> = (1..=seats.len() as u8).collect();
        assert_eq!(ranks, expected, "ranks at {elapsed}");
    }

    /// Nothing of the match may be left in the arena.
    pub fn check_empty(&mut self) {
        assert_eq!(self.entities(), self.empty, "leftover entities");
        assert_eq!(*self.state(), MatchState::default());
        assert!(self.results().is_empty());
    }

    /// Everything that can differ between two runs, as bits.
    pub fn fingerprint(&mut self) -> Vec<u32> {
        let cars = self.cars();
        let mut bits: Vec<u32> = Vec::new();
        for (slot, car) in cars {
            bits.push(u32::from(slot.0));
            let p = self.get::<Position>(car).0;
            let r = self.get::<Rotation>(car).0;
            bits.extend(p.to_array().map(f32::to_bits));
            bits.extend(r.to_array().map(f32::to_bits));
            bits.push(self.get::<Health>(car).current.to_bits());
        }
        for (slot, score) in self.scores() {
            bits.extend([
                u32::from(slot.0),
                score.points,
                u32::from(score.wrecks),
                u32::from(score.deaths),
                u32::from(score.rank),
                u32::from(score.gate),
                score.zone_seconds.to_bits(),
            ]);
        }
        bits
    }
}

/// A person with a stock build.
pub fn person(name: &str, shell: Shell) -> Seat {
    Seat {
        name: name.to_owned(),
        loadout: Loadout::stock(shell),
        bot: None,
        local: false,
    }
}
