//! How a person with a keyboard gets on with every car:
//! `cargo run --release -p core_sim --example hands_table [name filter]`
//!
//! Bots steer sixty times a second and by any amount. This driver sees everything a fifth of a second late,
//! decides ten times a second, has keys that are down or up, and never lets go of the gas. Like somebody who
//! has played for a while they know how late they are and tap a key for small corrections. What this one
//! cannot do, nobody has fun with.

#[path = "../tests/all/track/mod.rs"]
mod track;

use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::VecDeque;
use track::*;

/// Ticks between something happening and the hands doing something about it.
const LATE: usize = 13;
/// Ticks between two decisions.
const GLANCE: usize = 6;
/// Looks this many seconds ahead, and at least this far.
const AHEAD: f32 = 0.7;
const AHEAD_LEAST: f32 = 14.0;
/// Nobody corrects less than this, radians.
const GOOD_ENOUGH: f32 = 0.045;
/// How far ahead a person feels the car turning, seconds: as long as it takes until a key does something.
const FEEL: f32 = 0.30;
/// How fast they expect a car to turn while a key is down, rad/s, and the shortest tap in ticks.
const EXPECT: f32 = 1.5;
const TAP: usize = 3;

/// The size of the rails of the stunt track.
const RAIL: Vec2 = Vec2::new(1.0, 2.0);

/// The tracks and the help this person gets.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// Half the width between the rails.
    half: f32,
    /// Strength of the steering help.
    help: f32,
}

/// Narrow tracks without any help, as they were in the first version of the game, and what the game has now.
const BARE: Way = Way {
    half: 5.0,
    help: 0.0,
};
const HELPED: Way = Way {
    half: 6.0,
    help: 1.0,
};

/// Where the person wants to drive: points one unit apart.
struct Line(Vec<Vec3>);

impl Line {
    fn nearest(&self, at: Vec3) -> usize {
        let far = |p: &Vec3| p.with_y(0.0).distance_squared(at.with_y(0.0));
        let best = self.0.iter().enumerate();
        best.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map_or(0, |(i, _)| i)
    }

    fn way(&self, index: usize) -> Vec3 {
        let last = self.0.len() - 1;
        let (a, b) = (index.min(last - 1), (index + 1).min(last));
        (self.0[b] - self.0[a]).normalize_or(Vec3::NEG_Z)
    }

    /// How far to the right of the line this is.
    fn aside(&self, at: Vec3) -> f32 {
        let index = self.nearest(at);
        let right = self.way(index).cross(Vec3::Y);
        (at - self.0[index]).dot(right)
    }

    /// A stretch of it the way the game knows its tracks.
    fn lane(&self, from: usize, to: usize, way: Way) -> Vec<Lane> {
        vec![Lane {
            name: "Test",
            points: self.0[from..=to].iter().step_by(3).copied().collect(),
            half: way.half,
        }]
    }

    /// A point on it, further along. Beyond the end it goes straight on.
    fn ahead(&self, at: Vec3, distance: f32) -> Vec3 {
        let index = self.nearest(at) + distance as usize;
        let last = self.0.len() - 1;
        let over = index.saturating_sub(last) as f32;
        self.0[index.min(last)] + self.way(last) * over
    }
}

#[derive(Default)]
struct Hands {
    seen: VecDeque<Pose>,
    key: f32,
    /// Ticks until the key comes up, and until the next decision.
    hold: usize,
    wait: usize,
    help: LaneHelp,
}

impl Hands {
    /// What arrives at the car: the key and the help with the lane.
    fn stick(&mut self, now: Pose, line: &Line, lanes: &[Lane], way: Way) -> f32 {
        let key = self.steer(now, line);
        let going = Going {
            at: now.at,
            forward: now.forward(),
            velocity: now.velocity,
        };
        self.help.steer(lanes, &going, key, way.help, TICK)
    }

    /// The key that is down: -1 left, 0 none, 1 right.
    fn steer(&mut self, now: Pose, line: &Line) -> f32 {
        self.seen.push_back(now);
        if self.seen.len() <= LATE {
            return 0.0;
        }
        let Some(then) = self.seen.pop_front() else {
            return 0.0;
        };
        if self.wait > 0 {
            self.wait -= 1;
            self.hold = self.hold.saturating_sub(1);
            return if self.hold > 0 { self.key } else { 0.0 };
        }
        self.wait = GLANCE - 1;
        let look = (then.planar_speed() * AHEAD).max(AHEAD_LEAST);
        let to = (line.ahead(then.at, look) - then.at).with_y(0.0);
        let nose = then.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
        // Positive: the line lies to the right.
        let off = -nose.cross(to.normalize_or(nose)).y.clamp(-1.0, 1.0).asin();
        let off = off + then.spin.y * FEEL;
        if off.abs() < GOOD_ENOUGH {
            self.hold = 0;
            return 0.0;
        }
        self.key = off.signum();
        self.hold = ((off.abs() / EXPECT / TICK) as usize).clamp(TAP, GLANCE);
        self.key
    }
}

/// How far the outermost corner of the car is from the line.
fn reach(line: &Line, now: &Pose, size: Vec3) -> f32 {
    let half = size / 2.0;
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .map(|(x, z)| {
            let corner = now.at + now.rotation * Vec3::new(x * half.x, 0.0, z * half.z);
            line.aside(corner).abs()
        })
        .fold(0.0, f32::max)
}

fn size(build: &Loadout) -> Vec3 {
    build.shell.spec().size
}

/// Rails on both sides of a stretch of the line.
fn rails(app: &mut App, line: &Line, [from, to, step]: [usize; 3], way: Way) {
    let width = way.half;
    let mut at = from;
    while at + step <= to {
        let (a, b) = (line.0[at], line.0[at + step]);
        let ahead = (b - a).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y);
        for side in [-1.0, 1.0] {
            let middle = (a + b) / 2.0 + right * side * (width + RAIL.x / 2.0);
            block(
                app,
                Vec3::new(RAIL.x, RAIL.y, a.distance(b) + 0.4),
                Transform::from_translation(middle.with_y(RAIL.y / 2.0)).looking_to(ahead, Vec3::Y),
                GroundSurface::PlasticTrack,
            );
        }
        at += step;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    clean: u32,
    scraped: u32,
    missed: u32,
}

/// Comes from the side, at full throttle, and wants to get into a lane with rails 130 units ahead.
fn enter(builds: &[Loadout], way: Way) -> Vec<Entry> {
    let mut out = vec![Entry::default(); builds.len()];
    let starts = [
        (-32.0, 0.0),
        (-20.0, 0.15),
        (-12.0, -0.2),
        (-6.0, 0.25),
        (6.0, -0.25),
        (12.0, 0.2),
        (20.0, -0.15),
        (32.0, 0.0),
    ];
    for (aside, yaw) in starts {
        let mut app = arena();
        let lines: Vec<Line> = (0..builds.len())
            .map(|n| {
                let x = lane(n, builds.len());
                Line((0..420).map(|i| Vec3::new(x, 0.0, -(i as f32))).collect())
            })
            .collect();
        for line in &lines {
            rails(&mut app, line, [130, 280, 50], way);
        }
        let lanes: Vec<Vec<Lane>> = lines.iter().map(|l| l.lane(130, 280, way)).collect();
        let cars: Vec<Entity> = builds
            .iter()
            .enumerate()
            .map(|(n, build)| {
                let at = Vec3::new(lane(n, builds.len()) + aside, 0.15, 0.0);
                spawn_build(&mut app, n as u8, build.clone(), at, yaw)
            })
            .collect();
        run(&mut app, 0.5);
        let mut hands: Vec<Hands> = builds.iter().map(|_| Hands::default()).collect();
        let mut touched = vec![false; builds.len()];
        let mut inside = vec![false; builds.len()];
        let mut through = vec![false; builds.len()];
        for _ in 0..900 {
            for (n, id) in cars.iter().enumerate() {
                let now = pose(&app, *id);
                let (line, along) = (&lines[n], -now.at.z);
                if (132.0..278.0).contains(&along) && !through[n] {
                    let out = reach(line, &now, size(&builds[n]));
                    inside[n] |= line.aside(now.at).abs() < way.half;
                    touched[n] |= out > way.half - 0.12;
                }
                through[n] |= along >= 278.0 && inside[n];
                let key = hands[n].stick(now, line, &lanes[n], way);
                set(&mut app, *id, |i| {
                    i.throttle = if along > 330.0 { 0.0 } else { 1.0 };
                    i.steer = key;
                });
            }
            app.update();
        }
        for n in 0..builds.len() {
            match (through[n], touched[n]) {
                (true, false) => out[n].clean += 1,
                (true, true) => out[n].scraped += 1,
                _ => out[n].missed += 1,
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
struct Bend {
    /// Share of the time in the bends spent against a rail.
    rubbing: f32,
    /// Speed kept on the way, as a share of the top speed.
    pace: f32,
    through: bool,
}

/// Two quarter turns, right and left, between rails, flat out.
fn bends(builds: &[Loadout], radius: f32, way: Way) -> Vec<Bend> {
    let mut app = arena();
    let lines: Vec<Line> = (0..builds.len())
        .map(|n| {
            let mut points = Vec::new();
            let (mut at, mut yaw) = (Vec3::new(lane(n, builds.len()), 0.0, 0.0), 0.0f32);
            let quarter = (radius * std::f32::consts::FRAC_PI_2) as usize;
            let turns = [(120, 0.0), (quarter, -1.0), (30, 0.0), (quarter, 1.0)];
            for (length, side) in turns.into_iter().chain([(160, 0.0)]) {
                for _ in 0..length {
                    points.push(at);
                    yaw += side / radius;
                    at += Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
                }
            }
            Line(points)
        })
        .collect();
    let end = lines[0].0.len() - 150;
    for line in &lines {
        rails(&mut app, line, [100, end, 6], way);
    }
    let lanes: Vec<Vec<Lane>> = lines.iter().map(|l| l.lane(100, end, way)).collect();
    let cars = line_up(&mut app, builds, 0.0);
    let mut hands: Vec<Hands> = builds.iter().map(|_| Hands::default()).collect();
    let mut out = vec![Bend::default(); builds.len()];
    let mut ticks = vec![0.0f32; builds.len()];
    for _ in 0..1200 {
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            let line = &lines[n];
            let along = line.nearest(now.at);
            if (110..end).contains(&along) && !out[n].through {
                ticks[n] += 1.0;
                out[n].pace += now.planar_speed() / stats(&app, *id).top_speed;
                if reach(line, &now, size(&builds[n])) > way.half - 0.12 {
                    out[n].rubbing += 1.0;
                }
            }
            out[n].through |= along >= end;
            let key = hands[n].stick(now, line, &lanes[n], way);
            let gas = if along >= end { 0.0 } else { 1.0 };
            set(&mut app, *id, |i| {
                i.throttle = gas;
                i.steer = key;
            });
        }
        app.update();
    }
    for (row, ticks) in out.iter_mut().zip(ticks) {
        row.rubbing /= ticks.max(1.0);
        row.pace /= ticks.max(1.0);
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
struct Shaken {
    /// Share of the time without a wheel on the ground.
    air: f32,
    /// How hard the driver is thrown up and down, in g of a real car of that size.
    jolt: f32,
    /// How fast the body pitches and rolls, degrees per second.
    tumble: f32,
    seconds: f32,
}

/// Flat out over a floor with books and boards lying about, 0.8 to 2.4 units high.
fn clutter(builds: &[Loadout]) -> Vec<Shaken> {
    let mut app = arena();
    let mut dice = playground::Dice(77);
    let things: Vec<(f32, f32, f32, f32)> = (0..26)
        .map(|i| {
            let z = -60.0 - i as f32 * 24.0 + dice.between(-5.0, 5.0);
            let high = dice.between(0.8, 2.4);
            (dice.between(-3.0, 3.0), high, z, dice.between(-0.5, 0.5))
        })
        .collect();
    for n in 0..builds.len() {
        for &(x, high, z, turn) in &things {
            let at = Vec3::new(lane(n, builds.len()) + x, high / 2.0, z);
            block(
                &mut app,
                Vec3::new(20.0, high, 9.0),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)),
                GroundSurface::Paper,
            );
        }
    }
    let lines: Vec<Line> = (0..builds.len())
        .map(|n| {
            let x = lane(n, builds.len());
            Line((0..720).map(|i| Vec3::new(x, 0.0, -(i as f32))).collect())
        })
        .collect();
    let cars = line_up(&mut app, builds, 0.0);
    let mut hands: Vec<Hands> = builds.iter().map(|_| Hands::default()).collect();
    let mut out = vec![Shaken::default(); builds.len()];
    let mut last: Vec<Vec3> = vec![Vec3::ZERO; builds.len()];
    for _ in 0..1500 {
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            let along = -now.at.z;
            if (50.0..690.0).contains(&along) {
                let row = &mut out[n];
                row.seconds += TICK;
                row.air += if now.state.grounded == 0 { TICK } else { 0.0 };
                // A real car of this size falls with 15.3 units/s².
                row.jolt += ((now.velocity.y - last[n].y) / TICK / 15.3).powi(2) * TICK;
                let spin = now.rotation.inverse() * now.spin;
                row.tumble += spin.with_y(0.0).length_squared() * TICK;
            }
            last[n] = now.velocity;
            let key = hands[n].steer(now, &lines[n]);
            set(&mut app, *id, |i| {
                i.throttle = if along > 690.0 { 0.0 } else { 1.0 };
                i.steer = key;
            });
        }
        app.update();
    }
    for row in &mut out {
        let time = row.seconds.max(TICK);
        row.air /= time;
        row.jolt = (row.jolt / time).sqrt();
        row.tumble = (row.tumble / time).sqrt().to_degrees();
    }
    out
}

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default().to_lowercase();
    let builds: Vec<Loadout> = Shell::ALL
        .into_iter()
        .map(Loadout::stock)
        .filter(|b| title(b).to_lowercase().contains(&filter))
        .collect();
    let rough = std::thread::scope(|scope| {
        let rough = scope.spawn(|| clutter(&builds));
        for (name, way) in [("narrow, no help", BARE), ("as in the game", HELPED)] {
            table(name, &builds, way);
        }
        rough.join().expect("a run that ends")
    });
    println!("\nflat out over a floor full of books");
    let mut mean = [0.0f32; 3];
    for (build, r) in builds.iter().zip(&rough) {
        println!(
            "{:<18} | {:>3.0}% in the air, jolts {:>4.1} g, tumbles {:>3.0} deg/s, {:.1} s",
            title(build),
            r.air * 100.0,
            r.jolt,
            r.tumble,
            r.seconds,
        );
        for (mean, value) in mean.iter_mut().zip([r.air, r.jolt, r.tumble]) {
            *mean += value / builds.len() as f32;
        }
    }
    println!(
        "all: air {:.0}%, jolts {:.1} g, tumbles {:.0} deg/s",
        mean[0] * 100.0,
        mean[1],
        mean[2],
    );
}

fn table(name: &str, builds: &[Loadout], way: Way) {
    let (entries, wide, tight) = std::thread::scope(|scope| {
        let entries = scope.spawn(|| enter(builds, way));
        let wide = scope.spawn(|| bends(builds, 60.0, way));
        let tight = scope.spawn(|| bends(builds, 36.0, way));
        let done = "a run that ends";
        (
            entries.join().expect(done),
            wide.join().expect(done),
            tight.join().expect(done),
        )
    });
    println!(
        "\n{:<18} | {:<28} | {:<28} | {:<28}",
        name, "into a lane, 8 tries", "bend of radius 60", "bend of radius 36"
    );
    let bend = |b: &Bend| {
        format!(
            "{:>3.0}% rubbing, pace {:>3.0}%{}",
            b.rubbing * 100.0,
            b.pace * 100.0,
            if b.through { "" } else { " STUCK" }
        )
    };
    let mut sum = [0u32; 3];
    let mut mean = [0.0f32; 4];
    for (n, build) in builds.iter().enumerate() {
        let e = entries[n];
        println!(
            "{:<18} | {} clean {} scraped {} missed | {:<28} | {:<28}",
            title(build),
            e.clean,
            e.scraped,
            e.missed,
            bend(&wide[n]),
            bend(&tight[n]),
        );
        for (sum, value) in sum.iter_mut().zip([e.clean, e.scraped, e.missed]) {
            *sum += value;
        }
        let row = [
            wide[n].rubbing,
            tight[n].rubbing,
            wide[n].pace,
            tight[n].pace,
        ];
        for (mean, value) in mean.iter_mut().zip(row) {
            *mean += value * 100.0 / builds.len() as f32;
        }
    }
    println!(
        "all: lane {} clean {} scraped {} missed | rubbing {:.0}% and {:.0}% | pace {:.0}% and {:.0}%",
        sum[0], sum[1], sum[2], mean[0], mean[1], mean[2], mean[3],
    );
}
