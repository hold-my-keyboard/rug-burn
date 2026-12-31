//! What the room and other drivers do to a car: loops, slopes, oil, glue, short circuits, popped
//! tyres, wind, and toys that roll away under the wheels.

use crate::track;

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::arena::{Volume, VolumeEffect};
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use std::f32::consts::TAU;
use track::*;

fn stock() -> Vec<Loadout> {
    Shell::ALL.into_iter().map(Loadout::stock).collect()
}

fn afflict(app: &mut App, id: Entity, change: impl Fn(&mut Status)) {
    change(&mut app.world_mut().get_mut::<Status>(id).expect("a vehicle"));
}

/// Keeps a car on a line along `-Z` at `x`.
fn straight(now: &Pose, x: f32) -> f32 {
    ((now.at.x - x) * -0.06 + now.forward().x * -1.6).clamp(-1.0, 1.0)
}

const LOOP_RADIUS: f32 = 14.0;
/// A loop comes down beside the place where it started.
const LOOP_SHIFT: f32 = 13.0;

/// A loop of stunt track. Its first piece lies at `at`, driving direction `-Z`.
fn stunt_loop(app: &mut App, at: Vec3) {
    const PIECES: usize = 48;
    let length = TAU * LOOP_RADIUS / PIECES as f32 * 1.12;
    for n in 0..PIECES {
        let share = (n as f32 + 0.5) / PIECES as f32;
        let angle = share * TAU;
        let turn = Quat::from_rotation_x(angle);
        let middle = at
            + Vec3::new(LOOP_SHIFT * share, LOOP_RADIUS, 0.0)
            + turn * Vec3::NEG_Y * (LOOP_RADIUS + 0.3);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(12.0, 0.6, length),
            Transform::from_translation(middle).with_rotation(turn),
            GroundSurface::PlasticTrack,
            world_layers(),
        ));
    }
}

#[test]
fn fast_cars_drive_through_a_loop() {
    let cars = [
        Shell::Dustmite,
        Shell::Zipline,
        Shell::Brickhouse,
        Shell::Nightshift,
    ];
    let mut app = arena();
    let ids: Vec<Entity> = cars
        .iter()
        .enumerate()
        .map(|(n, shell)| {
            let x = lane(n, cars.len());
            stunt_loop(&mut app, Vec3::new(x, 0.0, -170.0));
            spawn(&mut app, n as u8, *shell, Vec3::new(x, 0.1, 30.0), 0.0)
        })
        .collect();
    let mut highest = [0.0f32; 4];
    let mut upside_down = [false; 4];
    for _ in 0..420 {
        for (n, id) in ids.iter().enumerate() {
            let now = pose(&app, *id);
            highest[n] = highest[n].max(now.at.y);
            upside_down[n] |= now.up().y < -0.9 && now.state.grounded >= 2;
            // Where the middle of the track is at this height.
            let x = lane(n, cars.len());
            let around = Vec2::new(LOOP_RADIUS - now.at.y, -170.0 - now.at.z);
            let angle = ops_angle(around);
            let on_loop = now.at.y > 0.4 && (now.at.z + 170.0).abs() < LOOP_RADIUS + 2.0;
            let target = if on_loop {
                x + LOOP_SHIFT * angle / TAU
            } else if now.at.z < -170.0 {
                x + LOOP_SHIFT
            } else {
                x
            };
            let steer = ((now.at.x - target) * -0.09
                + (now.forward().x - 0.14 * f32::from(on_loop)) * -1.6)
                .clamp(-1.0, 1.0);
            set(&mut app, *id, |i| {
                i.throttle = 1.0;
                i.boost = on_loop;
                i.steer = steer;
            });
        }
        app.update();
    }
    for (n, id) in ids.iter().enumerate() {
        let now = pose(&app, *id);
        println!(
            "{:?}: top {:.1}, ends at {:.1}",
            cars[n], highest[n], now.at
        );
        assert!(upside_down[n], "{:?} never was on the ceiling", cars[n]);
        assert!(
            highest[n] > 25.0,
            "{:?} only got to {}",
            cars[n],
            highest[n]
        );
        assert!(
            now.at.z < -210.0 && now.up().y > 0.95,
            "{:?} did not come out: {}",
            cars[n],
            now.at
        );
    }
}

fn ops_angle(around: Vec2) -> f32 {
    // Angle since the bottom of the loop, 0..TAU.
    around.y.atan2(around.x).rem_euclid(TAU)
}

/// Rails are there to hold a car: the help that takes a corner over a book must not take it over a
/// rail. Crawlers are left out, their wheels are higher than a straight rail.
#[test]
fn nobody_is_lifted_over_the_rail_of_a_track() {
    /// From the middle of the lane to the rail, and how high a straight one is.
    const ASIDE: f32 = 6.0;
    const HIGH: f32 = 2.0;
    let cars: Vec<Loadout> = builds()
        .into_iter()
        .filter(|b| b.shell.class() != VehicleClass::Crawler)
        .collect();
    let mut app = arena();
    let ids: Vec<Entity> = cars
        .iter()
        .enumerate()
        .map(|(n, build)| {
            let x = lane(n, cars.len());
            let rail = Transform::from_xyz(x + ASIDE + 0.5, HIGH / 2.0, -130.0);
            let size = Vec3::new(1.0, HIGH, 320.0);
            block(&mut app, size, rail, GroundSurface::PlasticTrack);
            // A little to the right, into the rail.
            spawn_build(
                &mut app,
                n as u8,
                build.clone(),
                Vec3::new(x, 0.1, 10.0),
                -0.25,
            )
        })
        .collect();
    for id in &ids {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    for _ in 0..150 {
        app.update();
        for (n, (build, id)) in cars.iter().zip(&ids).enumerate() {
            let at = pose(&app, *id).at;
            let aside = at.x - lane(n, cars.len());
            assert!(
                aside < ASIDE && at.y < 1.5,
                "{} climbs the rail: {aside} to the side, {} up",
                title(build),
                at.y
            );
        }
    }
}

/// A tank that hangs over an edge with one track cannot drive away, its belly lies on the edge. The
/// flip key throws it back onto its road.
#[test]
fn the_flip_key_brings_a_hanging_tank_back_to_its_road() {
    let all = Shell::Thimble.spec().wheels.len() as u8;
    let mut app = arena();
    let road = Transform::from_xyz(0.0, 1.5, 0.0);
    let size = Vec3::new(9.0, 3.0, 60.0);
    block(&mut app, size, road, GroundSurface::Hardwood);
    let tank = spawn(&mut app, 0, Shell::Thimble, Vec3::new(3.2, 3.1, 0.0), 0.0);
    run(&mut app, 1.5);
    let hanging = pose(&app, tank);
    assert!(
        hanging.state.grounded < all && hanging.at.y > 2.0,
        "one track in the air: {hanging:?}"
    );
    set(&mut app, tank, |i| i.flip = true);
    run(&mut app, 0.1);
    set(&mut app, tank, |i| i.flip = false);
    run(&mut app, 2.5);
    let back = pose(&app, tank);
    assert_eq!(back.state.grounded, all, "{back:?}");
    assert!(back.at.y > 2.85 && back.up().y > 0.99, "{back:?}");
}

#[test]
fn everybody_starts_on_a_25_degree_ramp() {
    let builds = builds();
    for (build, speed) in builds.iter().zip(measure::hill(&builds)) {
        assert!(speed > 10.0, "{} climbs at {speed}", title(build));
    }
}

/// The brushless motor is the first to move, and nitro goes furthest while it burns. The tow motor's
/// strength is tested in `vehicle::engine`.
#[test]
fn every_power_core_has_its_day() {
    let cars: Vec<Loadout> = stock()
        .into_iter()
        .flat_map(|build| {
            PowerCore::ALL.map(|core| Loadout {
                core,
                ..build.clone()
            })
        })
        .collect();
    let rows = measure::dash(&cars);
    for (cars, rows) in cars.chunks(3).zip(rows.chunks(3)) {
        // Brushless, twin motor, nitro.
        let (first, boosted) = ([0, 1, 2].map(|i| rows[i][0]), [0, 1, 2].map(|i| rows[i][1]));
        let name = title(&cars[0]);
        println!("{name:<18} 30 units in {first:.2?} s, boost {boosted:.0?}");
        assert!(first[0] < first[1] && first[0] < first[2], "{name}");
        assert!(boosted[2] > boosted[0] && boosted[2] > boosted[1], "{name}");
    }
}

/// Speed, and degrees of slide at worst, one second into a bend with something wrong with the car.
fn bend(change: impl Fn(&mut Status)) -> Vec<[f32; 2]> {
    let builds = stock();
    let mut app = arena();
    let ids = line_up(&mut app, &builds, 0.0);
    for id in &ids {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    run(&mut app, 3.0);
    let mut out = vec![[0.0f32; 2]; ids.len()];
    for id in &ids {
        set(&mut app, *id, |i| {
            i.throttle = 0.7;
            i.steer = 0.6;
        });
    }
    for _ in 0..60 {
        for (id, row) in ids.iter().zip(&mut out) {
            afflict(&mut app, *id, &change);
            let now = pose(&app, *id);
            row[1] = row[1].max(now.state.drift.abs().to_degrees());
        }
        app.update();
    }
    for (id, row) in ids.iter().zip(&mut out) {
        row[0] = pose(&app, *id).planar_speed();
    }
    out
}

#[test]
fn oil_spins_glue_holds_and_a_short_circuit_stops_the_motor() {
    let builds = stock();
    let dry = bend(|_| {});
    let oil = bend(|s| s.oiled = 1.0);
    let glue = bend(|s| s.glued = 1.0);
    let emp = bend(|s| s.emp = 1.0);
    for (n, build) in builds.iter().enumerate() {
        let name = title(build);
        println!(
            "{name:<18} dry {:.0?} oil {:.0?} glue {:.0?} emp {:.0?}",
            dry[n], oil[n], glue[n], emp[n]
        );
        let wheeled = build.shell.spec().drive == DriveKind::Wheeled;
        if wheeled {
            assert!(
                oil[n][1] > dry[n][1] + 5.0,
                "{name} does not notice the oil: {:?} {:?}",
                oil[n],
                dry[n]
            );
        }
        if build.shell != Shell::Skiff {
            assert!(
                glue[n][0] < 0.75 * dry[n][0],
                "{name} in glue: {:?}",
                glue[n]
            );
        }
        assert!(emp[n][0] < dry[n][0], "{name} without power: {:?}", emp[n]);
    }
}

/// Squashing presses the picture and the crash box of a car flat. The car itself stays on its wheels:
/// a flat car that sank as well would vanish in the floor.
#[test]
fn a_popped_tyre_pulls_and_a_squashed_car_stays_on_the_floor() {
    let builds: Vec<Loadout> = stock()
        .into_iter()
        .filter(|b| b.shell.spec().drive == DriveKind::Wheeled)
        .collect();
    let mut app = arena();
    let ids = line_up(&mut app, &builds, 0.0);
    let before: Vec<f32> = ids.iter().map(|id| pose(&app, *id).at.y).collect();
    for id in &ids {
        // The left front wheel.
        afflict(&mut app, *id, |s| s.popped = 1);
        set(&mut app, *id, |i| i.throttle = 0.8);
    }
    run(&mut app, 2.5);
    for (n, (build, id)) in builds.iter().zip(&ids).enumerate() {
        let now = pose(&app, *id);
        let pulled = lane(n, builds.len()) - now.at.x;
        println!("{:<18} pulled {pulled:.1} to the left", title(build));
        assert!(pulled > 1.0 && pulled < 90.0, "{}: {pulled}", title(build));
        assert!(
            now.up().y > 0.97 && now.state.speed > 15.0,
            "{}",
            title(build)
        );
        afflict(&mut app, *id, |s| s.popped = 0);
        set(&mut app, *id, |i| i.throttle = 0.0);
    }
    run(&mut app, 4.0);
    for squash in [0.5, 1.0] {
        for _ in 0..40 {
            for id in &ids {
                afflict(&mut app, *id, |s| s.squash = squash);
            }
            app.update();
        }
        for ((build, id), before) in builds.iter().zip(&ids).zip(&before) {
            let sag = before - pose(&app, *id).at.y;
            assert!(
                sag.abs() < 0.08,
                "{} sinks by {sag} when squashed by {squash}",
                title(build)
            );
        }
    }
}

#[test]
fn wind_carries_light_cars_and_leaves_heavy_ones() {
    let builds = stock();
    // Units covered in 2 s with a little throttle, with the wind from behind.
    let covered = |strength: f32| -> Vec<f32> {
        let mut app = arena();
        let ids = line_up(&mut app, &builds, 0.0);
        app.world_mut().spawn((
            Volume {
                half: Vec3::new(8000.0, 20.0, 400.0),
                effect: VolumeEffect::Wind {
                    strength,
                    sway: 0.0,
                    period: 1.0,
                },
            },
            Transform::default(),
        ));
        let from: Vec<Vec3> = ids.iter().map(|id| pose(&app, *id).at).collect();
        for id in &ids {
            set(&mut app, *id, |i| i.throttle = 0.3);
        }
        run(&mut app, 2.0);
        assert!(ids.iter().all(|id| pose(&app, *id).at.y < 12.0));
        ids.iter()
            .zip(from)
            .map(|(id, from)| from.z - pose(&app, *id).at.z)
            .collect()
    };
    let (calm, windy) = (covered(0.0), covered(55.0));
    let gain = |shell: Shell| windy[shell as usize] - calm[shell as usize];
    for shell in Shell::ALL {
        println!("{shell:?}: {:.0} units further", gain(shell));
    }
    assert!(gain(Shell::Dustmite) > 20.0);
    assert!(gain(Shell::Dustmite) > 2.0 * gain(Shell::Bulwark));
}

/// Pencils and marbles on the floor.
#[test]
fn rolling_toys_make_a_car_slide_but_not_stop() {
    let builds = stock();
    let slid = |toys: bool| -> Vec<[f32; 2]> {
        let mut app = arena();
        let ids = line_up(&mut app, &builds, 0.0);
        let mut id = 0;
        for n in 0..builds.len() {
            let x = lane(n, builds.len());
            for row in 0..if toys { 12 } else { 0 } {
                let z = -60.0 - 5.0 * row as f32;
                id += 1;
                if row % 2 == 0 {
                    let shape = Collider::capsule_endpoints(0.45, Vec3::X * -9.0, Vec3::X * 9.0);
                    let at = Transform::from_xyz(x, 0.5, z);
                    prop(&mut app, id, PropKind::Pencil, shape, 5.0, at);
                } else {
                    for side in [-3.0, -1.0, 1.0, 3.0] {
                        id += 1;
                        let at = Transform::from_xyz(x + side, 0.8, z);
                        let ball = Collider::sphere(0.8);
                        prop(&mut app, id, PropKind::Marble, ball, 4.0, at);
                    }
                }
            }
        }
        let mut worst = vec![[0.0f32; 2]; ids.len()];
        for _ in 0..400 {
            for (n, (id, row)) in ids.iter().zip(&mut worst).enumerate() {
                let now = pose(&app, *id);
                let inside = (-125.0..-60.0).contains(&now.at.z);
                let steer = if inside {
                    0.5
                } else {
                    straight(&now, lane(n, ids.len()))
                };
                set(&mut app, *id, |i| {
                    i.throttle = 0.8;
                    i.steer = steer;
                });
                if now.at.z < -60.0 {
                    row[0] = row[0].max(now.state.drift.abs().to_degrees());
                }
                row[1] = row[1].max(-now.at.z);
            }
            app.update();
        }
        worst
    };
    let (clean, toys) = (slid(false), slid(true));
    for (n, build) in builds.iter().enumerate() {
        println!(
            "{:<18} clean {:.0?} toys {:.0?}",
            title(build),
            clean[n],
            toys[n]
        );
        // Far enough to be through.
        assert!(
            toys[n][1] > 85.0,
            "{} got stuck: {:?}",
            title(build),
            toys[n]
        );
    }
    // Whoever steers on them slides, or goes straight on instead of around the bend.
    for (n, build) in builds.iter().enumerate().take(4) {
        assert!(
            toys[n][0] > clean[n][0] + 10.0 || toys[n][1] > clean[n][1] + 40.0,
            "{} does not notice the toys: {:?} {:?}",
            title(build),
            clean[n],
            toys[n]
        );
    }
}
