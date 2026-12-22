//! A driving course with every kind of road: a ramp, a gap to jump, a drop and a booster. Every
//! shell that is allowed on it has to get to the end, driven by a real bot.

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::roads::RoadMap;
use bot_ai::{BotPlugin, Brain, Mood};
use core_sim::arena::{SpawnPoint, Volume, VolumeEffect};
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use std::time::Duration;

/// Distance between two lanes; every car has its own.
const LANE: f32 = 60.0;
/// Seconds a car may need for the whole course.
const TIME: f32 = 40.0;

/// Places of one lane, and how each is reached from the one before.
const COURSE: [(f32, f32, LinkKind); 10] = [
    (-60.0, 0.0, LinkKind::Drive),
    (0.0, 0.0, LinkKind::Drive),
    (62.0, 20.0, LinkKind::Ramp),
    (118.0, 20.0, LinkKind::Drive),
    (160.0, 17.0, LinkKind::Jump { min_speed: 50.0 }),
    (207.0, 17.0, LinkKind::Drive),
    (245.0, 0.0, LinkKind::Drop),
    (300.0, 0.0, LinkKind::Drive),
    (380.0, 0.0, LinkKind::Boost),
    (430.0, 0.0, LinkKind::Drive),
];

fn board(world: &mut World, center: Vec3, size: Vec3, tilt: f32) {
    world.spawn((
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
        Transform::from_translation(center).with_rotation(Quat::from_rotation_z(tilt)),
        world_layers(),
    ));
}

fn build(world: &mut World, lanes: usize) {
    let middle = LANE * lanes as f32 * 0.5;
    board(
        world,
        Vec3::new(200.0, -5.0, middle),
        Vec3::new(1200.0, 10.0, LANE * lanes as f32 + 400.0),
        0.0,
    );
    let mut arena = ArenaInfo {
        name: "Course",
        bounds_min: Vec3::splat(-2000.0),
        bounds_max: Vec3::splat(3000.0),
        ..default()
    };
    for lane in 0..lanes {
        let z = lane as f32 * LANE;
        // A ramp of 60 units that rises 20, its upper face meeting floor and platform.
        let rise: f32 = 20.0;
        let run: f32 = 60.0;
        let tilt = (rise / run).atan();
        let length = run.hypot(rise);
        let half = Vec3::new(run, rise, 0.0) * 0.5;
        let down = Vec3::new(tilt.sin(), -tilt.cos(), 0.0) * 1.0;
        board(
            world,
            half + down + Vec3::Z * z,
            Vec3::new(length, 2.0, 16.0),
            tilt,
        );
        board(
            world,
            Vec3::new(90.0, 10.0, z),
            Vec3::new(60.0, 20.0, 16.0),
            0.0,
        );
        board(
            world,
            Vec3::new(174.0, 8.5, z),
            Vec3::new(72.0, 17.0, 20.0),
            0.0,
        );
        world.spawn((
            Volume {
                half: Vec3::new(6.0, 4.0, 8.0),
                effect: VolumeEffect::Booster { speed: 110.0 },
            },
            Transform::from_xyz(303.0, 3.0, z)
                .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        ));
        let first = arena.nav.nodes.len() as NodeId;
        for (index, (x, y, kind)) in COURSE.into_iter().enumerate() {
            arena.nav.nodes.push(NavNode {
                position: Vec3::new(x, y, z),
                radius: 8.0,
                zone: NavZone::Floor,
                vantage: 0.0,
                cover: 0.0,
            });
            if index > 0 {
                arena.nav.links.push(NavLink {
                    from: first + index as NodeId - 1,
                    to: first + index as NodeId,
                    kind,
                    width: 14.0,
                });
            }
        }
        arena.spawns.push(SpawnPoint {
            position: Vec3::new(-60.0, 0.0, z),
            yaw: -std::f32::consts::FRAC_PI_2,
            team: None,
            grid: None,
        });
    }
    world.insert_resource(arena);
}

fn app(shells: &[Shell], skill: BotSkill) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        PhysicsPlugins::default(),
        CoreSimPlugin,
        BotPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.finish();
    app.cleanup();
    build(app.world_mut(), shells.len());
    // One team: nobody shoots at anybody.
    app.insert_resource(MatchConfig {
        combatants: shells.len() as u8,
        mode: GameMode::TeamDemolition,
        ..default()
    });
    for (lane, shell) in shells.iter().enumerate() {
        let slot = SlotId(lane as u8);
        let loadout = Loadout::stock(*shell);
        app.world_mut().spawn((
            Combatant {
                slot,
                name: shell.spec().name.into(),
                team: 0,
                bot: Some(skill),
            },
            loadout.clone(),
        ));
        app.world_mut().spawn((
            core_sim::vehicle::vehicle_bundle(
                slot,
                loadout,
                Vec3::new(-60.0, 0.6, lane as f32 * LANE),
                Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            ),
            Simulated,
        ));
    }
    app.world_mut().resource_mut::<MatchState>().phase = MatchPhase::Live;
    app.world_mut().resource_mut::<MatchState>().clock = 1000.0;
    // Lets the bots move in and the map compile.
    for _ in 0..5 {
        app.update();
    }
    app
}

/// Sends every car over its lane and returns the seconds each needed.
fn drive(shells: &[Shell], skill: BotSkill) -> Vec<(Shell, Option<f32>, Vec3)> {
    let mut app = app(shells, skill);
    let world = app.world_mut();
    let count = COURSE.len();
    let mut orders: Vec<Vec<u32>> = vec![Vec::new(); shells.len()];
    let map = world.resource::<RoadMap>();
    for (index, road) in map.roads.iter().enumerate() {
        orders[road.from as usize / count].push(index as u32);
    }
    for order in &mut orders {
        order.sort_by_key(|r| map.roads[*r as usize].from);
        assert_eq!(order.len(), count - 1);
    }
    let mut brains = world.query::<(&Combatant, &mut Brain)>();
    for (seat, mut brain) in brains.iter_mut(world) {
        brain.send(orders[seat.slot.0 as usize].clone());
    }
    let mut results: Vec<(Shell, Option<f32>, Vec3)> =
        shells.iter().map(|s| (*s, None, Vec3::ZERO)).collect();
    let mut cars = app
        .world_mut()
        .query::<(&Vehicle, &Position, &VehicleState, &DriveInput, &Rotation)>();
    let mut moods = app.world_mut().query::<(&Combatant, &Mood)>();
    // WATCH=Skiff cargo test -p bot_ai --test course -- --nocapture
    let watched = std::env::var("WATCH").unwrap_or_default();
    for tick in 0..(TIME * TICK_HZ as f32) as u32 {
        app.update();
        for (vehicle, at, motion, input, turn) in cars.iter(app.world()) {
            let result = &mut results[vehicle.slot.0 as usize];
            result.2 = at.0;
            if vehicle.spec().name == watched && tick.is_multiple_of(12) && result.1.is_none() {
                let mood = moods
                    .iter(app.world())
                    .find(|(s, _)| s.slot == vehicle.slot);
                let (wants, road, stuck) =
                    mood.map_or((0.0, None, 0.0), |(_, m)| (m.wants, m.road, m.stuck_for));
                let nose = turn.0 * Vec3::NEG_Z;
                println!(
                    "{:5.1} at ({:6.1} {:5.1} {:5.1}) nose ({:4.1} {:4.1} {:4.1}) up {:4.1} speed {:5.1} \
                     wants {wants:5.1} road {road:?} stuck {stuck:3.1} | gas {:4.1} steer {:4.1} brake {} \
                     boost {} {:4.2} wheels {}",
                    tick as f32 * TICK,
                    at.0.x,
                    at.0.y,
                    at.0.z - vehicle.slot.0 as f32 * LANE,
                    nose.x,
                    nose.y,
                    nose.z,
                    (turn.0 * Vec3::Y).y,
                    motion.speed,
                    input.throttle,
                    input.steer,
                    u8::from(input.handbrake),
                    u8::from(input.boost),
                    motion.boost,
                    motion.grounded,
                );
            }
            if at.0.x > COURSE[count - 1].0 - 15.0 && result.1.is_none() {
                result.1 = Some(tick as f32 * TICK);
            }
        }
    }
    results
}

#[test]
fn every_shell_that_can_jump_finishes_the_course() {
    let shells: Vec<Shell> = Shell::ALL
        .into_iter()
        .filter(|s| s.class() != VehicleClass::Tank)
        .collect();
    let mut failed = Vec::new();
    for (shell, time, end) in drive(&shells, BotSkill::Veteran) {
        let name = shell.spec().name;
        match time {
            Some(time) => println!("{name:<12} {time:5.1} s"),
            None => failed.push(format!("{name} ended at {end:.0}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
