//! Nobody is shut in: from every spot that cars drive or fall to, they can drive or fall back to a road. A place
//! without such a way is a pocket. Whoever gets into one rocks to and fro in there until the match puts them back.
//!
//! No physics here, only the shape of the room, so all of it takes seconds. The car is only as long as it is wide.
//! So what is found is a pocket for certain, but a slot that a car could only leave nose first is not found. For
//! those cars are dropped in `drops`.

use arena_bedroom::level::{Level, world::StaticWorld};
use arena_bedroom::plan::{CLOSET, ROOM};
use asset_gen::prelude::Detail;
use bevy::prelude::*;
use core_sim::shells::Shell;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Distance between two spots.
const STEP: f32 = 1.0;
/// The highest level cars get to.
const HIGHEST: f32 = 125.0;
/// Highest step that a low car rolls over, and how far apart the ground is looked at. Together they are the steepest
/// slope as well.
const KERB: f32 = 0.32;
const PACE: f32 = 0.5;
/// Who drives over an edge comes to a stand at most this many spots further out.
const LEAP: i32 = 6;
/// Going down less than this is driving, not falling.
const DROP: f32 = 1.5;
/// Height above the ground at which things stand in the way of a car.
const BUMPER: f32 = 1.1;
/// Cars squeeze through where their sides touch a little.
const SQUEEZE: f32 = 0.2;
/// A spot this close to a node of the road map is on the road.
const ON_ROAD: f32 = 3.0;
/// Fewer spots than this are a dent in a cushion or a gap between bricks, not a place a car fits into.
const PLACE: usize = 12;
/// From this far away cars are thrown somewhere, if nothing is in between.
const THROWN: f32 = 45.0;

const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

type Column = (i32, i32);

fn column(p: Vec3) -> Column {
    let k = |v: f32, from: f32| ((v - from) / STEP).round() as i32;
    (k(p.x, ROOM.min.x), k(p.z, ROOM.min.z))
}

/// Everywhere a car of one size can stand.
struct Places<'a> {
    world: &'a StaticWorld,
    half: f32,
    height: f32,
    spots: Vec<Vec3>,
    columns: HashMap<Column, Vec<usize>>,
}

/// Does the same for every number on a few threads, results in order.
fn share<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 4).clamp(2, 8));
    std::thread::scope(|scope| {
        let work = &work;
        let parts: Vec<_> = (0..threads)
            .map(|t| {
                let part = count * t / threads..count * (t + 1) / threads;
                scope.spawn(move || part.map(work).collect::<Vec<_>>())
            })
            .collect();
        let done = parts
            .into_iter()
            .map(|p| p.join().expect("a thread panicked"));
        done.flatten().collect()
    })
}

impl<'a> Places<'a> {
    fn new(world: &'a StaticWorld, size: Vec3) -> Self {
        let mut places = Self {
            world,
            half: size.x / 2.0 - SQUEEZE,
            height: size.y,
            spots: Vec::new(),
            columns: HashMap::new(),
        };
        let last = column(Vec3::new(ROOM.max.x, 0.0, CLOSET.max.z));
        let wide = last.0 as usize + 1;
        let found = share(wide * (last.1 as usize + 1), |i| {
            let corner = ROOM.min.with_y(0.0);
            places.standing(corner + Vec3::new((i % wide) as f32, 0.0, (i / wide) as f32) * STEP)
        });
        for p in found.into_iter().flatten() {
            let id = places.spots.len();
            places.spots.push(p);
            places.columns.entry(column(p)).or_default().push(id);
        }
        places
    }

    /// All heights at which a car can stand at one point of the plan.
    fn standing(&self, at: Vec3) -> Vec<Vec3> {
        let ground = |from: f32| self.world.ground(at.x, at.z, from).map(|g| g.0);
        let mut out = Vec::new();
        let mut from = HIGHEST;
        while let Some(y) = ground(from).filter(|y| *y > -0.5) {
            let p = at.with_y(y);
            if y < from - 0.01 && self.fits(p) {
                out.push(p);
            }
            // Go on below this layer.
            from = y - 1.0;
            while from > 0.0 && ground(from).is_some_and(|y| y > from - 0.01) {
                from -= 1.0;
            }
        }
        out
    }

    fn fits(&self, p: Vec3) -> bool {
        let open = |from: f32, way: Vec3, far: f32| {
            let from = p + Vec3::Y * from;
            self.world.cast(from, way, far).is_none()
        };
        open(1.0, Vec3::Y, self.height - 1.0)
            && [BUMPER, self.height * 0.6, self.height - 0.2]
                .into_iter()
                .all(|h| {
                    (0..12).all(|i| {
                        let (sin, cos) = (i as f32 / 12.0 * TAU).sin_cos();
                        open(h, Vec3::new(cos, 0.0, sin), self.half)
                    })
                })
    }

    /// The spot that a car comes to when it sets out this way: the next one, or the first one below an edge.
    fn next(&self, from: usize, way: Column) -> Option<usize> {
        let start = self.spots[from];
        let side = Vec3::new(way.0 as f32, 0.0, way.1 as f32) * STEP;
        let paces = (side.length() / PACE).ceil();
        let pace = side / paces;
        let (mut p, mut fell) = (start, false);
        for _ in 0..LEAP {
            for _ in 0..paces as i32 {
                // Also stops at the walls of hollow things. A shoe looks like free ground from within.
                if self.world.cast(p + Vec3::Y, pace, pace.length()).is_some() {
                    return None;
                }
                p += pace;
                let (y, _) = self.world.ground(p.x, p.z, p.y + 1.0)?;
                if y > p.y + KERB {
                    return None;
                }
                fell |= y < p.y - KERB;
                p.y = y;
            }
            let here = self.columns.get(&column(p)).into_iter().flatten();
            let spot = here.copied().find(|i| (self.spots[*i].y - p.y).abs() < 0.2);
            if spot.is_some() || !fell {
                return spot.filter(|_| start.y - p.y < DROP || self.wide_enough(start, p));
            }
        }
        None
    }

    /// Whether a car fits through between what stands on both sides of an edge that it goes over.
    fn wide_enough(&self, from: Vec3, to: Vec3) -> bool {
        let to = to.with_y(from.y);
        let across = (to - from).cross(Vec3::Y).normalize_or(Vec3::X);
        (1..=4).all(|i| {
            let p = from.lerp(to, i as f32 / 4.0) + Vec3::Y * BUMPER;
            [across, -across]
                .into_iter()
                .all(|d| self.world.cast(p, d, self.half).is_none())
        })
    }
}

/// Everything that can be got to from the marked spots.
fn spread(mut marked: Vec<bool>, ways: &[Vec<usize>]) -> Vec<bool> {
    let mut queue: Vec<usize> = (0..marked.len()).filter(|i| marked[*i]).collect();
    while let Some(i) = queue.pop() {
        for to in &ways[i] {
            if !std::mem::replace(&mut marked[*to], true) {
                queue.push(*to);
            }
        }
    }
    marked
}

/// One line for every pocket that cars of this size drive or fall into. Those that they are only thrown into are
/// printed.
fn pockets(level: &Level, world: &StaticWorld, shell: Shell) -> Vec<String> {
    let spec = shell.spec();
    let places = Places::new(world, spec.size);
    let spots = &places.spots;
    let ways = share(spots.len(), |i| -> Vec<usize> {
        WAYS.iter().filter_map(|w| places.next(i, *w)).collect()
    });
    let mut back = vec![Vec::new(); spots.len()];
    for (from, to) in ways.iter().enumerate() {
        for to in to {
            back[*to].push(from);
        }
    }
    let nodes: Vec<Vec3> = level.info.nav.nodes.iter().map(|n| n.position).collect();
    let road: Vec<bool> = spots
        .iter()
        .map(|p| nodes.iter().any(|n| n.distance(*p) < ON_ROAD))
        .collect();
    let reached = spread(road.clone(), &ways);
    let mut done = spread(road, &back);
    println!(
        "{}: {} spots, {} reached",
        spec.name,
        spots.len(),
        reached.iter().filter(|r| **r).count()
    );
    let mut out = Vec::new();
    for first in 0..spots.len() {
        if std::mem::replace(&mut done[first], true) {
            continue;
        }
        let (mut pocket, mut queue) = (Vec::new(), vec![first]);
        while let Some(i) = queue.pop() {
            pocket.push(i);
            for j in ways[i].iter().chain(&back[i]) {
                if !std::mem::replace(&mut done[*j], true) {
                    queue.push(*j);
                }
            }
        }
        if pocket.len() < PLACE {
            continue;
        }
        let at = || pocket.iter().map(|i| spots[*i]);
        let line = format!(
            "{}: {} spots from {:.0} to {:.0}",
            spec.name,
            pocket.len(),
            at().fold(Vec3::MAX, Vec3::min),
            at().fold(Vec3::MIN, Vec3::max)
        );
        let seen = |p: Vec3| {
            let eye = p + Vec3::Y * 2.0;
            nodes.iter().any(|n| {
                let to = *n + Vec3::Y * 2.0 - eye;
                to.length() < THROWN && world.cast(eye, to, to.length() - 0.5).is_none()
            })
        };
        if pocket.iter().any(|i| reached[*i]) {
            out.push(line);
        } else if at().any(seen) {
            println!("  only through the air, {line}");
        }
    }
    out
}

/// The smallest car, the highest and the widest.
#[test]
fn nobody_is_shut_in() {
    let level = Level::build(Detail::SolidsOnly);
    let world = StaticWorld::new(&level.piece.solids);
    let found: Vec<String> = [Shell::Dustmite, Shell::Slabside, Shell::Bulwark]
        .into_iter()
        .flat_map(|shell| pockets(&level, &world, shell))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
