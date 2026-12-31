//! The tools of the loaders: Forkful's fork and Skiff's claw.

use crate::track;

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::Flung;
use core_sim::prelude::*;
use track::*;

fn tool(app: &App, id: Entity) -> Tool {
    pose(app, id).state.tool
}

/// Presses the action key for a moment.
fn tap(app: &mut App, id: Entity) {
    set(app, id, |i| i.action = true);
    run(app, 0.05);
    set(app, id, |i| i.action = false);
}

fn block_ahead(app: &mut App, at: Vec3, size: f32, mass: f32) -> Entity {
    prop(
        app,
        7,
        PropKind::LetterBlock,
        Collider::cuboid(size, size, size),
        mass,
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.3)),
    )
}

#[test]
fn forkful_scoops_up_a_block_and_throws_it() {
    let mut app = arena();
    let truck = spawn(&mut app, 0, Shell::Forkful, Vec3::new(0.0, 0.1, 0.0), 0.0);
    let block = block_ahead(&mut app, Vec3::new(0.6, 1.5, -5.4), 3.0, 18.0);
    run(&mut app, 0.6);
    tap(&mut app, truck);
    run(&mut app, 0.9);
    let held = tool(&app, truck);
    assert_eq!(held.cargo, Cargo::Prop(PropId(7)));
    let state = pose(&app, truck).state;
    assert!(state.carrying && state.lift > 0.99);
    let at = |app: &App| app.world().get::<Position>(block).unwrap().0;
    let up = at(&app);
    assert!(up.y > 2.8 && up.x.abs() < 0.3, "on the fork: {up}");

    // It stays on the fork around a corner.
    set(&mut app, truck, |i| {
        i.throttle = 1.0;
        i.steer = 0.7;
    });
    run(&mut app, 1.5);
    let car = pose(&app, truck);
    let off = car.rotation.inverse() * (at(&app) - car.at);
    assert!(off.x.abs() < 1.2 && off.z < -2.0 && off.z > -6.0, "{off}");
    assert!(car.up().y > 0.97, "the load does not tip it over");

    set(&mut app, truck, |i| *i = DriveInput::default());
    run(&mut app, 1.5);
    let from = at(&app);
    tap(&mut app, truck);
    assert_eq!(tool(&app, truck).cargo, Cargo::Nothing);
    assert_eq!(
        app.world().get::<Flung>(block).map(|f| f.by),
        Some(SlotId(0))
    );
    run(&mut app, 1.6);
    let flown = from.distance(at(&app));
    println!("a block of 18 flies {flown} units");
    assert!(flown > 30.0 && flown < 110.0, "{flown}");
}

/// The big letter blocks of the bedroom: 8 on every edge and half as heavy as the loaders.
#[test]
fn both_loaders_move_the_big_blocks_of_the_room() {
    const EDGE: f32 = 8.0;
    const WEIGHT: f32 = 38.4;
    let at = |app: &App, id: Entity| app.world().get::<Position>(id).unwrap().0;

    let mut app = arena();
    let truck = spawn(&mut app, 0, Shell::Forkful, Vec3::new(0.0, 0.1, 0.0), 0.0);
    let from = Vec3::new(0.4, EDGE / 2.0, -8.6);
    let block = block_ahead(&mut app, from, EDGE, WEIGHT);
    run(&mut app, 0.6);
    tap(&mut app, truck);
    run(&mut app, 0.9);
    assert_eq!(tool(&app, truck).cargo, Cargo::Prop(PropId(7)));
    let up = at(&app, block);
    assert!(up.y > from.y + 0.9, "hardly leaves the floor: {up}");
    assert!(
        pose(&app, truck).up().y > 0.97,
        "the load does not tip it over"
    );
    tap(&mut app, truck);
    run(&mut app, 1.6);
    let flown = up.distance(at(&app, block));
    println!("a block of 38 flies {flown} units");
    assert!(flown > 18.0 && flown < 90.0, "{flown}");

    let mut app = arena();
    let skiff = spawn(&mut app, 0, Shell::Skiff, Vec3::new(0.0, 0.1, 0.0), 0.0);
    let from = Vec3::new(0.0, EDGE / 2.0, -45.0);
    let block = block_ahead(&mut app, from, EDGE, WEIGHT);
    run(&mut app, 0.5);
    set(&mut app, skiff, |i| {
        i.action = true;
        i.look_along(Vec3::new(0.0, -0.01, -1.0));
    });
    run(&mut app, 0.1);
    assert_eq!(tool(&app, skiff).cargo, Cargo::Prop(PropId(7)));
    run(&mut app, 1.4);
    let (me, it) = (pose(&app, skiff).at, at(&app, block));
    println!("skiff at {me}, block at {it}");
    assert!(it.distance(from) > 12.0, "hardly moves: {it}");
    assert!(me.distance(it) < 22.0, "{me} and {it}");
}

#[test]
fn forkful_throws_light_cars_but_not_tanks() {
    for (victim, light) in [
        (Shell::Dustmite, true),
        (Shell::Nightshift, true),
        (Shell::Longhaul, false),
        (Shell::Bulwark, false),
    ] {
        let mut app = arena();
        let truck = spawn(&mut app, 0, Shell::Forkful, Vec3::new(0.0, 0.1, 0.0), 0.0);
        let ahead = 3.6 + victim.spec().size.x / 2.0;
        let other = spawn(
            &mut app,
            1,
            victim,
            Vec3::new(0.0, 0.1, -ahead),
            std::f32::consts::FRAC_PI_2,
        );
        run(&mut app, 0.5);
        tap(&mut app, truck);
        run(&mut app, 0.6);
        let caught = tool(&app, truck).cargo == Cargo::Car(SlotId(1));
        assert_eq!(caught, light, "{victim:?}");
        let high = pose(&app, other).at.y;
        assert_eq!(high > 0.8, light, "{victim:?} at {high}");
        if !light {
            assert!(high < 0.3);
            continue;
        }
        tap(&mut app, truck);
        let from = pose(&app, other).at;
        run(&mut app, 3.0);
        let now = pose(&app, other);
        println!("{victim:?} flies {} units", from.distance(now.at));
        assert!(from.distance(now.at) > 18.0, "{victim:?}: {}", now.at);
        assert!(now.up().y > 0.9, "{victim:?} lands on its wheels");
        assert!(pose(&app, truck).up().y > 0.99);
    }
}

#[test]
fn a_car_on_the_fork_gets_free_after_a_while() {
    let mut app = arena();
    let truck = spawn(&mut app, 0, Shell::Forkful, Vec3::new(0.0, 0.1, 0.0), 0.0);
    spawn(&mut app, 1, Shell::Dustmite, Vec3::new(0.0, 0.1, -6.4), 0.0);
    run(&mut app, 0.5);
    tap(&mut app, truck);
    run(&mut app, 0.5);
    assert!(pose(&app, truck).state.carrying);
    run(&mut app, 2.6);
    assert!(!pose(&app, truck).state.carrying);
}

#[test]
fn skiff_drags_a_buggy_and_pulls_itself_to_a_tank() {
    for (victim, comes) in [(Shell::Dustmite, true), (Shell::Bulwark, false)] {
        let mut app = arena();
        let skiff = spawn(&mut app, 0, Shell::Skiff, Vec3::new(0.0, 0.1, 0.0), 0.0);
        let other = spawn(
            &mut app,
            1,
            victim,
            Vec3::new(0.0, 0.1, -45.0),
            std::f32::consts::FRAC_PI_2,
        );
        run(&mut app, 0.5);
        set(&mut app, skiff, |i| {
            i.action = true;
            i.look_along(Vec3::new(0.0, -0.01, -1.0));
        });
        run(&mut app, 0.1);
        assert_eq!(tool(&app, skiff).cargo, Cargo::Car(SlotId(1)), "{victim:?}");
        run(&mut app, 1.4);
        let (me, them) = (pose(&app, skiff).at, pose(&app, other).at);
        println!("{victim:?}: skiff at {me}, victim at {them}");
        assert!(me.distance(them) < 22.0, "{victim:?}: {me} and {them}");
        let moved = Vec3::new(0.0, 0.0, -45.0).distance(them);
        assert_eq!(moved > 12.0, comes, "{victim:?} moved {moved}");
    }
}

/// Up onto the bed: the claw bites into the edge and the loader comes over it.
#[test]
fn skiff_climbs_onto_a_shelf_with_its_claw() {
    let mut app = arena();
    block(
        &mut app,
        Vec3::new(120.0, 3.0, 60.0),
        Transform::from_xyz(0.0, 38.5, -70.0),
        GroundSurface::Hardwood,
    );
    let skiff = spawn(&mut app, 0, Shell::Skiff, Vec3::new(0.0, 0.1, 0.0), 0.0);
    run(&mut app, 0.5);
    let edge = Vec3::new(0.0, 39.0, -40.0);
    set(&mut app, skiff, |i| {
        i.throttle = 1.0;
        i.action = true;
    });
    let mut best = 0.0f32;
    for _ in 0..150 {
        let at = pose(&app, skiff).at + Vec3::Y * 2.0;
        set(&mut app, skiff, |i| {
            i.look_along(edge - at);
        });
        app.update();
        best = best.max(pose(&app, skiff).at.y);
    }
    let now = pose(&app, skiff);
    println!("highest {best}, now at {}", now.at);
    assert!(best > 39.0, "only got to {best}");
    assert!(
        now.at.y > 39.0 && now.up().y > 0.9,
        "stands on the shelf: {now:?}"
    );
}
