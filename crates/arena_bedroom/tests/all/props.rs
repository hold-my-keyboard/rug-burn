//! Loose things: they stand still until somebody comes, break, and return home.

use crate::common;

use arena_bedroom::plan::ROOM;
use avian3d::prelude::*;
use bevy::prelude::*;
use common::Crowd;
use core_sim::arena::PropHome;
use core_sim::prelude::*;
use core_sim::shells::Shell;

/// Everything about one prop that the tests ask for.
struct Seen {
    entity: Entity,
    name: String,
    at: Vec3,
    turn: Quat,
    home: PropHome,
    asleep: bool,
}

fn look(app: &mut App) -> Vec<Seen> {
    let mut query = app.world_mut().query::<(
        Entity,
        &PropId,
        &Name,
        &Position,
        &Rotation,
        &PropHome,
        Has<Sleeping>,
    )>();
    let mut found: Vec<(u16, Seen)> = query
        .iter(app.world())
        .map(|(entity, id, name, at, turn, home, asleep)| {
            let seen = Seen {
                entity,
                name: name.to_string(),
                at: at.0,
                turn: turn.0,
                home: *home,
                asleep,
            };
            (id.0, seen)
        })
        .collect();
    found.sort_by_key(|(id, _)| *id);
    found.into_iter().map(|(_, seen)| seen).collect()
}

fn ticks(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / TICK) as usize {
        app.update();
    }
}

#[test]
fn loose_things_stand_still_until_somebody_comes() {
    let mut crowd = Crowd::new();
    ticks(&mut crowd.app, 6.0);
    let props = look(&mut crowd.app);
    assert!((80..=200).contains(&props.len()), "{} props", props.len());
    let mut bad = Vec::new();
    let mut awake = 0;
    for (id, p) in props.iter().enumerate().filter(|(_, p)| p.name != "marble") {
        let off = p.at.distance(p.home.position);
        let tilt = p.turn.angle_between(p.home.rotation).to_degrees();
        if off > 0.8 || tilt > 8.0 {
            bad.push(format!(
                "{} {id} moved {off:.2} and turned {tilt:.0} degrees, home {:.1}",
                p.name, p.home.position
            ));
        }
        awake += usize::from(!p.asleep);
    }
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(awake, 0, "awake although nobody touches them");
}

/// Looks on for a second and names everything that does not lie still. The marbles on the winding track never do.
fn restless(app: &mut App) -> Vec<String> {
    let before = look(app);
    ticks(app, 1.0);
    let runs = |p: &Seen| p.name == "marble" && p.home.position.y > 60.0;
    let after = look(app);
    let pairs = after.iter().zip(&before).enumerate();
    pairs
        .filter(|(_, (now, _))| !runs(now) && now.home.returns_in <= 0.0)
        .filter(|(_, (now, then))| !now.asleep || now.at.distance(then.at) > 1e-3)
        .map(|(id, (now, then))| {
            let way = now.at.distance(then.at);
            format!("{} {id} at {:.1}, {way:.2} in a second", now.name, now.at)
        })
        .collect()
}

/// Whatever wakes them, all loose things lie still again after a while, also in heaps. Blocks on the rug stood on a
/// single point and shook for ever, and balls hopped for ever off the speed of their first fall.
#[test]
fn disturbed_things_come_to_rest() {
    let mut crowd = Crowd::new();
    let app = &mut crowd.app;
    ticks(app, 1.0);
    // Woken, but not touched: towers stand as they stood.
    for thing in look(app) {
        app.world_mut()
            .commands()
            .queue_silenced(WakeBody(thing.entity));
    }
    ticks(app, 0.1);
    let awake = look(app).iter().filter(|p| !p.asleep).count();
    assert!(awake > 100, "only {awake} things woke up");
    ticks(app, 8.0);
    assert_eq!(restless(app), Vec::<String>::new(), "after waking up");
    let crept: Vec<String> = look(app)
        .iter()
        .filter(|p| p.name != "marble" && p.at.distance(p.home.position) > 0.5)
        .map(|p| format!("{} at {:.1}, home {:.1}", p.name, p.at, p.home.position))
        .collect();
    assert_eq!(crept, Vec::<String>::new());
    // Thrown about, every thing its own way: towers fall, balls bounce, blocks and dominoes end up in heaps.
    for (id, thing) in look(app).into_iter().enumerate() {
        let way = Quat::from_rotation_y(id as f32 * 2.4) * Vec3::new(16.0, 14.0, 0.0);
        app.world_mut()
            .entity_mut(thing.entity)
            .insert((LinearVelocity(way), AngularVelocity(way.zxy() * 0.2)));
    }
    ticks(app, 0.5);
    let away = |p: &&Seen| p.at.distance(p.home.position) > 2.0;
    let flying = look(app).iter().filter(away).count();
    assert!(flying > 100, "only {flying} things flew");
    ticks(app, 24.0);
    assert_eq!(restless(app), Vec::<String>::new(), "after a throw");
}

#[test]
fn broken_things_vanish_and_come_back() {
    let mut crowd = Crowd::new();
    ticks(&mut crowd.app, 1.0);
    let find = |app: &mut App, name: &str| {
        let mut all = look(app);
        let index = all.iter().position(|p| p.name == name).expect("prop");
        all.swap_remove(index)
    };
    let block = find(&mut crowd.app, "letter_block").entity;
    let full = {
        let world = crowd.app.world_mut();
        let mut state = world.get_mut::<Destructible>(block).expect("breaks");
        std::mem::replace(&mut state.hit_points, 0.0)
    };
    ticks(&mut crowd.app, 0.1);
    let world = crowd.app.world();
    assert!(world.get::<RigidBodyDisabled>(block).is_some());
    assert!(world.get::<ColliderDisabled>(block).is_some());
    assert!(
        world
            .get::<PropHome>(block)
            .is_some_and(|h| h.returns_in > 0.0)
    );
    ticks(&mut crowd.app, 26.0);
    let world = crowd.app.world();
    assert!(world.get::<RigidBodyDisabled>(block).is_none());
    let state = world.get::<Destructible>(block).expect("breaks");
    assert_eq!(state.hit_points, full);
    let (at, home) = (
        world.get::<Position>(block).expect("position").0,
        world.get::<PropHome>(block).expect("home").position,
    );
    assert!(at.distance(home) < 0.5, "{at} is not {home}");
}

#[test]
fn marbles_roll_down_the_winding_track() {
    let mut crowd = Crowd::new();
    let mut lowest = f32::MAX;
    let mut strayed = Vec::new();
    for _ in 0..80 {
        ticks(&mut crowd.app, 0.5);
        for p in look(&mut crowd.app) {
            let runs = p.name == "marble" && p.home.position.y > 60.0;
            if !runs || p.home.returns_in > 0.0 {
                continue;
            }
            lowest = lowest.min(p.at.y);
            let axis = Vec3::new(-143.0, p.at.y, -153.0);
            let off = p.at.distance(axis);
            if p.at.y > 6.0 && !(20.0..56.0).contains(&off) {
                strayed.push(format!("{:.1}", p.at));
            }
        }
    }
    assert!(lowest < 6.0, "no marble got lower than {lowest}");
    assert!(strayed.is_empty(), "off the track at {strayed:?}");
}

/// A muscle car at full speed breaks through a brick wall: what it hits head-on is in pieces, the rest
/// flies. Nothing leaves the room.
#[test]
fn a_wall_of_bricks_gives_way() {
    let mut crowd = Crowd::new();
    ticks(&mut crowd.app, 1.0);
    let wall: Vec<Seen> = look(&mut crowd.app)
        .into_iter()
        .filter(|p| p.name == "brick" && p.home.position.x > 60.0 && p.home.position.z > 200.0)
        .collect();
    assert!(wall.len() > 6, "{} bricks", wall.len());
    let middle = wall.iter().map(|p| p.home.position).sum::<Vec3>() / wall.len() as f32;
    let start = middle.with_y(0.0) - Vec3::Z * 45.0;
    let car = crowd.spawn(Shell::Brickhouse, start, Vec3::Z, 60.0);
    // In the crowd cars only touch the room; this one meets bricks too.
    crowd
        .app
        .world_mut()
        .entity_mut(car)
        .insert(core_sim::layers::vehicle_layers());
    let mut path = Vec::new();
    for tick in 0..90 {
        crowd.drive(car, |i| i.throttle = 1.0);
        crowd.app.update();
        if tick % 10 == 0 {
            path.push(format!("{:.1}", crowd.state(car).at));
        }
    }
    let after = look(&mut crowd.app);
    let gone = wall
        .iter()
        .filter(|w| {
            after
                .iter()
                .find(|p| p.entity == w.entity)
                .is_some_and(|p| p.home.returns_in > 0.0 || p.at.distance(w.at) > 3.0)
        })
        .count();
    // The car is a quarter as wide as the wall.
    assert!(
        gone * 4 >= wall.len(),
        "{gone} of {} bricks gave way to a car that went {path:?}",
        wall.len()
    );
    let through = crowd.state(car).at;
    assert!(through.z > middle.z + 4.0, "the car stands at {through}");
    for p in after {
        assert!(
            p.at.y > -4.0 && p.at.x.abs() < ROOM.max.x + 4.0,
            "{} flew to {}",
            p.name,
            p.at
        );
    }
}
