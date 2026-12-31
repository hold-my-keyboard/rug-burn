//! A simple follower drives every link of the road map with every class that may use it.

use crate::common;

use arena_bedroom::level::Level;
use asset_gen::prelude::Detail;
use bevy::prelude::*;
use common::{Crowd, side_by_side, wanted_shells};
use core_sim::nav::{LinkKind, NavLink};
use core_sim::shells::Shell;

/// Cars that try at the same time.
const CROWD: usize = 700;

struct Run {
    link: NavLink,
    id: Entity,
    from: Vec3,
    goal: Vec3,
    arrive: f32,
    ticks: u32,
    limit: u32,
    /// Whoever fails tries once more, from a standstill.
    second: bool,
}

/// Drives these links with one shell and returns how many it may use and what went wrong, one line per link.
fn drive_all(level: &Level, links: &[NavLink], shell: Shell) -> (usize, Vec<String>) {
    let spec = shell.spec();
    let nav = &level.info.nav;
    let only = std::env::var("GAME_LINK").ok();
    let mut waiting: Vec<(NavLink, bool)> = links
        .iter()
        .filter(|l| l.passable(spec.class, spec.size.x))
        .filter(|l| {
            let name = |id: u16| level.node_names[id as usize].as_str();
            only.as_ref()
                .is_none_or(|o| *o == format!("{} {}", name(l.from), name(l.to)))
        })
        .map(|l| (*l, false))
        .collect();
    let total = waiting.len();
    let mut crowd = Crowd::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut bad = Vec::new();
    while !waiting.is_empty() || !runs.is_empty() {
        while runs.len() < CROWD
            && let Some((link, second)) = waiting.pop()
        {
            let (a, b) = (nav.node(link.from), nav.node(link.to));
            let way = b.position - a.position;
            let speed = match link.kind {
                LinkKind::Jump { min_speed } => min_speed + 2.0,
                LinkKind::Boost => 20.0,
                LinkKind::Drop => 8.0,
                LinkKind::Drive | LinkKind::Ramp if second => 0.0,
                LinkKind::Drive | LinkKind::Ramp => 4.0,
            };
            // Falling and flying cars start level, the others on the slope.
            let ahead = match link.kind {
                LinkKind::Drop | LinkKind::Jump { .. } => way.with_y(0.0),
                _ => way,
            };
            let (arrive, slowest) = match link.kind {
                LinkKind::Jump { .. } | LinkKind::Drop => (11.0, 12.0),
                LinkKind::Boost => (6.0, 12.0),
                LinkKind::Drive | LinkKind::Ramp => (4.0, 6.0),
            };
            runs.push(Run {
                link,
                id: crowd.spawn(shell, a.position, ahead, speed),
                from: a.position,
                goal: b.position,
                arrive,
                ticks: 0,
                limit: ((way.length() / slowest + 3.0) * 60.0) as u32,
                second,
            });
        }
        runs.retain_mut(|run| {
            let car = crowd.state(run.id);
            let left = (run.goal - car.at).with_y(0.0).length();
            if only.is_some() && run.ticks.is_multiple_of(10) {
                println!(
                    "{:3} at {:.1} up {:.2} v {:.1} left {left:.1}",
                    run.ticks, car.at, car.up.y, car.velocity
                );
            }
            let there = left < run.arrive && (car.at.y - run.goal.y).abs() < 2.5 && car.up.y > 0.6;
            if there {
                crowd.park(run.id);
                return false;
            }
            run.ticks += 1;
            if run.ticks > run.limit && !run.second {
                waiting.push((run.link, true));
                crowd.park(run.id);
                return false;
            }
            if run.ticks > run.limit {
                let name = |id: u16| level.node_names[id as usize].clone();
                bad.push(format!(
                    "{} {:?} {} -> {} ({:.0} -> {:.0}): ends at {:.1}, {left:.1} short, up {:.2}, {:.1} units/s",
                    spec.name,
                    run.link.kind,
                    name(run.link.from),
                    name(run.link.to),
                    run.from,
                    run.goal,
                    car.at,
                    car.up.y,
                    car.velocity.length(),
                ));
                crowd.park(run.id);
                return false;
            }
            let (steer, angle) = car.towards(run.goal);
            let cap = match run.link.kind {
                LinkKind::Jump { .. } | LinkKind::Boost => 200.0,
                _ => (10.0 + left).min(45.0),
            };
            let missing = cap - car.speed();
            crowd.drive(run.id, |i| {
                i.steer = steer;
                i.throttle = if missing > 0.0 { 1.0 } else { (missing * 0.1).max(-1.0) };
                if angle.abs() > 1.0 {
                    i.throttle = i.throttle.min(0.5);
                }
            });
            true
        });
        crowd.app.update();
    }
    (total, bad)
}

#[test]
fn every_way_can_be_driven() {
    let level = Level::build(Detail::SolidsOnly);
    let shells = wanted_shells();
    let found = side_by_side(&shells, &level.info.nav.links, |links, shell| {
        drive_all(&level, links, shell)
    });
    for shell in &shells {
        let parts = found.iter().filter(|f| f.0 == *shell).map(|f| &f.1);
        let (count, failed) =
            parts.fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1.len()));
        println!("{shell:?}: {failed} of {count} links fail");
    }
    let total: usize = found.iter().map(|f| f.1.0).sum();
    let bad: Vec<String> = found.into_iter().flat_map(|f| f.1.1).collect();
    println!("{} of {total} runs fail", bad.len());
    for line in &bad {
        println!("  {line}");
    }
    assert!(
        bad.is_empty(),
        "{} of {total} ways cannot be driven",
        bad.len()
    );
}
