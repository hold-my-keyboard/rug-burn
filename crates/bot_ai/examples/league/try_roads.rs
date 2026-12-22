//! Sends every shell over every road of the arena and lists the ones that do not work.

use avian3d::prelude::*;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bot_ai::Brain;
use bot_ai::roads::{Mobility, RoadMap, is_special};
use core_sim::layers::{Layer, debris_layers};
use core_sim::prelude::*;
use std::collections::BTreeMap;

/// Seconds a road may take beyond three times its estimate.
const PATIENCE: f32 = 6.0;

/// One road for one car, with the way to get onto it.
#[derive(Clone, Debug)]
struct Trial {
    road: u32,
    roads: Vec<u32>,
    limit: f32,
}

#[derive(Default)]
struct Outcome {
    tries: u32,
    done: u32,
    failed: Vec<String>,
}

struct Tester {
    trials: Vec<Trial>,
    current: usize,
    clock: f32,
    started: bool,
}

/// The straightest way onto a road, so cars arrive the way they would in a match.
fn approach(map: &RoadMap, road: u32, mobility: &Mobility) -> Vec<u32> {
    let this = &map.roads[road as usize];
    let along = (map.node(this.to).position - map.node(this.from).position).normalize_or_zero();
    let before = map
        .arriving(this.from)
        .filter(|before| {
            let other = &map.roads[*before];
            !is_special(other.kind) && other.from != this.to && mobility.seconds(other).is_some()
        })
        .map(|before| {
            let other = &map.roads[before];
            let way = map.node(other.to).position - map.node(other.from).position;
            (before, way.normalize_or_zero().dot(along))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    match before {
        Some((before, straight)) if straight > 0.25 => vec![before as u32, road],
        _ => vec![road],
    }
}

/// The worst that happens to the ground on the straight line between two places: the highest step
/// in driving direction, and the deepest hole.
#[derive(Clone, Copy, Debug, Default)]
struct Bumps {
    step: f32,
    step_at: Vec3,
    hole: f32,
    hole_at: Vec3,
}

impl Bumps {
    /// Only what a small car would notice.
    fn describe(&self) -> String {
        let mut text = String::new();
        if self.step > 0.7 {
            text += &format!(" STEP {:.1} at ({:.1})", self.step, self.step_at);
        }
        if self.hole > 2.5 {
            text += &format!(" HOLE {:.1} at ({:.1})", self.hole, self.hole_at);
        }
        text
    }
}

/// Feels the ground along a road, a little left and right of the middle too.
fn bumps(space: &SpatialQuery, from: Vec3, to: Vec3) -> Bumps {
    /// Distance between two samples.
    const PITCH: f32 = 0.4;
    /// How far above and below the line the ground is looked for.
    const ABOVE: f32 = 5.0;
    const BELOW: f32 = 12.0;
    let mut worst = Bumps::default();
    let flat = (to - from).with_y(0.0);
    let right = flat.normalize_or(Vec3::NEG_Z).cross(Vec3::Y);
    let count = (flat.length() / PITCH) as usize;
    let filter = SpatialQueryFilter::from_mask(Layer::World);
    for aside in [-1.6, 0.0, 1.6] {
        let mut before: Option<f32> = None;
        for i in 0..=count {
            let on_line = from.lerp(to, i as f32 / count.max(1) as f32) + right * aside;
            let above = on_line + Vec3::Y * ABOVE;
            let ground = space
                .cast_ray(above, Dir3::NEG_Y, ABOVE + BELOW, true, &filter)
                .map_or(on_line.y - BELOW, |hit| above.y - hit.distance);
            let depth = on_line.y - ground;
            if depth > worst.hole {
                (worst.hole, worst.hole_at) = (depth, on_line.with_y(ground));
            }
            if let Some(before) = before
                && ground - before > worst.step
            {
                (worst.step, worst.step_at) = (ground - before, on_line.with_y(ground));
            }
            before = Some(ground);
        }
    }
    worst
}

/// The ground along every road of the arena.
fn feel(app: &mut App) -> Vec<Bumps> {
    let mut state = SystemState::<(SpatialQuery, Res<RoadMap>)>::new(app.world_mut());
    let Ok((space, map)) = state.get(app.world()) else {
        return Vec::new();
    };
    let place = |id: NodeId| map.node(id).position;
    map.roads
        .iter()
        .map(|road| bumps(&space, place(road.from), place(road.to)))
        .collect()
}

/// Lists every step and hole on the roads without driving there.
pub fn list_bumps(app: &mut App) {
    let felt = feel(app);
    let map = app.world().resource::<RoadMap>();
    let mut count = 0;
    for (road, bumps) in map.roads.iter().zip(&felt) {
        let text = bumps.describe();
        if is_special(road.kind) || text.is_empty() {
            continue;
        }
        count += 1;
        println!(
            "{:?} {} ({:.0}) to {} ({:.0}):{text}",
            road.kind,
            road.from,
            map.node(road.from).position,
            road.to,
            map.node(road.to).position,
        );
    }
    println!("{count} of {} roads have a step or a hole", map.roads.len());
}

/// The attitude of a car on the way from one place to the next, slope included.
fn attitude(from: Vec3, to: Vec3) -> Quat {
    let way = to - from;
    let flat = way.with_y(0.0).length().max(0.1);
    // Jumps and drops start level.
    let slope = (way.y / flat).atan();
    let slope = if slope.abs() > 0.6 { 0.0 } else { slope };
    Quat::from_euler(EulerRot::YXZ, (-way.x).atan2(-way.z), slope, 0.0)
}

/// Which trials to run.
#[derive(Clone, Copy, Debug, Default)]
pub struct Choice {
    /// Plain roads too.
    pub all: bool,
    /// Only the road from this node to that one, and print how it is driven.
    pub only: Option<(NodeId, NodeId)>,
}

/// Runs all trials in one app with one car of every shell.
pub fn run(app: &mut App, choice: Choice) {
    let mut testers: BTreeMap<u8, Tester> = BTreeMap::new();
    let mut outcomes: BTreeMap<u32, Outcome> = BTreeMap::new();
    let world = app.world_mut();
    // This is about roads: nobody gets in anybody's way.
    let mut bodies = world.query_filtered::<Entity, With<Vehicle>>();
    let bodies: Vec<Entity> = bodies.iter(world).collect();
    for body in bodies {
        world.entity_mut(body).insert((Ghost, debris_layers()));
    }
    let mut cars = world.query::<(&Vehicle, &Loadout, &VehicleStats)>();
    let map = world.resource::<RoadMap>();
    for (index, (vehicle, loadout, stats)) in cars.iter(world).enumerate() {
        let mobility = Mobility::of(vehicle.shell, loadout.drivetrain, stats);
        let mut trials: Vec<Trial> = (0..map.roads.len() as u32)
            .filter(|road| {
                let road = &map.roads[*road as usize];
                match choice.only {
                    Some((from, to)) => road.from == from && road.to == to,
                    None => choice.all || !matches!(road.kind, LinkKind::Drive),
                }
            })
            .filter_map(|road| {
                let seconds = mobility.seconds(&map.roads[road as usize])?;
                let roads = approach(map, road, &mobility);
                let before: f32 = roads
                    .iter()
                    .filter(|r| **r != road)
                    .filter_map(|r| mobility.seconds(&map.roads[*r as usize]))
                    .sum();
                Some(Trial {
                    road,
                    roads,
                    limit: (seconds + before) * 3.0 + PATIENCE,
                })
            })
            .collect();
        // Everybody starts somewhere else, so they stay out of each other's way.
        let count = trials.len().max(1);
        trials.rotate_left(index * count / 12 % count);
        testers.insert(
            vehicle.slot.0,
            Tester {
                trials,
                current: 0,
                clock: 0.0,
                started: false,
            },
        );
    }

    let mut cars = app.world_mut().query::<(
        &Vehicle,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
        &DriveInput,
        &VehicleState,
    )>();
    let mut brains = app.world_mut().query::<(&Combatant, &mut Brain)>();
    while testers.values().any(|t| t.current < t.trials.len()) {
        app.update();
        let world = app.world_mut();
        world.resource_scope(|world, map: Mut<RoadMap>| {
            let mut orders: Vec<(u8, Vec<u32>)> = Vec::new();
            for (vehicle, mut at, mut turn, mut velocity, mut spin, input, motion) in
                cars.iter_mut(world)
            {
                let Some(tester) = testers.get_mut(&vehicle.slot.0) else {
                    continue;
                };
                let Some(trial) = tester.trials.get(tester.current) else {
                    continue;
                };
                if !tester.started {
                    let first = &map.roads[trial.roads[0] as usize];
                    let (from, to) = (map.node(first.from).position, map.node(first.to).position);
                    at.0 = from + Vec3::Y * 0.9;
                    turn.0 = attitude(from, to);
                    velocity.0 = Vec3::ZERO;
                    spin.0 = Vec3::ZERO;
                    tester.started = true;
                    tester.clock = 0.0;
                    orders.push((vehicle.slot.0, trial.roads.clone()));
                    continue;
                }
                tester.clock += TICK;
                if choice.only.is_some()
                    && ((tester.clock * TICK_HZ as f32) as u32).is_multiple_of(12)
                {
                    println!(
                        "{:<10} {:4.1} s {:6.1} speed {:5.1} gas {:4.1} steer {:4.1}{}{} wheels {} \
                         up {:4.2} boost {:3.0}%",
                        vehicle.spec().name,
                        tester.clock,
                        at.0,
                        motion.speed,
                        input.throttle,
                        input.steer,
                        if input.boost { " BOOST" } else { "" },
                        if input.handbrake { " HAND" } else { "" },
                        motion.grounded,
                        (turn.0 * Vec3::Y).y,
                        motion.boost * 100.0,
                    );
                }
                let end = map.node(map.roads[trial.road as usize].to);
                let offset = end.position - at.0;
                let there = offset.y.abs() < 5.0 && offset.with_y(0.0).length() < end.radius + 3.0;
                let late = tester.clock > trial.limit;
                if !there && !late {
                    continue;
                }
                let outcome = outcomes.entry(trial.road).or_default();
                outcome.tries += 1;
                if there {
                    outcome.done += 1;
                } else {
                    outcome
                        .failed
                        .push(format!("{} ({:.0})", vehicle.spec().name, at.0));
                }
                tester.current += 1;
                tester.started = false;
            }
            for (seat, mut brain) in brains.iter_mut(world) {
                if let Some((_, roads)) = orders.iter().find(|(slot, _)| *slot == seat.slot.0) {
                    brain.send(roads.clone());
                }
            }
        });
    }

    let felt = feel(app);
    let map = app.world().resource::<RoadMap>();
    let mut kinds: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (road, outcome) in &outcomes {
        let kind = match map.roads[*road as usize].kind {
            LinkKind::Jump { .. } => "Jump".to_owned(),
            kind => format!("{kind:?}"),
        };
        let entry = kinds.entry(kind).or_default();
        entry.0 += outcome.tries;
        entry.1 += outcome.done;
    }
    for (kind, (tries, done)) in &kinds {
        println!("{kind:<6} {done} of {tries} arrived");
    }
    let mut bad: Vec<_> = outcomes
        .iter()
        .filter(|(_, o)| !o.failed.is_empty())
        .collect();
    bad.sort_by(|a, b| {
        let share = |o: &Outcome| o.done as f32 / o.tries.max(1) as f32;
        share(a.1).total_cmp(&share(b.1)).then(a.0.cmp(b.0))
    });
    for (road, outcome) in bad {
        let way = &map.roads[*road as usize];
        let (from, to) = (map.node(way.from), map.node(way.to));
        println!(
            "{:2} of {:2} fail: {:?} node {} ({:.0}) to {} ({:.0}) width {:.0} run-up {:.0}{}: {}",
            outcome.failed.len(),
            outcome.tries,
            way.kind,
            way.from,
            from.position,
            way.to,
            to.position,
            way.width,
            way.run_up,
            felt.get(*road as usize)
                .map_or(String::new(), Bumps::describe),
            outcome.failed.join(", ")
        );
    }
}
