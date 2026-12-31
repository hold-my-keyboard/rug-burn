//! What one car does, tick by tick. `trace bumps|wall|glance|brush|turn|bend|oil|push dustmite [from] [to]
//! [steer]`
#[path = "../tests/all/track/mod.rs"]
mod track;
use avian3d::prelude::AngularVelocity;
use bevy::prelude::*;
use core_sim::combat::Status;
use core_sim::prelude::*;
use track::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shell = Shell::ALL
        .into_iter()
        .find(|s| s.spec().slug == args[1])
        .expect("a shell");
    let mut app = arena();
    match args[0].as_str() {
        "bumps" => {
            for i in 0..8 {
                block(
                    &mut app,
                    Vec3::new(40.0, 1.0, 6.0),
                    Transform::from_xyz(0.0, 0.5, -120.0 - 30.0 * i as f32),
                    GroundSurface::Paper,
                );
            }
        }
        "wall" | "glance" | "brush" => {
            let turn = match args[0].as_str() {
                "wall" => 0.0,
                "glance" => 0.35,
                _ => 1.25,
            };
            block(
                &mut app,
                Vec3::new(200.0, 20.0, 4.0),
                Transform::from_xyz(0.0, 10.0, -130.0).with_rotation(Quat::from_rotation_y(turn)),
                GroundSurface::Hardwood,
            );
        }
        _ => {}
    }
    if args[0] == "throw" {
        return throw(shell);
    }
    if args[0] == "pivot" {
        return pivot(shell);
    }
    let steer: f32 = args.get(4).map_or(0.0, |a| a.parse().unwrap());
    let car = line_up(&mut app, &[Loadout::stock(shell)], 0.0)[0];
    make_unbreakable(&mut app, car);
    set(&mut app, car, |i| i.throttle = 1.0);
    let mode = args[0].as_str();
    let other = (mode == "push").then(|| {
        let start = pose(&app, car).at;
        let id = spawn(&mut app, 1, Shell::Brickhouse, start - Vec3::Z * 8.6, 0.0);
        make_unbreakable(&mut app, id);
        id
    });
    let from: usize = args.get(2).map_or(90, |a| a.parse().unwrap());
    let to: usize = args.get(3).map_or(from + 90, |a| a.parse().unwrap());
    for tick in 0..to {
        app.update();
        if tick < from {
            continue;
        }
        // The handbrake is let go after a second and a half.
        let tight = mode == "turn" && tick < from + 90;
        set(&mut app, car, |i| {
            i.steer = if mode == "turn" && !tight { 0.0 } else { steer };
            i.handbrake = tight;
            if mode == "push" {
                i.throttle = 0.5;
            }
        });
        if mode == "oil" {
            app.world_mut().get_mut::<Status>(car).unwrap().oiled = 1.0;
        }
        let now = pose(&app, car);
        if let Some(other) = other {
            let them = pose(&app, other);
            println!(
                "{tick:3} me {:6.2} at {:5.2}, them {:6.2} at {:5.2}, closing {:5.2}",
                now.at.z,
                -now.velocity.z,
                them.at.z,
                -them.velocity.z,
                them.velocity.z - now.velocity.z
            );
            continue;
        }
        if matches!(mode, "turn" | "bend" | "oil") {
            println!(
                "{tick:3} x {:6.1} z {:7.1} | v {:5.1} nose {:5.1} | slide {:6.1} | yaw {:5.2} | stick {:5.2} skid {:4.2} heading {:6.1}",
                now.at.x,
                now.at.z,
                now.planar_speed(),
                now.state.speed,
                now.state.drift.to_degrees(),
                now.spin.y,
                now.state.steer,
                now.state.skid,
                (-now.forward().x).atan2(-now.forward().z).to_degrees()
            );
            continue;
        }
        let wheels = app.world().get::<Wheels>(car).unwrap();
        let loads: Vec<String> = wheels.each[..shell.spec().wheels.len()]
            .iter()
            .map(|w| format!("{:.1}/{:+.2}", w.load, w.compression))
            .collect();
        let spin = now.rotation.inverse() * now.spin;
        println!(
            "{tick:3} x {:6.1} y {:5.2} z {:7.1} | v {:5.1} up {:5.1} | pitch {:5.1} roll {:5.1} | spin {:5.1} {:5.1} {:5.1} | {} {}",
            now.at.x,
            now.at.y,
            now.at.z,
            now.planar_speed(),
            now.velocity.y,
            now.forward().y.asin().to_degrees(),
            (now.rotation * Vec3::X).y.asin().to_degrees(),
            spin.x,
            spin.y,
            spin.z,
            now.state.grounded,
            loads.join(" ")
        );
    }
}

/// Forkful picks a car up and throws it.
fn throw(shell: Shell) {
    let mut app = arena();
    let truck = spawn(&mut app, 0, Shell::Forkful, Vec3::new(0.0, 0.1, 0.0), 0.0);
    let ahead = 3.6 + shell.spec().size.x / 2.0;
    let turned = std::f32::consts::FRAC_PI_2;
    let other = spawn(&mut app, 1, shell, Vec3::new(0.0, 0.1, -ahead), turned);
    let tap = |app: &mut App, down: bool| set(app, truck, |i| i.action = down);
    run(&mut app, 0.5);
    for tick in 0..150 {
        tap(&mut app, (0..3).contains(&tick) || (39..42).contains(&tick));
        app.update();
        let (me, now) = (pose(&app, truck), pose(&app, other));
        println!(
            "{tick:3} truck z {:5.2} y {:5.2} v {:5.1} pitch {:5.1} spin {:5.2} | y {:5.2} z {:6.2} | up {:5.1} away {:5.1} | lean {:5.1} | wheels {} {:?}",
            me.at.z,
            me.at.y,
            -me.velocity.z,
            me.forward().y.asin().to_degrees(),
            me.spin.x,
            now.at.y,
            now.at.z,
            now.velocity.y,
            -now.velocity.z,
            now.up().y.clamp(-1.0, 1.0).acos().to_degrees(),
            now.state.grounded,
            me.state.tool.cargo
        );
    }
}

/// How fast a car turns on the spot, on several floors, with a little gas and with none.
fn pivot(shell: Shell) {
    use GroundSurface as G;
    for (n, floor) in [G::Hardwood, G::Carpet, G::Paper].into_iter().enumerate() {
        let mut app = arena();
        for (k, gas) in [0.0, 0.2, 0.5, 1.0].into_iter().enumerate() {
            let at = Vec3::new(k as f32 * 60.0 - 90.0, 1.0, 0.0);
            block(
                &mut app,
                Vec3::new(50.0, 1.0, 50.0),
                Transform::from_translation(at - Vec3::Y * 0.4),
                floor,
            );
            let car = spawn(&mut app, k as u8, shell, at + Vec3::Y * 0.4, 0.0);
            for _ in 0..60 {
                app.update();
            }
            set(&mut app, car, |i| {
                i.steer = 1.0;
                i.throttle = gas;
            });
            let mut rates = Vec::new();
            for tick in 0..90 {
                app.update();
                if tick % 15 == 14 {
                    let spin = app.world().get::<AngularVelocity>(car).unwrap().0;
                    rates.push(format!("{:5.2}", spin.y));
                }
            }
            let now = pose(&app, car);
            println!(
                "{n} {floor:?} gas {gas:.1}: {} rad/s, {:.1} u/s, at {:.1}",
                rates.join(" "),
                now.velocity.length(),
                now.at - at
            );
            app.world_mut().despawn(car);
        }
    }
}
