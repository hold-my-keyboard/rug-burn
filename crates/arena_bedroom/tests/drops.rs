//! Cars fall on every spot of the room they could get to: they land on their wheels, stay in the
//! room and drive away again. Where they cannot, the room has a trap.

mod common;

use arena_bedroom::level::{Level, world::StaticWorld};
use arena_bedroom::plan::ROOM;
use asset_gen::prelude::Detail;
use bevy::prelude::*;
use common::{Car, Crowd};
use core_sim::shells::Shell;

/// Distance between two spots.
const GRID: f32 = 9.0;
/// Cars that try at the same time.
const CROWD: usize = 900;
/// Free height a spot needs, and the highest level cars get to.
const HEADROOM: f32 = 5.6;
const HIGHEST: f32 = 125.0;
/// Nobody falls straight down: speed over the ground, units/s. Without it cars balance on the collar of a
/// post, where none would ever come to rest.
const FALLING: f32 = 5.0;
/// Ticks to come to rest, and for each attempt to drive away.
const SETTLE: u32 = 80;
const ATTEMPT: u32 = 120;
/// Who gets this far has got away.
const AWAY: f32 = 8.0;
/// Share of spots that may be bad: a car wedged against a table leg the first time. The goal is 0.004;
/// what is above it is a known fault, see TODO.md. This number may only go down.
const TOLERATED: f32 = 0.005;

/// Spots on every level that a car on the road map can see.
fn spots(level: &Level, world: &StaticWorld) -> Vec<Vec3> {
    let nodes = &level.info.nav.nodes;
    let mut out = Vec::new();
    let steps = |lo: f32, hi: f32| ((hi - lo) / GRID) as i32;
    for ix in 0..=steps(ROOM.min.x + 4.0, ROOM.max.x - 4.0) {
        for iz in 0..=steps(ROOM.min.z + 4.0, 266.0) {
            let x = ROOM.min.x + 4.0 + ix as f32 * GRID;
            let z = ROOM.min.z + 4.0 + iz as f32 * GRID;
            let mut from = HIGHEST;
            while let Some((y, _)) = world.ground(x, z, from) {
                if y < -0.5 {
                    break;
                }
                let p = Vec3::new(x, y, z);
                let eye = p + Vec3::Y * 2.0;
                let roomy = y < from - 0.01 && world.cast(eye, Vec3::Y, HEADROOM - 2.0).is_none();
                let seen = |n: &Vec3| {
                    let to = *n + Vec3::Y * 2.0 - eye;
                    to.length() < 45.0 && world.cast(eye, to, to.length() - 0.5).is_none()
                };
                if roomy && nodes.iter().any(|n| seen(&n.position)) {
                    out.push(p);
                }
                // Go on below this layer.
                from = y - 1.0;
                while from > 0.0 && world.ground(x, z, from).is_some_and(|g| g.0 > from - 0.01) {
                    from -= 1.0;
                }
            }
        }
    }
    out
}

struct Trial {
    id: Entity,
    spot: Vec3,
    rest: Option<Car>,
    ticks: u32,
}

/// Drops one shell on all spots. One line for every spot that is a trap.
fn drop_all(spots: &[Vec3], shell: Shell) -> Vec<String> {
    let name = shell.spec().name;
    let mut crowd = Crowd::new();
    let mut waiting = spots.to_vec();
    let mut trials: Vec<Trial> = Vec::new();
    let mut bad = Vec::new();
    while !waiting.is_empty() || !trials.is_empty() {
        while trials.len() < CROWD
            && let Some(spot) = waiting.pop()
        {
            // Headings all around, never the same for neighbours, and the same again when something changes
            // elsewhere in the room.
            let cell = (spot / GRID).round();
            let yaw = (cell.x * 7.0 + cell.z * 13.0 + cell.y * 29.0) * 2.399;
            let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            trials.push(Trial {
                id: crowd.spawn(shell, spot + Vec3::Y * 0.8, ahead, FALLING),
                spot,
                rest: None,
                ticks: 0,
            });
        }
        trials.retain_mut(|t| {
            t.ticks += 1;
            let car = crowd.state(t.id);
            if t.ticks < SETTLE {
                return true;
            }
            let from = *t.rest.get_or_insert(car);
            let outside = car.at.y < -3.0 || !car.at.is_finite();
            if car.at.distance(from.at) > AWAY && !outside {
                crowd.park(t.id);
                return false;
            }
            // Forward, backward, then both again with the wheels turned.
            let attempt = (t.ticks - SETTLE) / ATTEMPT;
            if attempt >= 4 || outside {
                let how = if outside {
                    "falls out of the room"
                } else if car.up.y < 0.4 {
                    "lies on its side or roof"
                } else {
                    "is stuck"
                };
                bad.push(format!(
                    "{name} dropped at ({:.0}, {:.1}, {:.0}) {how} at {:.1}, up {:.2}",
                    t.spot.x, t.spot.y, t.spot.z, car.at, car.up.y
                ));
                crowd.park(t.id);
                return false;
            }
            crowd.drive(t.id, |i| {
                i.throttle = if attempt.is_multiple_of(2) { 1.0 } else { -1.0 };
                i.steer = [0.0, 0.0, 1.0, -1.0][attempt as usize];
            });
            true
        });
        crowd.app.update();
    }
    bad
}

#[test]
fn no_place_is_a_trap() {
    let level = Level::build(Detail::SolidsOnly);
    let world = StaticWorld::new(&level.piece.solids);
    let spots = spots(&level, &world);
    let wanted = std::env::var("GAME_SHELLS").unwrap_or("dustmite,nightshift,longhaul".into());
    let (mut total, mut bad) = (0, Vec::new());
    for shell in Shell::ALL {
        let slug = shell.spec().name.to_lowercase().replace(' ', "_");
        if wanted != "all" && !wanted.split(',').any(|w| w == slug) {
            continue;
        }
        let start = std::time::Instant::now();
        let mut failed = drop_all(&spots, shell);
        println!(
            "{slug}: {} of {} spots are traps, {:.0} s",
            failed.len(),
            spots.len(),
            start.elapsed().as_secs_f32()
        );
        total += spots.len();
        bad.append(&mut failed);
    }
    for line in &bad {
        println!("  {line}");
    }
    assert!(total > 2000, "only {total} spots");
    let share = bad.len() as f32 / total as f32;
    assert!(
        share <= TOLERATED,
        "{} of {total} spots are traps",
        bad.len()
    );
}
