//! Short scenes with one question each: does a bot do what a sensible driver would do?

use crate::playground;

use bevy::prelude::*;
use bot_ai::Goal;
use core_sim::prelude::*;
use playground::{LOOKOUT, Scene, goal, place};

#[test]
fn a_hurt_bot_fetches_the_repair_kit() {
    let mut scene = Scene::new(GameMode::Deathmatch);
    let kit = Vec3::new(-150.0, 0.0, 60.0);
    scene.pad(0, PickupKind::Repair, kit);
    let me = scene.bot(
        0,
        0,
        Shell::Brickhouse,
        Vec3::new(-60.0, 0.0, 120.0),
        Vec3::ZERO,
    );
    // Somebody to fight is around, but on the other side of the wall.
    scene.dummy(1, 1, Shell::Brickhouse, Vec3::new(60.0, 0.0, -120.0));
    scene.until(0.1, |_| false);
    scene.app.world_mut().get_mut::<Health>(me).unwrap().current *= 0.25;
    let time = scene.until(18.0, |world| place(world, me).distance(kit) < 8.0);
    assert!(
        time.is_some(),
        "it ended at {}",
        place(scene.app.world(), me)
    );
}

#[test]
fn a_tank_takes_the_high_ground() {
    let mut scene = Scene::new(GameMode::Deathmatch);
    let me = scene.bot(0, 0, Shell::Thimble, Vec3::new(30.0, 0.0, -150.0), LOOKOUT);
    for (slot, x, z) in [(1, 60.0, -30.0), (2, 120.0, 0.0), (3, 160.0, -20.0)] {
        scene.dummy(slot, 1, Shell::Brickhouse, Vec3::new(x, 0.0, z));
    }
    let time = scene.until(60.0, |world| place(world, me).y > LOOKOUT.y - 2.0);
    let end = place(scene.app.world(), me);
    let goal = goal(scene.app.world_mut(), 0);
    assert!(time.is_some(), "it ended at {end}, {goal:?}");
}

#[test]
fn a_buggy_does_not_wait_to_be_run_over() {
    let mut scene = Scene::new(GameMode::Deathmatch);
    let buggy = scene.bot(
        0,
        0,
        Shell::Dustmite,
        Vec3::new(0.0, 0.0, 110.0),
        Vec3::new(0.0, 0.0, 170.0),
    );
    let truck = scene.bot(
        1,
        1,
        Shell::BigGulch,
        Vec3::new(0.0, 0.0, 60.0),
        Vec3::new(0.0, 0.0, 170.0),
    );
    let mut nearest = f32::INFINITY;
    scene.until(12.0, |world| {
        // Nobody dies in this scene, it is about distance.
        for car in [buggy, truck] {
            if let Some(mut health) = world.get_mut::<Health>(car) {
                health.current = health.max;
            }
        }
        nearest = nearest.min(place(world, buggy).distance(place(world, truck)));
        false
    });
    assert!(nearest > 5.5, "they came as close as {nearest}");
}

#[test]
fn the_zone_is_held() {
    let mut scene = Scene::new(GameMode::KingOfTheDresser);
    let zone = Vec3::new(-90.0, 0.0, 90.0);
    let me = scene.bot(
        0,
        0,
        Shell::Nightshift,
        Vec3::new(120.0, 0.0, 90.0),
        Vec3::ZERO,
    );
    scene.dummy(1, 1, Shell::Thimble, Vec3::new(150.0, 0.0, -90.0));
    let arrival = scene.until(18.0, |world| place(world, me).distance(zone) < 20.0);
    assert!(
        arrival.is_some(),
        "it ended at {}",
        place(scene.app.world(), me)
    );
    let mut inside = 0;
    scene.until(10.0, |world| {
        inside += u32::from(place(world, me).distance(zone) < 22.0);
        false
    });
    assert!(inside > 540, "inside for {inside} of 600 ticks");
}

#[test]
fn every_class_drives_the_race_course() {
    let mut scene = Scene::new(GameMode::RaceToKill);
    let shells = [
        Shell::Dustmite,
        Shell::Nightshift,
        Shell::Ridgeback,
        Shell::Slabside,
        Shell::Thimble,
        Shell::Skiff,
    ];
    let cars: Vec<Entity> = shells
        .iter()
        .enumerate()
        .map(|(i, shell)| {
            let start = Vec3::new(-80.0 - i as f32 * 12.0, 0.0, -90.0);
            // All in one team would still race; nobody shall shoot anybody here.
            scene.bot(i as u8, 0, *shell, start, start + Vec3::X)
        })
        .collect();
    let mut passed = [0u32; 6];
    scene.until(70.0, |world| {
        let gates = world.resource::<ArenaInfo>().checkpoints.clone();
        for (index, car) in cars.iter().enumerate() {
            if let Some(mut health) = world.get_mut::<Health>(*car) {
                health.current = health.max;
            }
            let at = place(world, *car);
            let gate = gates[passed[index] as usize % gates.len()];
            let offset = at - gate.position;
            let along = offset.dot(gate.forward);
            let aside = offset.with_y(0.0).length_squared() - along * along;
            if (0.0..8.0).contains(&along) && aside < gate.half_width * gate.half_width {
                passed[index] += 1;
                let mut seats = world.query::<(&Combatant, &mut Score)>();
                for (seat, mut score) in seats.iter_mut(world) {
                    if seat.slot.0 as usize == index {
                        score.gate = (passed[index] % 4) as u8;
                    }
                }
            }
        }
        false
    });
    let slow: Vec<_> = shells
        .iter()
        .zip(passed)
        .filter(|(shell, gates)| {
            let least = if shell.class() == VehicleClass::Tank {
                3
            } else {
                6
            };
            *gates < least
        })
        .collect();
    assert!(slow.is_empty(), "too few gates in 70 s: {slow:?}");
}

#[test]
fn team_mates_are_not_shot_and_get_help() {
    let mut scene = Scene::new(GameMode::TeamDemolition);
    let me = scene.bot(
        0,
        0,
        Shell::Brickhouse,
        Vec3::new(-120.0, 0.0, 120.0),
        Vec3::new(0.0, 0.0, 120.0),
    );
    // A friend stands in the line of fire, an enemy behind them.
    let friend = scene.dummy(1, 0, Shell::Thimble, Vec3::new(-60.0, 0.0, 120.0));
    let foe = scene.dummy(2, 1, Shell::Brickhouse, Vec3::new(0.0, 0.0, 120.0));
    scene.until(18.0, |world| {
        world.get::<Health>(foe).is_none_or(|h| h.share() < 0.4)
    });
    let world = scene.app.world();
    let share = |car| world.get::<Health>(car).map_or(0.0, |h| h.share());
    assert!(share(friend) > 0.99, "the friend is at {}", share(friend));
    assert!(share(foe) < 0.5, "the enemy is at {}", share(foe));
    assert!(share(me) > 0.0);
}

#[test]
fn a_person_can_take_over_and_give_back() {
    let mut scene = Scene::new(GameMode::Deathmatch);
    let me = scene.bot(
        0,
        0,
        Shell::Brickhouse,
        Vec3::new(-120.0, 0.0, 120.0),
        Vec3::ZERO,
    );
    scene.dummy(1, 1, Shell::Brickhouse, Vec3::new(120.0, 0.0, 120.0));
    scene.until(1.0, |_| false);
    assert_ne!(goal(scene.app.world_mut(), 0), Goal::Idle);
    let mut seats = scene.app.world_mut().query::<&mut Combatant>();
    for mut seat in seats.iter_mut(scene.app.world_mut()) {
        seat.bot = None;
    }
    scene.until(0.1, |_| false);
    // The person's input stays as it is.
    let mark = DriveInput {
        steer: 0.25,
        ..default()
    };
    *scene.app.world_mut().get_mut::<DriveInput>(me).unwrap() = mark;
    scene.until(0.5, |_| false);
    let input = scene.app.world().get::<DriveInput>(me).unwrap();
    assert_eq!(input.steer, mark.steer);
}
