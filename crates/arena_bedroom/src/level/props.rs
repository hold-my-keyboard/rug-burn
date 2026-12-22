//! Everything loose: what cars hide behind, crash through and push off the table.
//!
//! Things come in clusters: a wall, a tower, a row of dominoes. A cluster is put down at a spot of the
//! plan and settles onto whatever is really there; the things in it keep their places to each other.

use super::Builder;
use super::data::{PropDef, Rolls, ToyDef, VolumeDef};
use super::helix;
use super::route::{EAST, NORTH};
use super::world::StaticWorld;
use crate::plan::*;
use crate::toy_collider;
use asset_gen::soft;
use asset_gen::toys::{self, Group, Toy, blocks, bricks, games, kitchen, spinning, stationery};
use avian3d::prelude::Collider;
use bevy::prelude::*;
use core_sim::arena::{PropKind, SpawnPoint, Volume, VolumeEffect};
use std::f32::consts::FRAC_PI_4;

/// Edge of the big and of the small letter blocks.
const BLOCK: f32 = 8.0;
const SMALL: f32 = 6.0;
/// Radius of the marbles that run down the helix, how often each one starts, and its first push.
const MARBLE: f32 = 2.2;
const EVERY: f32 = 36.0;
const RUNNERS: usize = 4;
const PUSH: f32 = 14.0;
/// How far a cluster looks up and down for its ground, and how uneven that may be.
const REACH: f32 = 4.0;
const LEVEL: f32 = 0.35;
/// A cluster whose spot is taken looks around in this many rings, this far apart.
const RINGS: u8 = 5;
const RING: f32 = 4.0;
/// Things are lifted by this much when they look for room, so that they do not touch the ground.
const LIFT: f32 = 0.2;
/// Room that a car needs where it starts.
const START: f32 = 10.0;
/// How much thick dust slows a car, in units/s² per unit/s.
const DUST: f32 = 0.8;

/// Things that stand together.
#[derive(Clone, Debug)]
pub struct Cluster {
    pub name: &'static str,
    /// Spot on the plan; the height only says on which floor.
    pub at: Vec3,
    pub yaw: f32,
    /// Number of the toy and its place in the cluster, with the ground at 0.
    pub members: Vec<(usize, Transform)>,
    pub rolls: Option<Rolls>,
}

pub fn build(b: &mut Builder) {
    letters(b);
    walls(b);
    games_on_the_floor(b);
    runners(b);
    under_the_bed(b);
    scattered(b);
}

impl Cluster {
    /// The free spot closest to where the plan puts it: whatever else stands in the room was there
    /// first.
    fn place(
        &self,
        world: &StaticWorld,
        toys: &[ToyDef],
        shapes: &[Option<Collider>],
        starts: &[SpawnPoint],
    ) -> Option<Transform> {
        let around = (1..=RINGS).flat_map(|ring| {
            (0..8u8).map(move |k| {
                let angle = f32::from(k) * FRAC_PI_4;
                Vec3::new(angle.cos(), 0.0, angle.sin()) * RING * f32::from(ring)
            })
        });
        std::iter::once(Vec3::ZERO).chain(around).find_map(|aside| {
            let ground = world.settled(self.at + aside, REACH)?;
            let base =
                Transform::from_translation(ground).with_rotation(Quat::from_rotation_y(self.yaw));
            // What rolls starts on a track, between its rails.
            let free = self.rolls.is_some()
                || self.members.iter().all(|(toy, place)| {
                    let home = resting(base, *place, &toys[*toy]);
                    let at = home.translation;
                    let lifted = home.with_translation(at + Vec3::Y * LIFT);
                    let sticks = shapes[*toy]
                        .as_ref()
                        .is_some_and(|shape| world.touches(shape, lifted));
                    let level = world
                        .ground(at.x, at.z, ground.y + 1.0)
                        .is_some_and(|(y, _)| (y - ground.y).abs() < LEVEL);
                    let in_the_way = starts.iter().any(|s| s.position.distance(at) < START);
                    !sticks && level && !in_the_way
                });
            free.then_some(base)
        })
    }
}

/// Where a member of a cluster rests when the cluster stands at `base`.
fn resting(base: Transform, place: Transform, def: &ToyDef) -> Transform {
    base * place * Transform::from_xyz(0.0, def.toy.rest, 0.0)
}

impl Builder {
    fn toy(&mut self, name: &'static str, toy: Toy) -> usize {
        self.toys.push(ToyDef { name, toy });
        self.toys.len() - 1
    }

    /// Puts one thing down.
    fn loose(&mut self, name: &'static str, toy: Toy, at: Vec3, yaw: f32) {
        let toy = self.toy(name, toy);
        self.cluster(name, at, yaw, vec![(toy, Transform::IDENTITY)]);
    }

    fn cluster(
        &mut self,
        name: &'static str,
        at: Vec3,
        yaw: f32,
        members: Vec<(usize, Transform)>,
    ) {
        self.clusters.push(Cluster {
            name,
            at,
            yaw,
            members,
            rolls: None,
        });
    }

    /// Puts a ready-made group down.
    fn group(&mut self, name: &'static str, group: Group, at: Vec3, yaw: f32) {
        let first = self.toys.len();
        let toys = group.toys.into_iter().map(|toy| ToyDef { name, toy });
        self.toys.extend(toys);
        let members = group
            .places
            .into_iter()
            .map(|(toy, place)| (first + toy, place))
            .collect();
        self.cluster(name, at, yaw, members);
    }

    /// Turns clusters into props that stand on the finished room.
    pub fn settle_props(&mut self, world: &StaticWorld) {
        let shapes: Vec<Option<Collider>> = self.toys.iter().map(toy_collider).collect();
        let mut number = 0;
        for cluster in std::mem::take(&mut self.clusters) {
            let Some(base) = cluster.place(world, &self.toys, &shapes, &self.spawns) else {
                self.nav
                    .problems
                    .push(format!("{} at {} finds no room", cluster.name, cluster.at));
                continue;
            };
            for (toy, place) in cluster.members {
                self.props.push(PropDef {
                    toy,
                    home: resting(base, place, &self.toys[toy]),
                    cluster: number,
                    rolls: cluster.rolls,
                });
            }
            number += 1;
        }
    }
}

/// Letter blocks: a castle around the middle of the rug, two pyramids, and strays.
fn letters(b: &mut Builder) {
    let detail = b.kit.detail;
    let big: Vec<usize> = core_sim::brand::BLOCKS
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let toy = blocks::block_with_letter(c, BLOCK, 100 + i as u32, detail);
            b.toy("letter_block", toy)
        })
        .collect();
    let small: Vec<usize> = "TOYKBE"
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let toy = blocks::block_with_letter(c, SMALL, 140 + i as u32, detail);
            b.toy("letter_block", toy)
        })
        .collect();
    let y = RUG.max.y;
    // Four corner towers; the pad between them holds the shield.
    for (i, (x, z)) in [(-9.0, -17.0), (29.0, -17.0), (-11.0, 21.0), (29.0, 19.0)]
        .into_iter()
        .enumerate()
    {
        let lean = [0.12, -0.2, 0.3, -0.08][i];
        let place = |k: usize, turn: f32| {
            // Exactly on the one below. With a gap the upper one drops, and the tower creeps.
            Transform::from_xyz(0.0, k as f32 * BLOCK, 0.0)
                .with_rotation(Quat::from_rotation_y(turn))
        };
        b.cluster(
            "block_tower",
            Vec3::new(x, y, z),
            lean,
            vec![(big[i], place(0, 0.0)), (big[i + 4], place(1, lean * 1.7))],
        );
    }
    for (x, z, yaw, from) in [(78.0, -44.0, 0.25, 0), (62.0, 6.0, 1.2, 3)] {
        let pitch = BLOCK + 0.7;
        let mut members = Vec::new();
        for (row, count) in [(0, 3), (1, 2), (2, 1)] {
            for k in 0..count {
                let across = (k as f32 - (count - 1) as f32 / 2.0) * pitch;
                let turn = 0.06 * (members.len() as f32 - 2.0);
                let at = Vec3::new(across, row as f32 * BLOCK, 0.0);
                let toy = big[(from + members.len()) % big.len()];
                members.push((
                    toy,
                    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)),
                ));
            }
        }
        b.cluster("block_pyramid", Vec3::new(x, y, z), yaw, members);
    }
    for (i, (x, z, yaw)) in [
        (-92.0, -60.0, 0.4),
        (-86.0, -66.0, 1.0),
        (56.0, -32.0, -0.3),
        (52.0, -58.0, 0.7),
        (-97.0, 56.0, 0.2),
        (38.0, 38.0, -0.5),
        (112.0, 74.0, 0.9),
        (105.0, 80.0, 0.1),
        (212.0, 134.0, 0.5),
        (-206.0, -86.0, 0.3),
    ]
    .into_iter()
    .enumerate()
    {
        let toy = small[i % small.len()];
        b.cluster(
            "letter_block",
            Vec3::new(x, 0.6, z),
            yaw,
            vec![(toy, Transform::IDENTITY)],
        );
    }
}

/// Brick walls at the narrow places. Whoever is in a hurry drives through; they come back.
fn walls(b: &mut Builder) {
    let detail = b.kit.detail;
    for (i, (x, z, yaw, length, courses)) in [
        // West door of the closet.
        (71.0, 208.0, NORTH, 14, 3),
        // Behind the dresser, on the way to the east door.
        (214.0, 82.0, NORTH, 14, 3),
        // Under the desk.
        (80.0, -152.0, NORTH, 16, 3),
        // The middle of the bed's long side.
        (-133.0, -8.0, EAST, 14, 3),
        // Between the bookshelf and the winding track.
        (-99.0, -160.0, EAST, 10, 3),
    ]
    .into_iter()
    .enumerate()
    {
        let wall = bricks::brick_wall(length, courses, 60 + i as u32, detail);
        b.group("brick", wall, Vec3::new(x, 0.0, z), yaw);
    }
    let tower = bricks::brick_tower(6, 71, detail);
    b.group("brick", tower, Vec3::new(-20.0, 0.0, -143.0), 0.3);
}

/// Dominoes south of the rug, dice and a spinning top on it.
fn games_on_the_floor(b: &mut Builder) {
    let detail = b.kit.detail;
    let row = games::domino_row(14, 0.02, 9, detail);
    b.group("domino", row, Vec3::new(-4.0, 0.0, 110.0), EAST);
    for (i, (x, z, yaw)) in [(96.0, 62.0, 0.5), (101.0, 52.0, 1.3)]
        .into_iter()
        .enumerate()
    {
        let die = games::die(5.0, 5 + i as u32, detail);
        b.loose("die", die, Vec3::new(x, RUG.max.y, z), yaw);
    }
    let top = spinning::spinning_top(5.0, 0.0, 4, detail);
    b.loose("spinning_top", top, Vec3::new(20.0, RUG.max.y, 78.0), 0.0);
}

/// Glass marbles that roll down the winding track, one after the other, for ever.
fn runners(b: &mut Builder) {
    let detail = b.kit.detail;
    let road = helix::route();
    let start = road.at(road.length() - 3.0);
    for i in 0..RUNNERS {
        let marble = games::marble(MARBLE, 200 + i as u32, detail);
        let toy = b.toy("marble", marble);
        b.clusters.push(Cluster {
            name: "marble_run",
            at: start.pos,
            yaw: 0.0,
            members: vec![(toy, Transform::IDENTITY)],
            rolls: Some(Rolls {
                every: EVERY,
                phase: EVERY * i as f32 / RUNNERS as f32,
                push: -start.along * PUSH,
            }),
        });
    }
}

/// Dust bunnies and lost things in the dark. In the two corners the dust lies so thick that cars
/// slow down in it.
fn under_the_bed(b: &mut Builder) {
    let detail = b.kit.detail;
    for (name, x, z, half) in [
        ("thick_dust", -218.0, 94.0, Vec3::new(13.0, 4.0, 9.0)),
        ("thick_dust", -226.0, -34.0, Vec3::new(9.0, 4.0, 11.0)),
    ] {
        b.volumes.push(VolumeDef {
            name,
            transform: Transform::from_xyz(x, half.y, z),
            volume: Volume {
                half,
                effect: VolumeEffect::Drag { amount: DUST },
            },
        });
    }
    for (name, x, z, yaw) in [
        ("dust_bunny_l", -224.0, 92.0, 0.3),
        ("dust_bunny_m", -211.0, 97.0, 1.9),
        ("dust_bunny_m", -230.0, -30.0, 0.9),
        ("dust_bunny_s", -222.0, -38.0, 2.4),
        ("dust_bunny_l", -158.0, -78.0, 1.1),
        ("sock_ball", -212.0, 54.0, 0.6),
        ("sock_ball", -160.0, 102.0, 2.2),
    ] {
        let mass = soft::item(name).and_then(|i| i.mass).unwrap_or(1.0);
        let toy = Toy {
            piece: soft::piece(name, detail),
            hit_points: if name == "sock_ball" { 0.0 } else { 8.0 },
            ..Toy::new(PropKind::Cardboard, mass)
        };
        b.loose(name, toy, Vec3::new(x, 0.0, z), yaw);
    }
}

/// Pencils, crayons, balls, a can beside its puddle.
fn scattered(b: &mut Builder) {
    let detail = b.kit.detail;
    let (desk, top) = (DESK.max.y, DRESSER.max.y);
    for (i, (x, y, z, yaw)) in [
        (66.0, desk, -151.0, 1.3),
        (116.0, desk, -152.0, 1.8),
        (-14.0, 0.0, 118.0, 0.8),
        (152.0, 0.0, 92.0, 0.2),
        (56.0, 0.0, -128.0, 1.1),
        (229.0, top, 24.0, 0.3),
    ]
    .into_iter()
    .enumerate()
    {
        let pencil = stationery::pencil(19.0, 300 + i as u32, detail);
        b.loose("pencil", pencil, Vec3::new(x, y, z), yaw);
    }
    for (i, (x, z, yaw)) in [
        (-6.0, 128.0, 0.4),
        (2.0, 133.0, 1.5),
        (-22.0, 126.0, 2.3),
        (8.0, 124.0, 0.9),
    ]
    .into_iter()
    .enumerate()
    {
        let crayon = stationery::crayon(320 + i as u32, detail);
        b.loose("crayon", crayon, Vec3::new(x, 0.0, z), yaw);
    }
    for (i, (x, z)) in [
        (-28.0, -104.0),
        (-21.0, -108.0),
        (-24.0, -98.0),
        (206.0, -120.0),
        (-104.0, 132.0),
    ]
    .into_iter()
    .enumerate()
    {
        let marble = games::marble(1.5 + 0.35 * (i % 3) as f32, 220 + i as u32, detail);
        b.loose("marble", marble, Vec3::new(x, 0.0, z), 0.0);
    }
    b.loose(
        "play_ball",
        spinning::play_ball(8.0, 1, detail),
        Vec3::new(-44.0, 0.0, -112.0),
        0.0,
    );
    b.loose(
        "play_ball",
        spinning::play_ball(6.5, 2, detail),
        Vec3::new(203.0, 0.0, -92.0),
        0.0,
    );
    for (i, (x, z)) in [(-108.0, 112.0), (126.0, 118.0)].into_iter().enumerate() {
        let ball = spinning::bouncy_ball(2.6, 7 + i as u32, detail);
        b.loose("bouncy_ball", ball, Vec3::new(x, 0.0, z), 0.0);
    }
    let spill = Vec3::new(201.0, 0.0, 156.0);
    b.kit.place(
        toys::kitchen::puddle(15.0, 3, detail),
        Transform::from_translation(spill),
    );
    let can = kitchen::soda_can(2, detail);
    b.loose("soda_can", can, spill + Vec3::new(19.0, 0.0, 4.0), 1.1);
}
