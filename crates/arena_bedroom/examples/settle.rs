//! Watches the loose things come to rest: who still moves, who sleeps, and what woke it.
//! `cargo run --profile play -p arena_bedroom --example settle -- --scene topple`
//!
//! The real room without pictures. After a second something happens to every cluster of props (`--scene`), then the
//! program only looks on. In a good room everything sleeps in the end, and nothing creeps on the way there.

#[path = "../tests/common/mod.rs"]
mod common;

use arena_bedroom::ArenaPlugin;
use arena_bedroom::level::{Level, world::StaticWorld};
use argh::FromArgs;
use asset_gen::prelude::Detail;
use avian3d::dynamics::solver::SolverConfig;
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use common::Crowd;
use core_sim::arena::PropHome;
use core_sim::combat::{Blast, DamageSource};
use core_sim::prelude::*;
use core_sim::shells::Shell;
use std::collections::BTreeMap;
use std::time::Duration;

/// Loose things coming to rest.
#[derive(FromArgs)]
struct Args {
    /// what happens after a second: quiet, wake, nudge, topple, drop, blast or car
    #[argh(option, default = "String::from(\"topple\")")]
    scene: String,
    /// seconds to look on
    #[argh(option, default = "20.0")]
    seconds: f32,
    /// smooth motion between the ticks, as in the game
    #[argh(switch)]
    smooth: bool,
    /// pictures per second
    #[argh(option, default = "60.0")]
    fps: f64,
    /// some pictures take three times as long as others
    #[argh(switch)]
    uneven: bool,
    /// another gravity
    #[argh(option)]
    gravity: Option<f32>,
    /// other steps of the solver per tick
    #[argh(option)]
    substeps: Option<u32>,
    /// how far things move until their contacts are worked out anew, 0 = always
    #[argh(option)]
    recycle: Option<f32>,
    /// how close things count as touching
    #[argh(option)]
    tolerance: Option<f32>,
    /// share of the forces of the last tick to begin with
    #[argh(option)]
    warm: Option<f32>,
    /// slowest impact that bounces
    #[argh(option)]
    threshold: Option<f32>,
    /// stiffness of contacts
    #[argh(option)]
    frequency: Option<f32>,
    /// damping of contacts
    #[argh(option)]
    damping: Option<f32>,
    /// nothing bounces
    #[argh(switch)]
    dead: bool,
    /// trial: the speed of an impact is that of this tick
    #[argh(switch)]
    fresh: bool,
    /// trial: friction keeps its direction from one tick to the next
    #[argh(switch)]
    turned: bool,
    /// follow this prop tick by tick
    #[argh(option)]
    trace: Option<u16>,
    /// from this second on
    #[argh(option, default = "0.0")]
    from: f32,
    /// how many lines of a list are printed
    #[argh(option, default = "40")]
    lines: usize,
}

/// When something happens, and how many seconds at the end are looked at closely.
const START: f32 = 1.0;
const TAIL: f32 = 5.0;

#[derive(Clone, Copy)]
struct Sample {
    at: Vec3,
    turn: Quat,
    speed: f32,
    spin: f32,
    asleep: bool,
    gone: bool,
}

struct Thing {
    entity: Entity,
    name: String,
    home: PropHome,
    rolls: bool,
    history: Vec<Sample>,
    /// Where it was drawn in every picture.
    shown: Vec<Vec3>,
}

fn room(args: &Args) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
    ));
    if args.smooth {
        app.add_plugins(
            PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
        );
    } else {
        app.add_plugins(PhysicsPlugins::default());
    }
    app.add_plugins((CoreSimPlugin, ArenaPlugin));
    let world = app.world_mut();
    if let Some(g) = args.gravity {
        world.insert_resource(Gravity(Vec3::NEG_Y * g));
    }
    if let Some(n) = args.substeps {
        world.insert_resource(SubstepCount(n));
    }
    if let Some(mut config) = world.get_resource_mut::<NarrowPhaseConfig>() {
        config.recycle_distance = args.recycle.unwrap_or(config.recycle_distance);
        config.contact_tolerance = args.tolerance.unwrap_or(config.contact_tolerance);
        println!("{:?}", *config);
    }
    if let Some(mut config) = world.get_resource_mut::<SolverConfig>() {
        config.warm_start_coefficient = args.warm.unwrap_or(config.warm_start_coefficient);
        config.restitution_threshold = args.threshold.unwrap_or(config.restitution_threshold);
        config.contact_frequency_factor = args.frequency.unwrap_or(config.contact_frequency_factor);
        config.contact_damping_ratio = args.damping.unwrap_or(config.contact_damping_ratio);
        println!("{:?}", *config);
    }
    // Between finding the contacts and solving them.
    let (found, solved) = (PhysicsStepSystems::NarrowPhase, PhysicsStepSystems::Solver);
    if args.fresh {
        app.add_systems(PhysicsSchedule, fresh_speeds.after(found).before(solved));
    }
    if args.turned {
        app.add_systems(PhysicsSchedule, turn_friction.after(found).before(solved));
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / args.fps,
    )));
    app.finish();
    app.cleanup();
    app.update();
    app
}

/// The engine works out the speed of an impact only together with the contact and keeps both for as long as things
/// hardly move, so a thing that lies still goes on bouncing off its own fall. Here it is worked out every tick.
fn fresh_speeds(
    mut graph: ResMut<ContactGraph>,
    bodies: Query<(&LinearVelocity, &AngularVelocity)>,
    cars: Query<(), With<Vehicle>>,
) {
    let speeds = |body: Entity| {
        bodies
            .get(body)
            .map_or((Vec3::ZERO, Vec3::ZERO), |(v, w)| (v.0, w.0))
    };
    for pair in graph.iter_active_touching_mut() {
        let (Some(a), Some(b)) = (pair.body1, pair.body2) else {
            continue;
        };
        if cars.contains(a) || cars.contains(b) {
            continue;
        }
        let ((v1, w1), (v2, w2)) = (speeds(a), speeds(b));
        for manifold in &mut pair.manifolds {
            let normal = manifold.normal;
            for p in &mut manifold.points {
                let apart = v2 + w2.cross(p.anchor2) - v1 - w1.cross(p.anchor1);
                p.normal_speed = apart.dot(normal);
            }
        }
    }
}

/// The two directions friction is worked out in, as the engine chooses them.
fn along(normal: Vec3, v1: Vec3, v2: Vec3) -> [Vec3; 2] {
    let force = -normal;
    let apart = v1 - v2;
    let slide = apart - force * force.dot(apart);
    let first = slide
        .try_normalize()
        .unwrap_or(force.any_orthonormal_vector());
    [first, force.cross(first)]
}

/// The engine turns the directions of friction with the motion of every tick, but keeps the forces of the last tick
/// as two numbers in the old directions. Here they are carried over.
fn turn_friction(
    mut graph: ResMut<ContactGraph>,
    last: Res<ConstraintGraph>,
    bodies: Query<&LinearVelocity>,
) {
    let speed = |body: Option<Entity>| {
        body.and_then(|b| bodies.get(b).ok())
            .map_or(Vec3::ZERO, |v| v.0)
    };
    for old in last.colors.iter().flat_map(|c| &c.contact_constraints) {
        let Some((_, pair)) = graph.get_mut_by_id(old.contact_id) else {
            continue;
        };
        let (v1, v2) = (speed(pair.body1), speed(pair.body2));
        let Some(manifold) = pair.manifolds.get_mut(old.manifold_index) else {
            continue;
        };
        let [t1, t2] = old.tangent_directions();
        let [n1, n2] = along(manifold.normal, v1, v2);
        for p in &mut manifold.points {
            let force = p.warm_start_tangent_impulse;
            let force = t1 * force.x + t2 * force.y;
            p.warm_start_tangent_impulse = Vec2::new(force.dot(n1), force.dot(n2));
        }
    }
}

fn things(app: &mut App) -> BTreeMap<u16, Thing> {
    let mut query = app
        .world_mut()
        .query::<(Entity, &PropId, &Name, &PropHome)>();
    query
        .iter(app.world())
        .map(|(entity, id, name, home)| {
            let thing = Thing {
                entity,
                name: name.to_string(),
                home: *home,
                rolls: home.returns_in > 0.0,
                history: Vec::new(),
                shown: Vec::new(),
            };
            (id.0, thing)
        })
        .collect()
}

fn sample(world: &World, thing: &Thing) -> Option<Sample> {
    let e = world.get_entity(thing.entity).ok()?;
    Some(Sample {
        at: e.get::<Position>()?.0,
        turn: e.get::<Rotation>()?.0,
        speed: e.get::<LinearVelocity>()?.0.length(),
        spin: e.get::<AngularVelocity>()?.0.length(),
        asleep: e.contains::<Sleeping>(),
        gone: e.contains::<RigidBodyDisabled>(),
    })
}

/// Clusters of props: numbers of the members and the middle.
fn clusters(level: &Level) -> Vec<(Vec<u16>, Vec3)> {
    let mut out: BTreeMap<usize, Vec<u16>> = BTreeMap::new();
    for (id, prop) in level.props.iter().enumerate() {
        if prop.rolls.is_none() {
            out.entry(prop.cluster).or_default().push(id as u16);
        }
    }
    out.into_values()
        .map(|ids| {
            let sum: Vec3 = ids
                .iter()
                .map(|id| level.props[usize::from(*id)].home.translation)
                .sum();
            let middle = sum / ids.len() as f32;
            (ids, middle)
        })
        .collect()
}

fn direction(n: usize) -> Vec3 {
    let (sin, cos) = (n as f32 * 2.399).sin_cos();
    Vec3::new(sin, 0.0, cos)
}

/// Pushes every cluster in its own direction. `far` is the speed near the ground, `high` what every unit of height
/// adds to it.
fn shove(app: &mut App, level: &Level, things: &BTreeMap<u16, Thing>, far: f32, high: f32) {
    for (n, (ids, _)) in clusters(level).into_iter().enumerate() {
        let way = direction(n);
        let floor = ids
            .iter()
            .filter_map(|id| things.get(id))
            .map(|t| t.home.position.y)
            .fold(f32::MAX, f32::min);
        for thing in ids.iter().filter_map(|id| things.get(id)) {
            let speed = far + high * (thing.home.position.y - floor);
            let mut e = app.world_mut().entity_mut(thing.entity);
            if let Some(mut v) = e.get_mut::<LinearVelocity>() {
                v.0 += way * speed;
            }
            if let Some(mut w) = e.get_mut::<AngularVelocity>() {
                w.0 += Vec3::Y.cross(way) * speed * 0.08;
            }
        }
    }
}

/// Sends a car through every cluster from a side that is free. Returns them.
fn cars(crowd: &mut Crowd, level: &Level) -> Vec<Entity> {
    let world = StaticWorld::new(&level.piece.solids);
    let mut out = Vec::new();
    for (n, (_, middle)) in clusters(level).into_iter().enumerate() {
        let Some((floor, _)) = world.ground(middle.x, middle.z, middle.y + 1.0) else {
            continue;
        };
        let to = middle.with_y(floor);
        let from = (0..16).find_map(|k| {
            let from = to - direction(n + k) * 34.0;
            let (y, _) = world.ground(from.x, from.z, floor + 1.0)?;
            let level = (y - floor).abs() < 0.5;
            (level && world.clear_line(from.with_y(y), to, 2.6)).then_some(from.with_y(y))
        });
        let Some(from) = from else {
            println!("no way for a car to cluster {n} at {middle:.0}");
            continue;
        };
        let car = crowd.spawn(Shell::Brickhouse, from, to - from, 55.0);
        crowd
            .app
            .world_mut()
            .entity_mut(car)
            .insert(core_sim::layers::vehicle_layers());
        out.push(car);
    }
    out
}

/// Contacts in which nobody comes closer any more although the engine still thinks of the impact.
fn stale(app: &mut App) -> (usize, usize, f32) {
    let world = app.world();
    let graph = world.resource::<ContactGraph>();
    let speeds = |body: Option<Entity>| {
        let e = body.and_then(|b| world.get_entity(b).ok());
        let v = e
            .and_then(|e| e.get::<LinearVelocity>().copied())
            .unwrap_or_default();
        let w = e
            .and_then(|e| e.get::<AngularVelocity>().copied())
            .unwrap_or_default();
        (v.0, w.0)
    };
    let is_car = |body: Option<Entity>| body.is_some_and(|b| world.get::<Vehicle>(b).is_some());
    let (mut all, mut old, mut worst) = (0, 0, 0.0f32);
    for pair in graph.iter_active_touching() {
        if is_car(pair.body1) || is_car(pair.body2) {
            continue;
        }
        all += 1;
        let ((v1, w1), (v2, w2)) = (speeds(pair.body1), speeds(pair.body2));
        let mut bad = false;
        for m in &pair.manifolds {
            for p in &m.points {
                let apart = v2 + w2.cross(p.anchor2) - v1 - w1.cross(p.anchor1);
                let now = apart.dot(m.normal);
                if p.normal_speed < -5.0 && now > -3.0 {
                    bad = true;
                    worst = worst.min(p.normal_speed);
                }
            }
        }
        old += usize::from(bad);
    }
    (all, old, worst)
}

fn touching(app: &App, names: &BTreeMap<Entity, String>, thing: &Thing) -> String {
    let graph = app.world().resource::<ContactGraph>();
    let mut out = Vec::new();
    for pair in graph.contact_pairs_with(thing.entity) {
        if !pair.is_touching() {
            continue;
        }
        let other = if pair.collider1 == thing.entity {
            pair.collider2
        } else {
            pair.collider1
        };
        let name = names.get(&other).map_or("room", String::as_str);
        let points: Vec<String> = pair
            .manifolds
            .iter()
            .flat_map(|m| &m.points)
            .map(|p| {
                format!(
                    "{:.3}/{:.1}/{:.2}",
                    p.penetration, p.normal_speed, p.normal_impulse
                )
            })
            .collect();
        let normal = pair.manifolds.first().map_or(Vec3::ZERO, |m| m.normal);
        out.push(format!("{name} n {normal:.2} [{}]", points.join(" ")));
    }
    out.join("; ")
}

fn main() {
    let args: Args = argh::from_env();
    let level = Level::build(Detail::SolidsOnly);
    let mut crowd = Crowd { app: room(&args) };
    let mut things = things(&mut crowd.app);
    let names: BTreeMap<Entity, String> = things
        .iter()
        .map(|(id, t)| (t.entity, format!("{} {id}", t.name)))
        .collect();
    if args.dead {
        for thing in things.values() {
            crowd
                .app
                .world_mut()
                .entity_mut(thing.entity)
                .insert(Restitution::new(0.0));
        }
    }
    println!(
        "{} things, scene {}, gravity {:?}, {} substeps",
        things.len(),
        args.scene,
        crowd.app.world().resource::<Gravity>().0.y,
        crowd.app.world().resource::<SubstepCount>().0
    );
    let pictures = (f64::from(args.seconds) * args.fps) as usize;
    let mut driving: Vec<Entity> = Vec::new();
    let mut started = false;
    let mut woken = 0;
    let mut now = 0.0f64;
    let mut second = 0;
    for picture in 0..pictures {
        let share = match (args.uneven, picture % 7) {
            (false, _) => 1.0,
            (true, 0) => 3.0,
            (true, 3) => 1.7,
            (true, _) => 0.8,
        };
        let step = share / args.fps;
        now += step;
        crowd
            .app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                step,
            )));
        if !started && now >= f64::from(START) {
            started = true;
            match args.scene.as_str() {
                "quiet" => {}
                "wake" => {
                    for t in things.values().filter(|t| !t.rolls) {
                        let world = crowd.app.world_mut();
                        world.commands().queue_silenced(WakeBody(t.entity));
                    }
                }
                "nudge" => shove(&mut crowd.app, &level, &things, 4.0, 0.0),
                "topple" => shove(&mut crowd.app, &level, &things, 8.0, 3.0),
                "drop" => {
                    for t in things.values().filter(|t| !t.rolls) {
                        let world = crowd.app.world_mut();
                        if let Some(mut at) = world.get_mut::<Position>(t.entity) {
                            at.0.y += 8.0;
                        }
                    }
                }
                "blast" => {
                    for (n, (_, middle)) in clusters(&level).into_iter().enumerate() {
                        crowd.app.world_mut().write_message(Blast {
                            point: middle - direction(n) * 7.0,
                            radius: 24.0,
                            damage: 0.0,
                            source: DamageSource::Hazard,
                            from: None,
                            kick: 1.0,
                            ignite: false,
                            direct: None,
                        });
                    }
                }
                "car" => driving = cars(&mut crowd, &level),
                other => panic!("no scene {other}"),
            }
        }
        for car in &driving {
            crowd.drive(*car, |i| i.throttle = 1.0);
        }
        if now > f64::from(START) + 1.6 {
            for car in std::mem::take(&mut driving) {
                crowd.park(car);
            }
        }
        crowd.app.update();
        let mut woke = Vec::new();
        for (id, thing) in &mut things {
            let Some(s) = sample(crowd.app.world(), thing) else {
                continue;
            };
            if let Some(at) = crowd.app.world().get::<Transform>(thing.entity) {
                thing.shown.push(at.translation);
            }
            if thing.history.last().is_some_and(|old| old.asleep) && !s.asleep {
                woke.push(*id);
            }
            thing.history.push(s);
        }
        for id in woke {
            woken += 1;
            if woken <= args.lines {
                let t = &things[&id];
                println!(
                    "  {now:6.2} s: {} {id} woke at {:.1}, touches {}",
                    t.name,
                    t.history.last().map_or(Vec3::ZERO, |s| s.at),
                    touching(&crowd.app, &names, t)
                );
            }
        }
        if let Some(id) = args.trace.filter(|_| now >= f64::from(args.from))
            && let Some(t) = things.get(&id)
            && let Some(s) = t.history.last()
        {
            println!(
                "{now:7.3} at {:.3} v {:.3} w {:.3} {} | {}",
                s.at,
                s.speed,
                s.spin,
                if s.asleep { "asleep" } else { "awake" },
                touching(&crowd.app, &names, t)
            );
        }
        if now as usize > second {
            second = now as usize;
            let mut awake = 0;
            let mut fast = 0;
            let mut fastest = (0.0f32, String::new());
            for (id, t) in things.iter().filter(|(_, t)| !t.rolls) {
                let Some(s) = t.history.last() else { continue };
                if s.gone {
                    continue;
                }
                awake += usize::from(!s.asleep);
                let quick = s.speed > 1.0 || s.spin > 0.35;
                fast += usize::from(quick);
                if quick && s.asleep && second < 3 {
                    println!("  {} {id} sleeps at speed {:.2}, spin {:.2}", t.name, s.speed, s.spin);
                }
                if !s.asleep && s.speed + s.spin > fastest.0 {
                    fastest = (s.speed + s.spin, format!("{} {id} at {:.0}", t.name, s.at));
                }
            }
            let (all, old, worst) = stale(&mut crowd.app);
            println!(
                "{second:4} s: {awake:3} awake, {fast:3} above the limit, fastest {:.1} ({}), {all} contacts, {old} remember an impact (worst {worst:.0})",
                fastest.0, fastest.1
            );
        }
    }

    let ticks = (TAIL * args.fps as f32) as usize;
    let mut list: Vec<(f32, String)> = Vec::new();
    let (mut restless, mut creeping, mut awake) = (0, 0, 0);
    for (id, t) in things.iter().filter(|(_, t)| !t.rolls) {
        let tail = &t.history[t.history.len().saturating_sub(ticks)..];
        let (Some(first), Some(last)) = (tail.first(), tail.last()) else {
            continue;
        };
        if last.gone {
            continue;
        }
        let (mut way, mut turned, mut top, mut spin) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for pair in tail.windows(2) {
            way += pair[0].at.distance(pair[1].at);
            // Near 0 the usual formula gives a small angle for no turn at all.
            let turn = pair[0].turn.inverse() * pair[1].turn;
            turned += 2.0 * turn.xyz().length().min(1.0).asin().to_degrees();
            top = top.max(pair[1].speed);
            spin = spin.max(pair[1].spin);
        }
        let shown = &t.shown[t.shown.len().saturating_sub(ticks)..];
        let seen: f32 = shown.windows(2).map(|p| p[0].distance(p[1])).sum();
        let net = first.at.distance(last.at);
        let waking = tail.iter().filter(|s| !s.asleep).count();
        awake += usize::from(!last.asleep);
        restless += usize::from(way > 0.05 || turned > 1.0);
        creeping += usize::from(net > 0.02);
        if way > 0.0 || waking > 0 {
            list.push((
                way + turned * 0.05,
                format!(
                    "{:<13} {id:3} at {:.1}: way {way:.3} (seen {seen:.3}), net {net:.3}, turned {turned:.1}°, fastest {top:.2} and {spin:.2} rad/s, now {:.2} and {:.2}, awake {waking}/{}, {:.1} from home",
                    t.name,
                    last.at,
                    last.speed,
                    last.spin,
                    tail.len(),
                    last.at.distance(t.home.position)
                ),
            ));
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\nthe last {TAIL} seconds:");
    for (_, line) in list.iter().take(args.lines) {
        println!("  {line}");
    }
    println!(
        "RESULT {}: {awake} awake at the end, {restless} restless, {creeping} moved for good, {woken} times woken",
        args.scene
    );
}
