//! Stop-watch and tape measure for a whole line of cars at once.

use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sprint {
    /// Seconds to 90 % of the listed top speed.
    pub to_90: f32,
    /// Fastest it went, units/s.
    pub top: f32,
    /// Units from there to a stop.
    pub brake: f32,
    /// Sideways drift over the whole run.
    pub astray: f32,
}

/// Full throttle for `seconds`, then full brakes.
pub fn sprint(builds: &[Loadout], ground: GroundSurface, seconds: f32) -> Vec<Sprint> {
    let mut app = arena();
    if ground != GroundSurface::Hardwood {
        block(
            &mut app,
            Vec3::new(16_000.0, 1.0, 8_000.0),
            Transform::from_xyz(0.0, -0.49, 0.0),
            ground,
        );
    }
    let cars = line_up(&mut app, builds, 1500.0);
    let mut out = vec![Sprint::default(); cars.len()];
    for id in &cars {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    for tick in 1..=(seconds * 60.0) as usize {
        app.update();
        for (id, row) in cars.iter().zip(&mut out) {
            let speed = pose(&app, *id).state.speed;
            row.top = row.top.max(speed);
            if row.to_90 == 0.0 && speed >= 0.9 * stats(&app, *id).top_speed {
                row.to_90 = tick as f32 * TICK;
            }
        }
    }
    let from: Vec<Pose> = cars.iter().map(|id| pose(&app, *id)).collect();
    for id in &cars {
        set(&mut app, *id, |i| i.throttle = -1.0);
    }
    let mut stopped = vec![false; cars.len()];
    for _ in 0..600 {
        app.update();
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            if !stopped[n] && now.state.speed < 1.5 {
                stopped[n] = true;
                out[n].brake = now.at.distance(from[n].at);
                out[n].astray = (now.at.x - lane(n, cars.len())).abs();
                set(&mut app, *id, |i| i.throttle = 0.0);
            }
        }
    }
    out
}

/// Speed after 3 s of full throttle from a standstill, and after 3 s of full reverse.
pub fn crawl(builds: &[Loadout], ground: GroundSurface) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; builds.len()];
    for (way, throttle) in [1.0, -1.0].into_iter().enumerate() {
        let mut app = arena();
        block(
            &mut app,
            Vec3::new(16_000.0, 1.0, 8_000.0),
            Transform::from_xyz(0.0, -0.49, 0.0),
            ground,
        );
        let cars = line_up(&mut app, builds, 0.0);
        for id in &cars {
            set(&mut app, *id, |i| i.throttle = throttle);
        }
        run(&mut app, 3.0);
        for (id, row) in cars.iter().zip(&mut out) {
            row[way] = pose(&app, *id).state.speed * throttle;
        }
    }
    out
}

/// Seconds for the first 30 units from a standstill, and units covered in 3 s with the boost on.
pub fn dash(builds: &[Loadout]) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; builds.len()];
    for boost in [false, true] {
        let mut app = arena();
        let cars = line_up(&mut app, builds, 0.0);
        for id in &cars {
            set(&mut app, *id, |i| {
                i.throttle = 1.0;
                i.boost = boost;
            });
        }
        for tick in 1..=180 {
            app.update();
            for (id, row) in cars.iter().zip(&mut out) {
                let gone = -pose(&app, *id).at.z;
                if !boost && row[0] == 0.0 && gone >= 30.0 {
                    row[0] = tick as f32 * TICK;
                } else if boost {
                    row[1] = gone;
                }
            }
        }
    }
    out
}

/// Speed on a 25 degree ramp 3 s after a standing start on it.
pub fn hill(builds: &[Loadout]) -> Vec<f32> {
    let mut app = arena();
    let slope = Quat::from_rotation_x(25f32.to_radians());
    let ids: Vec<Entity> = builds
        .iter()
        .enumerate()
        .map(|(n, build)| {
            let x = lane(n, builds.len());
            block(
                &mut app,
                Vec3::new(40.0, 2.0, 500.0),
                Transform::from_xyz(x, 80.0, 0.0).with_rotation(slope),
                GroundSurface::Cardboard,
            );
            let at = Vec3::new(x, 80.0, 0.0) + slope * Vec3::new(0.0, 1.2, 90.0);
            let id = spawn_build(&mut app, n as u8, build.clone(), at, 0.0);
            app.world_mut()
                .get_mut::<Transform>(id)
                .expect("a body")
                .rotation = slope;
            id
        })
        .collect();
    run(&mut app, 1.0);
    for id in &ids {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    run(&mut app, 3.0);
    ids.iter().map(|id| pose(&app, *id).state.speed).collect()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Circle {
    pub speed: f32,
    pub radius: f32,
    /// Degrees between the nose and the path.
    pub slide: f32,
    /// Degrees the body leans.
    pub lean: f32,
}

/// Full lock while holding a share of the top speed.
pub fn circle(builds: &[Loadout], share: f32) -> Vec<Circle> {
    let mut app = arena();
    let cars = line_up(&mut app, builds, 0.0);
    let hold = |app: &mut App, steer: f32| {
        for id in &cars {
            let wanted = stats(app, *id).top_speed * share;
            let speed = pose(app, *id).planar_speed();
            let throttle = ((wanted - speed) * 0.35 + 0.25).clamp(-0.3, 1.0);
            set(app, *id, |i| {
                i.throttle = throttle;
                i.steer = steer;
            });
        }
    };
    for _ in 0..360 {
        hold(&mut app, 0.0);
        app.update();
    }
    for _ in 0..150 {
        hold(&mut app, 1.0);
        app.update();
    }
    let mut out = vec![Circle::default(); cars.len()];
    const TICKS: usize = 120;
    for _ in 0..TICKS {
        hold(&mut app, 1.0);
        app.update();
        for (id, row) in cars.iter().zip(&mut out) {
            let now = pose(&app, *id);
            row.speed += now.planar_speed() / TICKS as f32;
            row.radius += now.spin.y.abs() / TICKS as f32;
            row.slide += now.state.drift.abs().to_degrees() / TICKS as f32;
            row.lean += now.up().y.clamp(-1.0, 1.0).acos().to_degrees() / TICKS as f32;
        }
    }
    for row in &mut out {
        row.radius = row.speed / row.radius.max(1e-3);
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Slide {
    /// Degrees held on the throttle, and how much it varies.
    pub angle: f32,
    pub wobble: f32,
    pub speed: f32,
    /// Degrees left 0.8 s after letting go of everything.
    pub after: f32,
}

/// Handbrake into a turn at 70 % of the top speed, then full throttle with the stick in the turn.
pub fn drift(builds: &[Loadout]) -> Vec<Slide> {
    let mut app = arena();
    let cars = line_up(&mut app, builds, 0.0);
    for id in &cars {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    for _ in 0..600 {
        app.update();
        for id in &cars {
            let fast = pose(&app, *id).state.speed > 0.7 * stats(&app, *id).top_speed;
            set(&mut app, *id, |i| i.throttle = if fast { 0.3 } else { 1.0 });
        }
    }
    for id in &cars {
        set(&mut app, *id, |i| {
            i.steer = 1.0;
            i.handbrake = true;
            i.throttle = 0.6;
        });
    }
    run(&mut app, 0.35);
    for id in &cars {
        set(&mut app, *id, |i| {
            i.handbrake = false;
            i.throttle = 1.0;
            i.steer = 0.8;
        });
    }
    run(&mut app, 0.8);
    let mut out = vec![Slide::default(); cars.len()];
    let mut seen = vec![Vec::new(); cars.len()];
    for _ in 0..72 {
        app.update();
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            seen[n].push(now.state.drift.abs().to_degrees());
            out[n].speed += now.planar_speed() / 72.0;
        }
    }
    for id in &cars {
        set(&mut app, *id, |i| {
            i.throttle = 0.0;
            i.steer = 0.0;
        });
    }
    run(&mut app, 0.8);
    for (n, id) in cars.iter().enumerate() {
        let mean = seen[n].iter().sum::<f32>() / seen[n].len() as f32;
        let spread = seen[n].iter().map(|a| (a - mean).powi(2)).sum::<f32>() / seen[n].len() as f32;
        out[n].angle = mean;
        out[n].wobble = spread.sqrt();
        out[n].after = pose(&app, *id).state.drift.abs().to_degrees();
    }
    out
}

/// How a car got up a step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Climb {
    /// Speed kept, as a share of the speed before it.
    pub kept: f32,
    /// How far it flew up above the step.
    pub hop: f32,
}

/// Drives onto a step of this height at this share of the top speed. `None` when the car did not get
/// up.
pub fn step(builds: &[Loadout], height: f32, share: f32) -> Vec<Option<Climb>> {
    let mut app = arena();
    let cars = line_up(&mut app, builds, 0.0);
    for n in 0..cars.len() {
        let at = Transform::from_xyz(lane(n, cars.len()), height / 2.0, -260.0);
        block(
            &mut app,
            Vec3::new(40.0, height, 160.0),
            at,
            GroundSurface::Paper,
        );
    }
    let mut before = vec![0.0f32; cars.len()];
    let mut after = vec![None; cars.len()];
    let mut highest = vec![0.0f32; cars.len()];
    for _ in 0..900 {
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            let wanted = stats(&app, *id).top_speed * share;
            let nose = now.at.z - id_size(&app, *id) / 2.0;
            if nose > -178.0 {
                before[n] = now.planar_speed();
            }
            if nose < -180.0 && now.at.z > -260.0 {
                highest[n] = highest[n].max(now.at.y - height);
            }
            if after[n].is_none() && now.at.z < -205.0 && now.at.y > height - 0.4 {
                after[n] = Some(now.planar_speed() / before[n].max(1.0));
            }
            let gas = if now.at.z < -205.0 {
                0.0
            } else {
                ((wanted - now.state.speed) * 0.3 + 0.2).clamp(0.0, 1.0)
            };
            let straight = (now.at.x - lane(n, cars.len())) * -0.05 + now.forward().x * -1.5;
            set(&mut app, *id, |i| {
                i.throttle = gas;
                i.steer = straight.clamp(-1.0, 1.0);
            });
        }
        app.update();
    }
    after
        .into_iter()
        .zip(highest)
        .map(|(kept, hop)| kept.map(|kept| Climb { kept, hop }))
        .collect()
}

fn id_size(app: &App, id: Entity) -> f32 {
    app.world()
        .get::<Vehicle>(id)
        .expect("a vehicle")
        .spec()
        .size
        .z
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    /// Speed at the top as a share of the speed at the bottom.
    pub up: f32,
    /// Made it down the other side on its wheels.
    pub down: bool,
}

/// Over a hill with 30 degree sides, 14 units high.
pub fn ramp(builds: &[Loadout]) -> Vec<Ramp> {
    let mut app = arena();
    let cars = line_up(&mut app, builds, 0.0);
    let (height, slope) = (14.0f32, 30f32.to_radians());
    let run_out = height / slope.tan();
    for n in 0..cars.len() {
        let x = lane(n, cars.len());
        let half = 20.0;
        let hill: Vec<Vec3> = [-1.0, 1.0]
            .into_iter()
            .flat_map(|side| {
                [
                    (-120.0, 0.0),
                    (-120.0 - run_out, height),
                    (-160.0 - run_out, height),
                    (-160.0 - 2.0 * run_out, 0.0),
                ]
                .map(|(z, y)| Vec3::new(side * half, y, z))
            })
            .collect();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::convex_hull(&hill).expect("a hill"),
            Transform::from_xyz(x, 0.0, 0.0),
            GroundSurface::Cardboard,
            world_layers(),
        ));
    }
    let mut before = vec![0.0f32; cars.len()];
    let mut out = vec![Ramp::default(); cars.len()];
    for _ in 0..840 {
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            let top = stats(&app, *id).top_speed;
            if now.at.z > -112.0 {
                before[n] = now.planar_speed();
            }
            if out[n].up == 0.0 && now.at.z < -122.0 - run_out && now.at.y > height - 1.0 {
                out[n].up = now.planar_speed() / before[n].max(1.0);
            }
            if now.at.z < -190.0 - 2.0 * run_out && now.up().y > 0.9 && now.state.grounded >= 2 {
                out[n].down = true;
            }
            let straight = (now.at.x - lane(n, cars.len())) * -0.05 + now.forward().x * -1.5;
            let gas = ((top * 0.6 - now.state.speed) * 0.3 + 0.3).clamp(-0.4, 1.0);
            set(&mut app, *id, |i| {
                i.throttle = gas;
                i.steer = straight.clamp(-1.0, 1.0);
            });
        }
        app.update();
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Jump {
    /// Units flown.
    pub length: f32,
    pub seconds: f32,
    /// Came down on the wheels and drove on.
    pub landed: bool,
    /// Largest lean after touching down, degrees.
    pub worst: f32,
}

/// Flat out over an 18 degree ramp that ends in the air.
pub fn jump(builds: &[Loadout]) -> Vec<Jump> {
    let mut app = arena();
    let cars = line_up(&mut app, builds, 0.0);
    let (length, slope) = (26.0f32, 18f32.to_radians());
    for n in 0..cars.len() {
        let x = lane(n, cars.len());
        let turn = Quat::from_rotation_x(slope);
        let middle = Vec3::new(x, 0.0, -300.0) + turn * Vec3::new(0.0, -0.5, -length / 2.0);
        block(
            &mut app,
            Vec3::new(30.0, 1.0, length),
            Transform::from_translation(middle).with_rotation(turn),
            GroundSurface::PlasticTrack,
        );
    }
    let lip = -300.0 - length * slope.cos();
    let mut out = vec![Jump::default(); cars.len()];
    let mut start: Vec<Option<Vec3>> = vec![None; cars.len()];
    let mut down = vec![0usize; cars.len()];
    for id in &cars {
        set(&mut app, *id, |i| i.throttle = 1.0);
    }
    for _ in 0..1200 {
        app.update();
        for (n, id) in cars.iter().enumerate() {
            let now = pose(&app, *id);
            if now.at.z < lip && start[n].is_none() {
                start[n] = Some(now.at);
            }
            let Some(from) = start[n] else { continue };
            if down[n] == 0 {
                out[n].seconds += TICK;
                if now.at.y < 1.6 && now.at.z < lip - 6.0 {
                    down[n] = 1;
                    out[n].length = from.z - now.at.z;
                }
            } else if down[n] < 120 {
                down[n] += 1;
                let lean = now.up().y.clamp(-1.0, 1.0).acos().to_degrees();
                out[n].worst = out[n].worst.max(lean);
                out[n].landed =
                    now.up().y > 0.9 && now.state.grounded >= 2 && now.state.speed > 15.0;
            }
        }
    }
    out
}

/// Units crept in 6 s on a 15 degree slope, nose up and across. Both should be next to nothing.
pub fn slope(builds: &[Loadout]) -> Vec<[f32; 2]> {
    [0.0, std::f32::consts::FRAC_PI_2]
        .map(|yaw| {
            let mut app = arena();
            let slope = Quat::from_rotation_x(15f32.to_radians());
            let cars: Vec<Entity> = builds
                .iter()
                .enumerate()
                .map(|(n, build)| {
                    let x = lane(n, builds.len());
                    block(
                        &mut app,
                        Vec3::new(60.0, 2.0, 60.0),
                        Transform::from_xyz(x, 20.0, 0.0).with_rotation(slope),
                        GroundSurface::Hardwood,
                    );
                    let at = Vec3::new(x, 20.0, 0.0) + slope * Vec3::Y * 1.2;
                    let id = spawn_build(&mut app, n as u8, build.clone(), at, yaw);
                    app.world_mut()
                        .get_mut::<Transform>(id)
                        .expect("a body")
                        .rotation = slope * Quat::from_rotation_y(yaw);
                    id
                })
                .collect();
            run(&mut app, 1.5);
            let from: Vec<Vec3> = cars.iter().map(|id| pose(&app, *id).at).collect();
            run(&mut app, 6.0);
            cars.iter()
                .zip(from)
                .map(|(id, from)| pose(&app, *id).at.distance(from))
                .collect::<Vec<f32>>()
        })
        .into_iter()
        .fold(vec![[0.0; 2]; builds.len()], |mut out, column| {
            let index = usize::from(out.iter().any(|r| r[0] != 0.0));
            for (row, value) in out.iter_mut().zip(column) {
                row[index] = value;
            }
            out
        })
}
