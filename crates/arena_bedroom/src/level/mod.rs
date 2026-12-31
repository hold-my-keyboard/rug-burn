//! The Kid's Bedroom as data: every solid, prop, hazard, pad, spawn, gate and the road map, built
//! by plain functions without an `App`. The plugin spawns it; the tests fly over it.
//!
//! One file per part of the room (`bed`, `dresser`, ...) adds its solids and its navigation nodes
//! together, so a ramp and the way a bot takes it cannot drift apart.

mod bed;
mod closet;
mod crown;
mod data;
mod desk;
mod dress;
mod dresser;
mod floor;
mod helix;
pub mod kit;
mod nav;
mod places;
mod props;
pub mod route;
mod shelf;
mod shell;
mod south;
mod spans;
mod stacks;
pub mod world;

pub use data::*;
pub use nav::{ARRIVED, CLEARANCE, Grid, NARROW, NavBuilder, WIDE, Way};

use crate::plan::*;
use asset_gen::prelude::*;
use bevy::prelude::*;
use core_sim::arena::{ArenaInfo, Checkpoint, PickupPad, SpawnPoint, ZoneSpot};
use kit::Kit;
use world::StaticWorld;

/// Everything under construction.
pub struct Builder {
    pub kit: Kit,
    pub nav: NavBuilder,
    pub spawns: Vec<SpawnPoint>,
    pub pads: Vec<PickupPad>,
    pub zones: Vec<ZoneSpot>,
    pub gates: Vec<Checkpoint>,
    pub toys: Vec<ToyDef>,
    pub clusters: Vec<props::Cluster>,
    pub props: Vec<PropDef>,
    pub volumes: Vec<VolumeDef>,
    pub movers: Vec<MoverDef>,
    /// Nodes on the floor that the floor grid has to connect to, and how far they may reach.
    pub floor_joints: Vec<(String, f32)>,
    /// Booster pads: prefix of the road's nodes, and where on it.
    pub boosters: Vec<(&'static str, Vec3)>,
}

/// The finished room.
#[derive(Debug)]
pub struct Level {
    pub piece: Piece,
    pub info: ArenaInfo,
    /// Different things among the props.
    pub toys: Vec<ToyDef>,
    pub props: Vec<PropDef>,
    pub volumes: Vec<VolumeDef>,
    pub movers: Vec<MoverDef>,
    /// Name of every navigation node, by its number, for messages and pictures.
    pub node_names: Vec<String>,
    /// Mistakes found in the data while building. Always empty in a good level.
    pub problems: Vec<String>,
}

impl Builder {
    fn new(detail: Detail) -> Self {
        Self {
            kit: Kit::new(detail),
            nav: NavBuilder::default(),
            spawns: Vec::new(),
            pads: Vec::new(),
            zones: Vec::new(),
            gates: Vec::new(),
            toys: Vec::new(),
            clusters: Vec::new(),
            props: Vec::new(),
            volumes: Vec::new(),
            movers: Vec::new(),
            floor_joints: Vec::new(),
            boosters: Vec::new(),
        }
    }

    /// A spawn point on the ground at `at`, facing `yaw` (0 faces north).
    pub fn spawn(&mut self, at: Vec3, yaw: f32, team: Option<u8>, grid: Option<u8>) {
        self.spawns.push(SpawnPoint {
            position: at,
            yaw,
            team,
            grid,
        });
    }
}

/// Pads float a little above the ground, so that every car's middle comes close to them.
const PAD_LIFT: f32 = 1.2;

impl Builder {
    /// Puts spawns, pads, zones and gates exactly on the ground.
    fn settle(&mut self, world: &StaticWorld) {
        let problems = &mut self.nav.problems;
        let mut rest = |what: &str, p: &mut Vec3| match world.settled(*p, bed::give(*p)) {
            Some(on_ground) => *p = on_ground,
            None => problems.push(format!("{what} at {p} hangs in the air")),
        };
        for spawn in &mut self.spawns {
            rest("spawn", &mut spawn.position);
        }
        for pad in self.pads.iter_mut().filter(|pad| !pad.air) {
            rest("pad", &mut pad.position);
            pad.position.y += PAD_LIFT;
        }
        for zone in &mut self.zones {
            rest(zone.name, &mut zone.position);
        }
        for gate in &mut self.gates {
            rest("gate", &mut gate.position);
        }
    }
}

impl Level {
    /// Builds the room. `detail` only decides whether meshes are made; everything else, solids,
    /// props, ids, comes out the same.
    pub fn build(detail: Detail) -> Self {
        let mut b = Builder::new(detail);
        shell::build(&mut b);
        floor::build(&mut b);
        bed::build(&mut b);
        helix::build(&mut b);
        desk::build(&mut b);
        shelf::build(&mut b);
        dresser::build(&mut b);
        spans::build(&mut b);
        closet::build(&mut b);
        south::build(&mut b);
        places::build(&mut b);
        props::build(&mut b);
        dress::build(&mut b);

        let mut kit = std::mem::take(&mut b.kit);
        b.volumes.append(&mut kit.volumes);
        let lanes = std::mem::take(&mut kit.lanes);
        let (piece, world) = kit.into_parts();
        b.nav.settle(&world, bed::give);
        b.settle(&world);
        b.settle_props(&world);
        for lane in &lanes {
            b.nav.problems.extend(lane.faults(&world, bed::give));
        }
        floor::net(&mut b, &world);
        b.nav.connect();
        for (road, pad) in std::mem::take(&mut b.boosters) {
            b.nav.boosted(road, pad);
        }
        b.nav.analyse(&world);
        for name in b.nav.cut_off() {
            b.nav
                .problems
                .push(format!("node {name} is cut off from the rest"));
        }
        let (nav, node_names, problems) = b.nav.finish();
        places::fuel(&nav, &world, &mut b.pads);
        let info = ArenaInfo {
            name: "The Kid's Bedroom",
            bounds_min: ROOM.min - Vec3::splat(20.0),
            bounds_max: ROOM.max + Vec3::new(20.0, 60.0, 80.0),
            spawns: b.spawns,
            pickups: b.pads,
            zones: b.zones,
            checkpoints: b.gates,
            lanes: lanes.iter().map(kit::Lane::middle).collect(),
            nav,
        };
        Self {
            piece,
            info,
            toys: b.toys,
            props: b.props,
            volumes: b.volumes,
            movers: b.movers,
            node_names,
            problems,
        }
    }
}
