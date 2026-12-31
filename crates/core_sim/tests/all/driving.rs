//! Window-less driving tests: every shell on every drivetrain it can carry.
//!
//! `cargo run -p core_sim --example driving_table` prints the numbers behind these checks.

use crate::track;

use bevy::prelude::*;
use core_sim::combat::{CRUSH_RATIO, FLAT_FROM};
use core_sim::prelude::*;
use track::measure::*;
use track::playground::{self, Dice};
use track::*;

fn class(build: &Loadout) -> VehicleClass {
    build.shell.class()
}

/// The slowest and the fastest, or whatever, of one class.
fn range<T>(
    builds: &[Loadout],
    of: VehicleClass,
    rows: &[T],
    value: impl Fn(&T) -> f32,
) -> [f32; 2] {
    builds
        .iter()
        .zip(rows)
        .filter(|(b, _)| class(b) == of && b.drivetrain == Loadout::stock(b.shell).drivetrain)
        .map(|(_, row)| value(row))
        .fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)])
}

#[test]
fn every_build_stands_still_at_rest_height() {
    let mut app = arena();
    let builds = builds();
    let cars = line_up(&mut app, &builds, 0.0);
    run(&mut app, 1.5);
    let from: Vec<Pose> = cars.iter().map(|id| pose(&app, *id)).collect();
    run(&mut app, 2.0);
    for ((build, id), from) in builds.iter().zip(&cars).zip(from) {
        let now = pose(&app, *id);
        let name = title(build);
        assert!(now.at.y.abs() < 0.12, "{name} rests at {}", now.at.y);
        assert!(now.up().y > 0.9995, "{name} leans: {}", now.up());
        assert!(now.at.distance(from.at) < 0.01, "{name} creeps");
        assert!(
            now.velocity.length() < 0.05 && now.spin.length() < 0.05,
            "{name} trembles"
        );
        assert_eq!(
            usize::from(now.state.grounded),
            build.shell.spec().wheels.len(),
            "{name}"
        );
    }
}

#[test]
fn classes_differ_in_speed_and_braking() {
    use VehicleClass::*;
    let builds = builds();
    let rows = sprint(&builds, GroundSurface::Hardwood, 9.0);
    for (build, row) in builds.iter().zip(&rows) {
        let name = title(build);
        let top = VehicleStats::from_loadout(build).top_speed;
        assert!(
            row.top > top * 0.95 && row.top < top * 1.03,
            "{name}: {} of {top}",
            row.top
        );
        assert!(
            row.to_90 > 0.5 && row.to_90 < 7.0,
            "{name}: {} s",
            row.to_90
        );
        // Units to the side after 700 to 900 units straight ahead.
        assert!(row.astray < 7.0, "{name} pulls to one side: {}", row.astray);
    }
    let speed = |c| range(&builds, c, &rows, |r| r.top);
    let time = |c| range(&builds, c, &rows, |r| r.to_90);
    let brake = |c| range(&builds, c, &rows, |r| r.brake);
    // The fast ones cross the room, 480 units, in eight or nine seconds.
    assert!(speed(Muscle)[0] > 54.0 && speed(Buggy)[0] > 45.0);
    assert!(speed(Tank)[1] < speed(Crawler)[0] && speed(Crawler)[1] < speed(Muscle)[0]);
    assert!(time(Buggy)[1] < time(Muscle)[0] && time(Muscle)[1] < time(BigRig)[0]);
    // A big rig cannot stop, a tank just does.
    assert!(
        brake(BigRig)[0] > 1.3 * brake(Muscle)[1],
        "{:?}",
        brake(BigRig)
    );
    assert!(brake(Tank)[1] < 0.6 * brake(Buggy)[0], "{:?}", brake(Tank));
}

#[test]
fn classes_differ_in_corners() {
    use VehicleClass::*;
    let builds = builds();
    let rows = circle(&builds, 0.6);
    for (build, row) in builds.iter().zip(&rows) {
        let name = title(build);
        assert!(row.radius > 4.0 && row.radius < 60.0, "{name}: {row:?}");
        assert!(row.lean < 12.0, "{name} leans too much: {row:?}");
        let top = VehicleStats::from_loadout(build).top_speed;
        assert!(row.speed > 0.4 * top, "{name} spins around: {row:?}");
    }
    // Tightness at the same speed: sideways pull, units/s².
    let pull = |c| range(&builds, c, &rows, |r| r.speed * r.speed / r.radius);
    assert!(pull(Buggy)[0] > pull(Muscle)[1] && pull(Muscle)[0] > pull(BigRig)[1]);
}

#[test]
fn a_muscle_car_drifts_and_a_tank_does_not() {
    use VehicleClass::*;
    let builds = builds();
    let rows = drift(&builds);
    for (build, row) in builds.iter().zip(&rows) {
        let name = title(build);
        assert!(row.after < 8.0, "{name} does not come back: {row:?}");
        // A rig needs longer to calm down.
        let calm = if class(build) == BigRig { 9.0 } else { 6.0 };
        if class(build) != Loader {
            assert!(row.wobble < calm, "{name} wobbles: {row:?}");
        }
    }
    let angle = |c| range(&builds, c, &rows, |r| r.angle);
    assert!(
        angle(Muscle)[0] > 30.0 && angle(Muscle)[1] < 60.0,
        "{:?}",
        angle(Muscle)
    );
    for other in [Buggy, Crawler, BigRig, Tank] {
        assert!(
            angle(other)[1] < 0.6 * angle(Muscle)[0],
            "{other:?}: {:?}",
            angle(other)
        );
    }
    assert!(angle(Tank)[1] < 6.0);
}

#[test]
fn everybody_gets_over_a_rug_and_crawlers_over_books() {
    let builds = builds();
    for (build, kept) in builds.iter().zip(step(&builds, 1.2, 0.6)) {
        assert!(
            kept.is_some_and(|k| k.kept > 0.75 && k.hop < 2.0),
            "{} on a rug: {kept:?}",
            title(build)
        );
    }
    let heavy: Vec<Loadout> = builds
        .into_iter()
        .filter(|b| matches!(class(b), VehicleClass::Crawler | VehicleClass::Tank))
        .collect();
    for (build, kept) in heavy.iter().zip(step(&heavy, 2.0, 0.6)) {
        assert!(
            kept.is_some_and(|k| k.kept > 0.7),
            "{} on a book: {kept:?}",
            title(build)
        );
    }
    let crawlers: Vec<Loadout> = heavy
        .into_iter()
        .filter(|b| class(b) == VehicleClass::Crawler)
        .collect();
    for (build, kept) in crawlers.iter().zip(step(&crawlers, 3.0, 0.7)) {
        assert!(
            kept.is_some_and(|k| k.kept > 0.5),
            "{} on two books: {kept:?}",
            title(build)
        );
    }
}

#[test]
fn everybody_climbs_a_ramp_and_comes_down_again() {
    let builds = builds();
    for (build, row) in builds.iter().zip(ramp(&builds)) {
        assert!(row.down && row.up > 0.3, "{}: {row:?}", title(build));
    }
}

#[test]
fn jumps_end_on_the_wheels() {
    let builds = builds();
    let rows = jump(&builds);
    for (build, row) in builds.iter().zip(&rows) {
        let name = title(build);
        assert!(row.landed && row.worst < 35.0, "{name}: {row:?}");
    }
    let far = |c| range(&builds, c, &rows, |r| r.length);
    assert!(
        far(VehicleClass::Buggy)[0] > 40.0,
        "{:?}",
        far(VehicleClass::Buggy)
    );
    assert!(far(VehicleClass::Buggy)[0] > 2.0 * far(VehicleClass::Tank)[1]);
}

/// The springs of a car in the air stretch a little, not to three times their length.
#[test]
fn wheels_in_the_air_hang_at_their_droop() {
    let builds = builds();
    let mut app = arena();
    let cars: Vec<Entity> = builds
        .iter()
        .enumerate()
        .map(|(i, build)| {
            let at = Vec3::new(lane(i, builds.len()), 12.0, 0.0);
            spawn_build(&mut app, i as u8, build.clone(), at, 0.0)
        })
        .collect();
    // They fall about 4.5 units in this time.
    run(&mut app, 0.4);
    for (build, id) in builds.iter().zip(&cars) {
        let name = title(build);
        let wheels = app.world().get::<Wheels>(*id).expect("a vehicle");
        for (now, wheel) in wheels.each.iter().zip(build.shell.spec().wheels) {
            assert!(!now.contact, "{name}");
            assert!(
                (now.compression + wheel.droop()).abs() < 1e-3,
                "{name}: {} instead of -{}",
                now.compression,
                wheel.droop()
            );
        }
    }
}

/// Half a unit of air on both sides is enough: nobody gets caught at a chair leg that he passes.
#[test]
fn everybody_fits_through_a_gap_that_looks_wide_enough() {
    let builds = builds();
    let covered = |posts: bool| -> Vec<f32> {
        let mut app = arena();
        let cars = line_up(&mut app, &builds, 0.0);
        for (n, build) in builds.iter().enumerate().filter(|_| posts) {
            let aside = build.shell.spec().size.x / 2.0 + 0.5 + 1.5;
            for side in [-aside, aside] {
                let at = Transform::from_xyz(lane(n, builds.len()) + side, 10.0, -45.0);
                let size = Vec3::new(3.0, 20.0, 3.0);
                block(&mut app, size, at, GroundSurface::Hardwood);
            }
        }
        for id in &cars {
            set(&mut app, *id, |i| i.throttle = 1.0);
        }
        run(&mut app, 3.0);
        cars.iter().map(|id| -pose(&app, *id).at.z).collect()
    };
    let (free, between) = (covered(false), covered(true));
    for ((build, free), between) in builds.iter().zip(free).zip(between) {
        assert!(
            free > 40.0 && between > 0.97 * free,
            "{}: {between} instead of {free}",
            title(build)
        );
    }
}

#[test]
fn nobody_slides_down_a_slope() {
    let builds = builds();
    for (build, crept) in builds.iter().zip(slope(&builds)) {
        assert!(
            crept.iter().all(|c| *c < 0.3),
            "{} crept {crept:?}",
            title(build)
        );
    }
}

#[test]
fn steering_right_turns_right_and_the_brake_reverses() {
    let mut app = arena();
    let builds = builds();
    let cars = line_up(&mut app, &builds, 0.0);
    for id in &cars {
        set(&mut app, *id, |i| {
            i.throttle = 0.6;
            i.steer = 1.0;
        });
    }
    run(&mut app, 0.9);
    for (build, id) in builds.iter().zip(&cars) {
        let ahead = pose(&app, *id).forward();
        assert!(ahead.x > 0.1, "{} faces {ahead}", title(build));
        set(&mut app, *id, |i| {
            i.throttle = -1.0;
            i.steer = 0.0;
        });
    }
    run(&mut app, 3.5);
    for (build, id) in builds.iter().zip(&cars) {
        let speed = pose(&app, *id).state.speed;
        assert!(speed < -10.0, "{} reverses at {speed}", title(build));
    }
}

/// Reverse is the way out of a corner, and nobody may starve on a rug.
#[test]
fn everybody_moves_both_ways_on_every_surface() {
    let builds = builds();
    for ground in GroundSurface::ALL {
        let rows = crawl(&builds, ground);
        for (build, [ahead, back]) in builds.iter().zip(rows) {
            // Glue holds, but not forever.
            let least = if ground == GroundSurface::Glue {
                6.0
            } else {
                10.0
            };
            assert!(
                ahead > least && back > least,
                "{} on {ground:?}: {ahead} and {back}",
                title(build)
            );
        }
    }
}

#[test]
fn a_tank_flattens_a_buggy_but_not_the_other_way_round() {
    let mut app = arena();
    let tank = spawn(&mut app, 0, Shell::Thimble, Vec3::new(0.0, 0.1, 30.0), 0.0);
    let buggy = spawn(
        &mut app,
        1,
        Shell::Dustmite,
        Vec3::new(0.0, 0.1, -10.0),
        0.0,
    );
    set(&mut app, tank, |i| i.throttle = 1.0);
    run(&mut app, 3.0);
    let share = |app: &App, id| app.world().get::<Health>(id).map_or(0.0, |h| h.share());
    println!("tank {} buggy {}", share(&app, tank), share(&app, buggy));
    assert!(share(&app, buggy) < 0.8);
    assert!(share(&app, tank) > 0.95);
}

/// Whether `under` is pressed flat and `over` heavy enough to roll over it.
fn flattens(app: &App, over: Entity, under: Entity) -> bool {
    let squash = app.world().get::<Status>(under).map_or(0.0, |s| s.squash);
    squash >= FLAT_FROM && stats(app, over).mass >= stats(app, under).mass * CRUSH_RATIO
}

/// Two bodies never share one place. Only a car that a much heavier one has pressed flat may lie
/// below it: that is what tanks are for.
#[test]
fn cars_that_crash_do_not_merge_or_fly_away() {
    let pairs = [
        (Shell::Nightshift, Shell::Nightshift),
        (Shell::Zipline, Shell::Longhaul),
        (Shell::Dustmite, Shell::Bulwark),
        (Shell::Skiff, Shell::Brickhouse),
        (Shell::BigGulch, Shell::Slabside),
    ];
    let mut app = arena();
    let cars: Vec<[Entity; 2]> = pairs
        .iter()
        .enumerate()
        .map(|(n, (a, b))| {
            let x = lane(n, pairs.len());
            let slot = n as u8 * 2;
            let a = spawn(&mut app, slot, *a, Vec3::new(x, 0.1, 70.0), 0.0);
            let b = spawn(
                &mut app,
                slot + 1,
                *b,
                Vec3::new(x, 0.1, -70.0),
                std::f32::consts::PI,
            );
            for id in [a, b] {
                make_unbreakable(&mut app, id);
                set(&mut app, id, |i| {
                    i.throttle = 1.0;
                    i.boost = true;
                });
            }
            [a, b]
        })
        .collect();
    let mut met = [false; 5];
    for tick in 0..360 {
        app.update();
        for (n, [a, b]) in cars.iter().enumerate() {
            let flat = flattens(&app, *a, *b) || flattens(&app, *b, *a);
            let [a, b] = [a, b].map(|id| pose(&app, *id));
            let name = format!("{:?} at tick {tick}", pairs[n]);
            // They start with a at the higher z and must never swap places through each other.
            let gap = a.at - b.at;
            met[n] |= gap.length() < 14.0;
            assert!(
                a.at.y < 30.0 && b.at.y < 30.0,
                "{name} flies: {} {}",
                a.at,
                b.at
            );
            assert!(flat || gap.length() > 1.6, "{name} merges: {gap}");
        }
    }
    assert!(met.iter().all(|m| *m), "{met:?}");
}

/// One minute in a messy room with somebody at the wheel who does not look.
#[test]
fn nobody_gets_lost_in_a_messy_room() {
    let builds: Vec<Loadout> = builds();
    // ROOMS=20 tries that many different rooms.
    let rooms = std::env::var("ROOMS").map_or(1, |n| n.parse().expect("a number"));
    let rounds = (0..rooms).flat_map(|room| builds.chunks(9).map(move |b| (room, b)));
    for (round, (room, builds)) in rounds.enumerate() {
        let mut dice = Dice(0x5eed + round as u32 * 7919);
        println!("room {room}");
        let mut app = arena();
        playground::build(&mut app, &mut dice);
        let cars: Vec<Entity> = builds
            .iter()
            .enumerate()
            .map(|(n, build)| {
                let at = Vec3::new(
                    (n % 3) as f32 * 40.0 - 40.0,
                    8.0,
                    (n / 3) as f32 * 40.0 - 40.0,
                );
                let id = spawn_build(&mut app, n as u8, build.clone(), at, dice.between(0.0, 6.0));
                make_unbreakable(&mut app, id);
                id
            })
            .collect();
        let mut lying = vec![0usize; cars.len()];
        let mut moved = vec![0.0f32; cars.len()];
        for tick in 0..3600 {
            for id in &cars {
                if dice.roll() < 0.016 {
                    let wish = playground::random_input(&mut dice);
                    set(&mut app, *id, |i| *i = wish);
                }
            }
            app.update();
            for (n, id) in cars.iter().enumerate() {
                let now = pose(&app, *id);
                let name = format!("{} at tick {tick}: {:?}", title(&builds[n]), now.at);
                assert!(now.at.is_finite() && now.velocity.is_finite(), "{name}");
                assert!(now.at.y > -1.5, "{name} sinks");
                // Whoever took off on purpose gets as far as the ceiling, nobody else gets up there.
                let highest = if now.state.leap.flying {
                    playground::CEILING
                } else {
                    90.0
                };
                assert!(now.at.y < highest, "{name} is in orbit");
                let wall = playground::HALF + 2.0;
                assert!(
                    now.at.x.abs() < wall && now.at.z.abs() < wall,
                    "{name} left the room"
                );
                moved[n] += now.velocity.length() * TICK;
                lying[n] = if now.up().y < 0.2 { lying[n] + 1 } else { 0 };
                assert!(
                    lying[n] < 360,
                    "{name} stays on its roof: {:?} {:?}",
                    now.up(),
                    now.state
                );
            }
        }
        for (n, build) in builds.iter().enumerate() {
            // Somebody who does not look may push against a wall for a while, but not all the time.
            assert!(moved[n] > 150.0, "{} got stuck: {}", title(build), moved[n]);
        }
    }
}

#[test]
fn the_same_inputs_give_the_same_drive() {
    let drive = || {
        let mut dice = Dice(4711);
        let mut app = arena();
        playground::build(&mut app, &mut dice);
        let cars: Vec<Entity> = [Shell::Nightshift, Shell::BigGulch, Shell::Skiff]
            .into_iter()
            .enumerate()
            .map(|(n, shell)| {
                spawn(
                    &mut app,
                    n as u8,
                    shell,
                    Vec3::new(n as f32 * 30.0, 6.0, 0.0),
                    0.0,
                )
            })
            .collect();
        for _ in 0..20 {
            for id in &cars {
                let wish = playground::random_input(&mut dice);
                set(&mut app, *id, |i| *i = wish);
            }
            run(&mut app, 0.25);
        }
        cars.iter()
            .map(|id| pose(&app, *id))
            .map(|p| (p.at, p.velocity))
            .collect::<Vec<_>>()
    };
    assert_eq!(drive(), drive());
}
