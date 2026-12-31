//! Cars stay on the ground. Whatever happens to them, nobody is thrown about like a toy: walls, other cars,
//! loose blocks, explosions, and bumps taken at full speed.

use crate::track;

use avian3d::prelude::Collider;
use bevy::prelude::*;
use core_sim::combat::Blast;
use core_sim::prelude::*;
use track::*;

/// The worst that happened to a car while somebody watched.
#[derive(Clone, Copy, Debug, Default)]
struct Worst {
    /// Highest it got, units.
    high: f32,
    /// Most it leaned, degrees.
    lean: f32,
    /// Fastest it turned, rad/s.
    spin: f32,
    /// Share of the time without a wheel on the ground.
    air: f32,
}

fn watch(app: &mut App, cars: &[Entity], seconds: f32) -> Vec<Worst> {
    let ticks = (seconds / TICK).round() as usize;
    let mut out = vec![Worst::default(); cars.len()];
    for _ in 0..ticks {
        app.update();
        for (id, row) in cars.iter().zip(&mut out) {
            let now = pose(app, *id);
            row.high = row.high.max(now.at.y);
            row.lean = row
                .lean
                .max(now.up().y.clamp(-1.0, 1.0).acos().to_degrees());
            row.spin = row.spin.max(now.spin.length());
            row.air += f32::from(u8::from(now.state.grounded == 0)) / ticks as f32;
        }
    }
    out
}

fn stock() -> Vec<Loadout> {
    Shell::ALL.into_iter().map(Loadout::stock).collect()
}

/// Full throttle for long enough to be fast.
fn off_they_go(app: &mut App, builds: &[Loadout]) -> Vec<Entity> {
    let cars = line_up(app, builds, 0.0);
    for id in &cars {
        make_unbreakable(app, *id);
        set(app, *id, |i| i.throttle = 1.0);
    }
    cars
}

/// A wall this long and this far ahead of every car, turned by this much.
fn walls(app: &mut App, count: usize, length: f32, ahead: f32, turn: f32) {
    for n in 0..count {
        block(
            app,
            Vec3::new(length, 20.0, 4.0),
            Transform::from_xyz(lane(n, count), 10.0, -ahead)
                .with_rotation(Quat::from_rotation_y(turn)),
            GroundSurface::Hardwood,
        );
    }
}

#[test]
fn a_wall_stops_a_car_and_does_not_throw_it_back() {
    let builds = stock();
    let mut app = arena();
    walls(&mut app, builds.len(), 80.0, 160.0, 0.0);
    let cars = off_they_go(&mut app, &builds);
    let mut back = vec![0.0f32; cars.len()];
    let mut worst = vec![Worst::default(); cars.len()];
    for _ in 0..90 {
        for (row, now) in worst.iter_mut().zip(watch(&mut app, &cars, 0.1)) {
            row.high = row.high.max(now.high);
            row.lean = row.lean.max(now.lean);
        }
        for (id, back) in cars.iter().zip(&mut back) {
            *back = back.max(pose(&app, *id).velocity.z);
        }
    }
    for ((build, id), (back, worst)) in builds.iter().zip(&cars).zip(back.iter().zip(&worst)) {
        let name = title(build);
        println!("{name}: back {back:.1} {worst:?}");
        assert!(pose(&app, *id).at.z < -140.0, "{name} never got there");
        assert!(*back < 5.0, "{name} bounces back at {back}");
        assert!(worst.high < 1.6 && worst.lean < 25.0, "{name}: {worst:?}");
    }
}

/// Cars that run into a wall which stands across their way, less this angle.
fn along_a_wall(turn: f32, seconds: f32) -> Vec<(String, f32, f32, Worst, Pose)> {
    let builds = stock();
    let mut app = arena();
    walls(&mut app, builds.len(), 60.0, 130.0, turn);
    let cars = off_they_go(&mut app, &builds);
    let mut fastest = vec![0.0f32; cars.len()];
    let mut slowest = vec![f32::MAX; cars.len()];
    let mut worst = vec![Worst::default(); cars.len()];
    for _ in 0..(seconds / TICK) as usize {
        for (row, now) in worst.iter_mut().zip(watch(&mut app, &cars, TICK)) {
            row.high = row.high.max(now.high);
            row.lean = row.lean.max(now.lean);
            row.spin = row.spin.max(now.spin);
        }
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            fastest[n] = fastest[n].max(now.planar_speed());
            if now.at.z < -100.0 {
                slowest[n] = slowest[n].min(now.planar_speed());
            }
        }
    }
    let rows = builds.iter().zip(&cars).enumerate();
    rows.map(|(n, (build, id))| {
        let end = pose(&app, *id);
        (title(build), fastest[n], slowest[n], worst[n], end)
    })
    .collect()
}

#[test]
fn whoever_runs_into_a_wall_comes_round_and_drives_on() {
    for (name, before, _, worst, now) in along_a_wall(0.35, 7.0) {
        println!("{name}: {:.0} of {before:.0} {worst:?}", now.planar_speed());
        assert!(worst.high < 1.2 && worst.lean < 22.0, "{name}: {worst:?}");
        assert!(now.up().y > 0.95, "{name} fell over");
        assert!(now.planar_speed() > before * 0.5, "{name} is stuck");
    }
}

#[test]
fn nobody_gets_stuck_with_the_nose_against_a_wall() {
    // Straight into it, and only the stick to get away.
    let builds = stock();
    let mut app = arena();
    walls(&mut app, builds.len(), 80.0, 60.0, 0.0);
    let cars = off_they_go(&mut app, &builds);
    run(&mut app, 4.0);
    for (n, id) in cars.iter().enumerate() {
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        set(&mut app, *id, |i| i.steer = side);
    }
    let mut free = vec![f32::MAX; cars.len()];
    for tick in 0..240 {
        app.update();
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            if now.planar_speed() > 12.0 && free[n] == f32::MAX {
                free[n] = tick as f32 * TICK;
            }
        }
    }
    for (build, free) in builds.iter().zip(&free) {
        println!("{}: away after {free:.1} s", title(build));
        assert!(*free < 2.6, "{} is stuck", title(build));
    }
}

#[test]
fn whoever_brushes_a_wall_hardly_loses_speed() {
    for (name, before, slowest, worst, now) in along_a_wall(1.25, 6.0) {
        println!("{name}: {before:.0} drops to {slowest:.0} {worst:?}");
        assert!(
            slowest > before * 0.75,
            "{name} drops to {slowest} from {before}"
        );
        assert!(worst.high < 0.6 && worst.lean < 15.0, "{name}: {worst:?}");
        assert!(now.up().y > 0.95, "{name} fell over");
    }
}

#[test]
fn loose_toys_get_out_of_the_way() {
    let builds = stock();
    let mut app = arena();
    for n in 0..builds.len() {
        // A row of alphabet blocks, as heavy as in the room.
        for i in 0..5 {
            let at = Vec3::new(lane(n, builds.len()) + 5.2 * (i as f32 - 2.0), 2.5, -170.0);
            prop(
                &mut app,
                (n * 5 + i) as u16,
                PropKind::LetterBlock,
                Collider::cuboid(5.0, 5.0, 5.0),
                9.4,
                Transform::from_translation(at),
            );
        }
    }
    let cars = off_they_go(&mut app, &builds);
    let mut before = vec![0.0f32; cars.len()];
    let mut slowest = vec![f32::MAX; cars.len()];
    let mut worst = vec![Worst::default(); cars.len()];
    for _ in 0..540 {
        for (row, now) in worst.iter_mut().zip(watch(&mut app, &cars, TICK)) {
            row.high = row.high.max(now.high);
            row.lean = row.lean.max(now.lean);
        }
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            if now.at.z > -160.0 {
                before[n] = now.planar_speed();
            } else if now.at.z > -230.0 {
                slowest[n] = slowest[n].min(now.planar_speed());
            }
        }
    }
    for (n, build) in builds.iter().enumerate() {
        let (name, kept) = (title(build), slowest[n] / before[n]);
        println!("{name}: keeps {:.0}% {:?}", kept * 100.0, worst[n]);
        assert!(kept > 0.4, "{name} keeps {kept} of its speed");
        assert!(
            worst[n].high < 3.5 && worst[n].lean < 35.0,
            "{name}: {:?}",
            worst[n]
        );
    }
}

#[test]
fn two_cars_that_meet_stay_on_their_wheels() {
    let mut app = arena();
    let pairs: Vec<(Shell, Shell, f32)> = [0.0, 0.8, 1.57]
        .into_iter()
        .flat_map(|turn| {
            [
                (Shell::Nightshift, Shell::Brickhouse, turn),
                (Shell::Dustmite, Shell::BigGulch, turn),
                (Shell::Zipline, Shell::Skiff, turn),
                (Shell::Forkful, Shell::Ridgeback, turn),
            ]
        })
        .collect();
    let mut cars = Vec::new();
    for (n, (a, b, turn)) in pairs.iter().enumerate() {
        let x = (n as f32 - 5.5) * 500.0;
        let slot = n as u8 * 2;
        let from = Quat::from_rotation_y(*turn) * Vec3::new(0.0, 0.1, -75.0);
        let yaw = turn + std::f32::consts::PI;
        cars.push(spawn(&mut app, slot, *a, Vec3::new(x, 0.1, 75.0), 0.0));
        cars.push(spawn(&mut app, slot + 1, *b, Vec3::X * x + from, yaw));
    }
    for id in &cars {
        make_unbreakable(&mut app, *id);
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    let worst = watch(&mut app, &cars, 5.0);
    for (n, pair) in worst.chunks(2).enumerate() {
        let name = format!("{:?}", pairs[n]);
        println!("{name}: {pair:?}");
        for row in pair {
            assert!(row.high < 4.0, "{name} flies: {row:?}");
            assert!(row.lean < 60.0, "{name} rolls over: {row:?}");
        }
    }
}

#[test]
fn a_blast_shoves_a_car_and_no_more() {
    let builds = stock();
    let mut app = arena();
    let cars = off_they_go(&mut app, &builds);
    run(&mut app, 2.0);
    let before: Vec<Pose> = cars.iter().map(|id| pose(&app, *id)).collect();
    for now in &before {
        let at = now.at + now.rotation * Vec3::new(3.5, 0.5, -1.0);
        app.world_mut().write_message(Blast {
            point: at,
            radius: 14.0,
            damage: 40.0,
            source: DamageSource::Primary(PrimaryWeapon::Mortar),
            from: None,
            kick: 1.0,
            ignite: false,
            direct: None,
        });
    }
    let worst = watch(&mut app, &cars, 1.5);
    for ((build, id), (before, worst)) in builds.iter().zip(&cars).zip(before.iter().zip(&worst)) {
        let (name, now) = (title(build), pose(&app, *id));
        let kept = now.planar_speed() / before.planar_speed();
        println!("{name}: keeps {:.0}% {worst:?}", kept * 100.0);
        assert!(worst.high < 1.2 && worst.lean < 20.0, "{name}: {worst:?}");
        assert!(kept > 0.7, "{name} keeps {kept} of its speed");
    }
}

#[test]
fn bumps_do_not_make_cars_hop() {
    let builds = stock();
    let mut app = arena();
    for n in 0..builds.len() {
        for i in 0..8 {
            block(
                &mut app,
                Vec3::new(40.0, 1.0, 6.0),
                Transform::from_xyz(lane(n, builds.len()), 0.5, -120.0 - 30.0 * i as f32),
                GroundSurface::Paper,
            );
        }
    }
    let cars = off_they_go(&mut app, &builds);
    run(&mut app, 2.0);
    let worst = watch(&mut app, &cars, 5.0);
    for ((build, id), worst) in builds.iter().zip(&cars).zip(&worst) {
        let (name, now) = (title(build), pose(&app, *id));
        println!("{name}: {worst:?} at {:.0}", now.at.z);
        // Eight boards in a row, each as high as a wheel, and nobody is stopped by one.
        assert!(
            now.planar_speed() > 20.0,
            "{name} is down to {}",
            now.planar_speed()
        );
        assert!(
            worst.high < 2.6 && worst.lean < 20.0 && worst.air < 0.4,
            "{name}: {worst:?}"
        );
    }
}

#[test]
fn what_has_no_steering_wheels_turns_on_the_spot() {
    let builds: Vec<_> = stock()
        .into_iter()
        .filter(|b| b.shell.spec().drive != DriveKind::Wheeled)
        .collect();
    assert!(builds.len() >= 4);
    let mut app = arena();
    let cars = line_up(&mut app, &builds, 0.0);
    for id in &cars {
        set(&mut app, *id, |i| i.steer = 1.0);
    }
    watch(&mut app, &cars, 1.0);
    for (build, id) in builds.iter().zip(&cars) {
        let now = pose(&app, *id);
        let promised = stats(&app, *id).steer;
        let turns = now.spin.y.abs();
        assert!(
            (turns / promised - 1.0).abs() < 0.12,
            "{:?} turns with {turns:.2} instead of {promised:.2} rad/s",
            build.shell
        );
        assert!(now.velocity.length() < 1.0, "{:?} wanders off", build.shell);
    }
}
