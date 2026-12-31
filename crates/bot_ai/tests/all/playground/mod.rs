//! A small arena for scenes: a flat floor with a grid of roads, a wall in the middle, and a
//! platform with a ramp and a good view.

#![allow(dead_code, reason = "every test file uses another part")]

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bot_ai::{BotPlugin, Brain, Goal};
use core_sim::arena::{Checkpoint, ZoneSpot};
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use core_sim::vehicle::vehicle_bundle;
use std::time::Duration;

/// Distance between two places of the grid.
const STEP: f32 = 30.0;
/// The grid goes from -SIDE to SIDE places in both directions.
const SIDE: i32 = 6;
/// Top of the platform, in the corner at (150, -150).
pub const LOOKOUT: Vec3 = Vec3::new(150.0, 16.0, -150.0);

fn board(world: &mut World, center: Vec3, size: Vec3, tilt: f32) {
    world.spawn((
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
        Transform::from_translation(center).with_rotation(Quat::from_rotation_z(tilt)),
        world_layers(),
    ));
}

fn blocked(x: f32, z: f32) -> bool {
    // The wall from (-75, 0) to (75, 0) and the platform with its ramp.
    (z.abs() < 8.0 && x.abs() < 82.0) || (z < -120.0 && x > 50.0)
}

fn roads() -> NavGraph {
    let mut graph = NavGraph::default();
    let mut ids = std::collections::BTreeMap::new();
    for i in -SIDE..=SIDE {
        for j in -SIDE..=SIDE {
            let (x, z) = (i as f32 * STEP, j as f32 * STEP);
            if blocked(x, z) {
                continue;
            }
            ids.insert((i, j), graph.nodes.len() as NodeId);
            graph.nodes.push(NavNode {
                position: Vec3::new(x, 0.0, z),
                radius: 13.0,
                zone: NavZone::Floor,
                vantage: 0.1,
                cover: if z.abs() < 40.0 && x.abs() < 70.0 {
                    0.8
                } else {
                    0.1
                },
            });
        }
    }
    let mut link = |from: NodeId, to: NodeId, kind, width| {
        graph.links.push(NavLink {
            from,
            to,
            kind,
            width,
        });
    };
    for (&(i, j), &from) in &ids {
        for (di, dj) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
            let Some(&to) = ids.get(&(i + di, j + dj)) else {
                continue;
            };
            let (x, z) = (
                (i as f32 + di as f32 * 0.5) * STEP,
                (j as f32 + dj as f32 * 0.5) * STEP,
            );
            if blocked(x, z) {
                continue;
            }
            link(from, to, LinkKind::Drive, 20.0);
            link(to, from, LinkKind::Drive, 20.0);
        }
    }
    // Up to the lookout from the west.
    let foot = graph.nodes.len() as NodeId;
    for (position, vantage) in [
        (Vec3::new(62.0, 0.0, -150.0), 0.1),
        (Vec3::new(122.0, 16.0, -150.0), 0.6),
        (LOOKOUT, 1.0),
    ] {
        graph.nodes.push(NavNode {
            position,
            radius: 9.0,
            zone: NavZone::Desk,
            vantage,
            cover: 0.2,
        });
    }
    let near = ids[&(1, -5)];
    let mut link = |from, to, kind| {
        graph.links.push(NavLink {
            from,
            to,
            kind,
            width: 16.0,
        });
    };
    for (a, b) in [(near, foot), (foot + 1, foot + 2)] {
        link(a, b, LinkKind::Drive);
        link(b, a, LinkKind::Drive);
    }
    link(foot, foot + 1, LinkKind::Ramp);
    link(foot + 1, foot, LinkKind::Drive);
    graph
}

pub struct Scene {
    pub app: App,
}

impl Scene {
    pub fn new(mode: GameMode) -> Self {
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
        let world = app.world_mut();
        board(
            world,
            Vec3::new(0.0, -5.0, 0.0),
            Vec3::new(900.0, 10.0, 900.0),
            0.0,
        );
        board(
            world,
            Vec3::new(0.0, 10.0, 0.0),
            Vec3::new(150.0, 20.0, 4.0),
            0.0,
        );
        board(
            world,
            Vec3::new(150.0, 8.0, -150.0),
            Vec3::new(56.0, 16.0, 40.0),
            0.0,
        );
        let (run, rise): (f32, f32) = (56.0, 16.0);
        let tilt = (rise / run).atan();
        let middle = Vec3::new(122.0 - run * 0.5, rise * 0.5, -150.0)
            + Vec3::new(tilt.sin(), -tilt.cos(), 0.0);
        board(world, middle, Vec3::new(run.hypot(rise), 2.0, 18.0), tilt);
        world.insert_resource(ArenaInfo {
            name: "Playground",
            bounds_min: Vec3::splat(-1000.0),
            bounds_max: Vec3::splat(1000.0),
            zones: vec![ZoneSpot {
                name: "Middle",
                position: Vec3::new(-90.0, 0.0, 90.0),
                radius: 22.0,
            }],
            // Around the wall, clockwise seen from above.
            checkpoints: [
                (0.0, -90.0, Vec3::X),
                (120.0, 0.0, Vec3::Z),
                (0.0, 90.0, Vec3::NEG_X),
                (-120.0, 0.0, Vec3::NEG_Z),
            ]
            .map(|(x, z, forward)| Checkpoint {
                position: Vec3::new(x, 0.0, z),
                forward,
                half_width: 16.0,
            })
            .to_vec(),
            nav: roads(),
            ..default()
        });
        app.insert_resource(MatchConfig {
            mode,
            ..MatchConfig::for_mode(mode)
        });
        let mut state = app.world_mut().resource_mut::<MatchState>();
        state.phase = MatchPhase::Live;
        state.clock = 10_000.0;
        state.zone_clock = 10_000.0;
        Self { app }
    }

    /// A bot and its car, looking towards `toward`.
    pub fn bot(&mut self, slot: u8, team: u8, shell: Shell, at: Vec3, toward: Vec3) -> Entity {
        self.seat(slot, team, shell, at, toward, Some(BotSkill::Veteran))
    }

    /// A car nobody drives.
    pub fn dummy(&mut self, slot: u8, team: u8, shell: Shell, at: Vec3) -> Entity {
        self.seat(slot, team, shell, at, at + Vec3::NEG_Z, None)
    }

    pub fn seat(
        &mut self,
        slot: u8,
        team: u8,
        shell: Shell,
        at: Vec3,
        toward: Vec3,
        bot: Option<BotSkill>,
    ) -> Entity {
        let loadout = Loadout::stock(shell);
        let way = toward - at;
        let world = self.app.world_mut();
        world.spawn((
            Combatant {
                slot: SlotId(slot),
                name: shell.spec().name.into(),
                team,
                bot,
            },
            loadout.clone(),
        ));
        world
            .spawn((
                vehicle_bundle(
                    SlotId(slot),
                    loadout,
                    at + Vec3::Y * 0.6,
                    Quat::from_rotation_y((-way.x).atan2(-way.z)),
                ),
                Simulated,
            ))
            .id()
    }

    pub fn pad(&mut self, index: u16, kind: PickupKind, at: Vec3) {
        self.app.world_mut().spawn((
            Pickup {
                kind,
                pad: index,
                air: false,
                cooldown: 0.0,
            },
            Transform::from_translation(at),
        ));
    }

    /// Runs the scene and calls `look` after every tick until it returns true. Returns the seconds
    /// that took, or nothing if the time ran out.
    pub fn until(&mut self, seconds: f32, mut look: impl FnMut(&mut World) -> bool) -> Option<f32> {
        for tick in 0..(seconds * TICK_HZ as f32) as u32 {
            self.app.update();
            if look(self.app.world_mut()) {
                return Some(tick as f32 * TICK);
            }
        }
        None
    }
}

pub fn place(world: &World, car: Entity) -> Vec3 {
    world
        .get::<Position>(car)
        .map_or(Vec3::splat(f32::NAN), |p| p.0)
}

pub fn goal(world: &mut World, slot: u8) -> Goal {
    let mut brains = world.query::<(&Combatant, &Brain)>();
    brains
        .iter(world)
        .find(|(seat, _)| seat.slot.0 == slot)
        .map_or(Goal::Idle, |(_, brain)| brain.goal())
}
