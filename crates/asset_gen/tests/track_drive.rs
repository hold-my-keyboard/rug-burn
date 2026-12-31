//! Cars on the stunt track, without a window: every kind of segment is driven with the game's own simulation, by a
//! driver that only knows the centre line that [`track::build`] returns.

use asset_gen::piece::{Detail, SolidShape};
use asset_gen::toys::track::{self, DECK, End, Route, Style, Track, Walk};
use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use core_sim::arena::{Volume, VolumeEffect};
use core_sim::prelude::*;
use core_sim::vehicle::vehicle_bundle;
use rayon::prelude::*;
use std::time::Duration;

/// Seconds a car gets to settle on the track before anything is measured.
const SETTLE: f32 = 0.6;
/// The driver does not look further than the road turns by this much, in radians: in a loop there is
/// nothing to steer for behind the next quarter.
const LOOK_TURN: f32 = 0.9;

fn world(track: &Track) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        PhysicsPlugins::default(),
        CoreSimPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(4000.0, 10.0, 4000.0),
        Transform::from_xyz(0.0, -5.0, 0.0),
        core_sim::layers::world_layers(),
    ));
    for solid in &track.piece.solids {
        let collider = match &solid.shape {
            SolidShape::Box { half } => Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
            SolidShape::Cylinder { radius, height } => Collider::cylinder(*radius, *height),
            SolidShape::Sphere { radius } => Collider::sphere(*radius),
            SolidShape::Hull { points } => {
                Collider::convex_hull(points).expect("a hull without volume")
            }
            // The same call as in the bedroom.
            SolidShape::Mesh {
                positions,
                triangles,
            } => Collider::try_trimesh_with_config(
                positions.clone(),
                triangles.clone(),
                TrimeshFlags::FIX_INTERNAL_EDGES,
            )
            .expect("a mesh that is no mesh"),
        };
        app.world_mut().spawn((
            RigidBody::Static,
            collider,
            solid.transform,
            solid.ground,
            core_sim::layers::world_layers(),
        ));
    }
    for pad in &track.boosters {
        app.world_mut().spawn((
            Volume {
                half: pad.half,
                effect: VolumeEffect::Booster { speed: pad.speed },
            },
            pad.transform,
        ));
    }
    app.finish();
    app.cleanup();
    app
}

/// How the driver behaves.
#[derive(Clone, Copy)]
struct Driver {
    /// Speed to hold; the car may be too weak for it.
    speed: f32,
    /// 0 leaves the steering wheel alone: the rails have to do the work.
    steering: f32,
}

const FULL: Driver = Driver {
    speed: 500.0,
    steering: 1.0,
};

/// What a drive looked like, relative to the road under the car.
#[derive(Clone, Copy, Debug)]
struct Trip {
    /// Got to the end, on the road and not on the roof.
    finished: bool,
    seconds: f32,
    top: f32,
    slowest: f32,
    /// Furthest from the middle of the lane.
    aside: f32,
    high: f32,
    low: f32,
    /// Smallest cosine between the car's and the road's up.
    upright: f32,
    /// Largest change of the climbing speed within one tick.
    bump: f32,
}

fn drive(track: &Track, shell: Shell, driver: Driver, limit: f32) -> Trip {
    let mut app = world(track);
    let line = &track.centre;
    let first = &line[0];
    let from = first.position + first.forward * 4.0 + first.up * 0.3;
    let turn = Transform::IDENTITY.looking_to(first.forward, first.up);
    let bundle = vehicle_bundle(SlotId(0), Loadout::stock(shell), from, turn.rotation);
    let car = app.world_mut().spawn((bundle, Simulated)).id();
    let mut trip = Trip {
        finished: false,
        seconds: 0.0,
        top: 0.0,
        slowest: f32::MAX,
        aside: 0.0,
        high: f32::MIN,
        low: f32::MAX,
        upright: 1.0,
        bump: 0.0,
    };
    let tick = 1.0 / TICK_HZ as f32;
    let mut at = 0;
    let mut climbing: Option<f32> = None;
    while trip.seconds < limit {
        app.update();
        trip.seconds += tick;
        let world = app.world();
        let pos = world.get::<Position>(car).expect("a car").0;
        let rot = world.get::<Rotation>(car).expect("a car").0;
        let velocity = world.get::<LinearVelocity>(car).expect("a car").0;
        let speed = velocity.dot(rot * Vec3::NEG_Z);

        // Move on to the segment of the centre line beside the car.
        let along =
            |i: usize| (pos - line[i].position).dot(line[i + 1].position - line[i].position);
        while at + 2 < line.len()
            && along(at) > line[at].position.distance_squared(line[at + 1].position)
        {
            at += 1;
        }
        let (a, b) = (&line[at], &line[at + 1]);
        let step = a.position.distance(b.position).max(1e-3);
        let t = (along(at) / (step * step)).clamp(0.0, 1.0);
        let on_road = a.run == b.run;
        let up = a.up.lerp(b.up, t).normalize_or(a.up);
        let forward = a.forward.lerp(b.forward, t).normalize_or(a.forward);
        let away = pos - a.position.lerp(b.position, t);

        // Look ahead along the line and steer towards that point.
        let mut left = 7.0 + speed.max(0.0) * 0.20;
        let mut k = at;
        let mut target = a.position.lerp(b.position, t);
        while k + 1 < line.len()
            && left > 0.0
            && line[k + 1].forward.angle_between(forward) < LOOK_TURN
        {
            let next = line[k + 1].position;
            let reach = target.distance(next);
            if reach > left {
                target += (next - target) * (left / reach);
                break;
            }
            (left, target, k) = (left - reach, next, k + 1);
        }
        let local = rot.inverse() * (target - pos);
        let angle = local.x.atan2(-local.z);
        let mut input = app.world_mut().get_mut::<DriveInput>(car).expect("a car");
        input.steer = (angle * 2.4 * driver.steering).clamp(-1.0, 1.0);
        input.throttle = ((driver.speed - speed) * 0.3).clamp(-0.6, 1.0);

        // TRACE=1 prints the whole way.
        if std::env::var_os("TRACE").is_some() && (trip.seconds * 20.0).fract() < tick * 20.0 {
            let right = forward.cross(up);
            let state = world_state(&app, car);
            println!(
                "{:5.2} s, {speed:5.1} u/s, aside {:5.2}, high {:5.2}, sideways {:5.1}, up {:5.1}, lean {:4.0}, wheels {state}",
                trip.seconds,
                away.dot(right),
                away.dot(up),
                velocity.dot(right),
                velocity.dot(up),
                (rot * Vec3::X).dot(up).asin().to_degrees(),
            );
        }
        if trip.seconds < SETTLE {
            continue;
        }
        trip.top = trip.top.max(speed);
        if trip.seconds > 2.0 {
            trip.slowest = trip.slowest.min(speed);
        }
        if on_road {
            let right = forward.cross(up);
            trip.aside = trip.aside.max(away.dot(right).abs());
            let height = away.dot(up);
            trip.high = trip.high.max(height);
            trip.low = trip.low.min(height);
            trip.upright = trip.upright.min((rot * Vec3::Y).dot(up));
            let now = velocity.dot(up);
            if let Some(before) = climbing {
                trip.bump = trip.bump.max((now - before).abs());
            }
            climbing = Some(now);
        } else {
            climbing = None;
        }
        if at + 2 >= line.len() && t > 0.6 {
            trip.finished = away.dot(up).abs() < 2.0 && (rot * Vec3::Y).dot(up) > 0.5;
            break;
        }
        if height_lost(pos, a.position, b.position) {
            break;
        }
    }
    println!("{:<14} {trip:.2?}", shell.spec().name);
    trip
}

/// Which wheels touch something, front to back and left before right.
fn world_state(app: &App, car: Entity) -> String {
    let wheels = app.world().get::<Wheels>(car).expect("a car");
    let state = app.world().get::<VehicleState>(car).expect("a car");
    let each = wheels.each.iter().take(4);
    let each: String = each.map(|w| if w.contact { 'x' } else { '.' }).collect();
    format!("{each} drift {:.0}", state.drift.to_degrees())
}

/// The car has fallen off the track.
fn height_lost(pos: Vec3, a: Vec3, b: Vec3) -> bool {
    pos.y < a.y.min(b.y) - 6.0
}

fn on_floor(route: &Route) -> Track {
    track::build(route, &Style::default(), &|_| Some(0.0), Detail::SolidsOnly)
}

fn start() -> Walk {
    Walk::new(Vec3::new(0.0, DECK, 0.0), 0.0)
}

#[test]
fn a_straight_feels_like_one_piece() {
    let track = on_floor(&start().straight(420.0).finish());
    Shell::ALL.into_par_iter().for_each(|shell| {
        let trip = drive(&track, shell, FULL, 20.0);
        assert!(trip.finished, "{shell:?}: {trip:?}");
        assert!(trip.high < 0.35 && trip.low > -0.35, "{shell:?}: {trip:?}");
        assert!(trip.bump < 2.5, "{shell:?}: {trip:?}");
        assert!(
            trip.aside < 1.0 && trip.upright > 0.99,
            "{shell:?}: {trip:?}"
        );
    });
}

#[test]
fn every_car_takes_banked_curves_at_full_speed() {
    for radius in [32.0, 40.0, 64.0] {
        println!("radius {radius}");
        let route = start()
            .straight(90.0)
            .left(radius, 180.0)
            .straight(30.0)
            .right(radius, 90.0)
            .straight(30.0)
            .finish();
        let track = on_floor(&route);
        Shell::ALL.into_par_iter().for_each(|shell| {
            let trip = drive(&track, shell, FULL, 25.0);
            assert!(trip.finished, "radius {radius}, {shell:?}: {trip:?}");
            assert!(trip.upright > 0.75, "radius {radius}, {shell:?}: {trip:?}");
        });
    }
}

#[test]
#[ignore = "known fault: fast cars climb over the rails of tight curves, see TODO.md"]
fn rails_hold_a_car_whose_driver_lets_go() {
    let route = start()
        .straight(120.0)
        .left(45.0, 150.0)
        .straight(40.0)
        .finish();
    let track = on_floor(&route);
    let asleep = Driver {
        steering: 0.0,
        ..FULL
    };
    let only = std::env::var("GAME_SHELL").ok();
    Shell::ALL.into_par_iter().for_each(|shell| {
        if only.as_ref().is_some_and(|o| o != shell.spec().slug) {
            return;
        }
        let trip = drive(&track, shell, asleep, 25.0);
        assert!(trip.finished, "{shell:?}: {trip:?}");
    });
}

#[test]
fn every_car_climbs_the_spiral_and_comes_down_again() {
    // The one between floor and bed: one and a half turns, 50 up per turn.
    let up = start()
        .straight(30.0)
        .spiral_right(38.0, 540.0, 75.0)
        .straight(20.0)
        .finish();
    let down = Walk::new(Vec3::new(0.0, 75.0 + DECK, 0.0), 0.0)
        .straight(30.0)
        .spiral_left(38.0, 540.0, -75.0)
        .straight(30.0)
        .finish();
    for (name, route) in [("up", up), ("down", down)] {
        println!("{name}");
        let track = on_floor(&route);
        Shell::ALL.into_par_iter().for_each(|shell| {
            let trip = drive(&track, shell, FULL, 45.0);
            assert!(trip.finished, "{name}, {shell:?}: {trip:?}");
        });
    }
}

/// The nose of a long truck digs into a small loop, so trucks get a bigger one. Tanks are left out: they
/// scrape along with their bellies and come to a halt at any speed, so no loop is on their way.
#[test]
fn the_loop_works_for_every_car_after_a_booster() {
    let only = std::env::var("GAME_SHELL").ok();
    let class = |shell: Shell| shell.spec().class;
    for (radius, push, trucks) in [(14.0, 95.0, false), (22.0, 105.0, true)] {
        let route = start()
            .straight(20.0)
            .booster(push)
            .straight(14.0)
            .loop_the_loop(radius, 1.0)
            .straight(40.0)
            .finish();
        let track = on_floor(&route);
        Shell::ALL.into_par_iter().for_each(|shell| {
            if only.as_ref().is_some_and(|o| o != shell.spec().slug)
                || class(shell) == VehicleClass::Tank
                || (class(shell) == VehicleClass::BigRig) != trucks
            {
                return;
            }
            let trip = drive(&track, shell, FULL, 15.0);
            assert!(trip.finished, "{shell:?}: {trip:?}");
        });
    }
}

#[test]
fn the_jump_lands_on_the_far_side() {
    // Taking off at 60 carries a car 66 units far, at 75 it would be 100: that is where the landing ends.
    let route = Walk::new(Vec3::new(0.0, 26.0 + DECK, 0.0), 0.0)
        .straight(20.0)
        .booster(60.0)
        .straight(20.0)
        .kicker(16.0, 45.0)
        .jump(28.0, 6.0, 16.0)
        .straight(75.0)
        .finish()
        .with_ends(End::Apron, End::Open);
    let track = on_floor(&route);
    let jump = track.jumps[0];
    println!("{jump:?}");
    assert!(jump.min_speed < 50.0, "{jump:?}");
    let careful = Driver {
        speed: 60.0,
        ..FULL
    };
    Shell::ALL.into_par_iter().for_each(|shell| {
        let trip = drive(&track, shell, careful, 15.0);
        assert!(trip.finished, "{shell:?}: {trip:?}");
    });
}
