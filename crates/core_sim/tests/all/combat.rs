//! Window-less fights on a flat floor: every weapon has to do what its description says.

use crate::support;

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::aim::aim_point;
use core_sim::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use support::{Range, armed};

use PrimaryWeapon as P;
use SecondaryWeapon as S;

const HERE: Vec3 = Vec3::new(0.0, 0.2, 0.0);

/// A target straight ahead at this distance, side on.
fn ahead(distance: f32) -> Vec3 {
    Vec3::new(0.0, 0.2, -distance)
}

/// Fires the main weapon at a target for some seconds. Returns the hit points it lost.
fn shoot(range: &mut Range, shooter: Entity, target: Entity, seconds: f32) -> f32 {
    let before = range.lost(target);
    range.run_with(seconds, |range, _| {
        let point = range.center(target);
        range.look_at(shooter, point);
        range.drive(shooter, |i| i.fire_primary = true);
    });
    range.drive(shooter, |i| i.fire_primary = false);
    range.lost(target) - before
}

/// Lets everything settle and turns the turret towards the target first.
fn settle(range: &mut Range, shooter: Entity, target: Entity) {
    range.run_with(1.0, |range, _| {
        let point = range.center(target);
        range.look_at(shooter, point);
    });
    range.cues();
}

fn hits(cues: &[FxCue], victim: u8) -> usize {
    cues.iter()
        .filter(|c| matches!(c, FxCue::Hit { victim: v, .. } if v.0 == victim))
        .count()
}

#[test]
fn nails_spin_up_and_do_more_to_a_buggy_than_to_a_tank() {
    let damage = |target: Shell| {
        let mut range = Range::new();
        let gun = range.car(
            0,
            armed(Shell::Nightshift, P::NailGatling, S::EmpShock),
            HERE,
            0.0,
        );
        let victim = range.stock(1, target, ahead(40.0), FRAC_PI_2);
        settle(&mut range, gun, victim);
        let first = shoot(&mut range, gun, victim, 0.4);
        let later = shoot(&mut range, gun, victim, 1.0);
        assert!(first < later * 0.4, "no spin-up: {first} then {later}");
        assert!(range.get::<PrimaryState>(gun).charge > 0.9);
        first + later
    };
    let (buggy, tank) = (damage(Shell::Dustmite), damage(Shell::Thimble));
    println!("nails, 1.4 s: buggy {buggy:.1}, tank {tank:.1}");
    // The table says twice as much, but more of the nails miss the small car.
    assert!(buggy > tank * 1.7, "{buggy} against {tank}");
}

#[test]
fn holding_the_trigger_overheats_the_hot_weapons() {
    // Cannon and saw are held back by the time they take to reload.
    for primary in [P::NailGatling, P::RailZapper, P::Torch] {
        let mut range = Range::new();
        let gun = range.car(0, armed(Shell::Brickhouse, primary, S::CapMines), HERE, 0.0);
        range.run(0.5);
        let mut hot_after = None;
        range.run_with(20.0, |range, time| {
            // The rail wants the trigger released between shots.
            let hold = primary != P::RailZapper || (time % 1.6) < 1.5;
            range.drive(gun, |i| i.fire_primary = hold);
            if range.get::<VehicleState>(gun).overheated {
                hot_after.get_or_insert(time);
            }
        });
        let hot = hot_after.unwrap_or_else(|| panic!("{primary:?} never overheats"));
        println!("{primary:?} overheats after {hot:.1} s");
        assert!(hot > 1.5, "{primary:?} overheats after {hot} s");
    }
}

#[test]
fn a_cannon_shell_comes_down_where_the_gun_points() {
    for (shell, distances) in [
        (Shell::Thimble, [40.0, 120.0, 220.0]),
        (Shell::BigGulch, [30.0, 90.0, 160.0]),
        (Shell::Dustmite, [25.0, 70.0, 120.0]),
    ] {
        for distance in distances {
            let mut range = Range::new();
            let gun = range.car(0, armed(shell, P::Mortar, S::CapMines), HERE, 0.0);
            let target = range.stock(1, Shell::Slabside, ahead(distance), FRAC_PI_2);
            settle(&mut range, gun, target);
            shoot(&mut range, gun, target, 0.1);
            range.run(2.5);
            let lost = range.lost(target);
            println!("{shell:?} at {distance}: {lost:.1}");
            assert!(lost > 15.0, "{shell:?} missed at {distance}: {lost}");
            assert_eq!(range.count::<Projectile>(), 0);
        }
    }
}

#[test]
fn a_blast_fades_with_distance_and_behind_cover() {
    let mut range = Range::new();
    let gun = range.car(0, armed(Shell::Thimble, P::Mortar, S::EmpShock), HERE, 0.0);
    let hit = range.stock(1, Shell::Slabside, ahead(80.0), FRAC_PI_2);
    // Both 5 units from the side that is hit, one of them behind a wall.
    let near = range.stock(2, Shell::Brickhouse, Vec3::new(9.0, 0.2, -72.0), 0.0);
    let hidden = range.stock(3, Shell::Brickhouse, Vec3::new(-9.0, 0.2, -72.0), 0.0);
    range.wall(Vec3::new(-5.0, 4.0, -72.0), Vec3::new(1.0, 8.0, 12.0));
    let far = range.stock(4, Shell::Brickhouse, Vec3::new(30.0, 0.2, -76.0), 0.0);
    settle(&mut range, gun, hit);
    shoot(&mut range, gun, hit, 0.1);
    range.run(1.0);
    let lost = [hit, near, hidden, far].map(|c| range.lost(c));
    println!("hit, near, behind a wall, far: {lost:.1?}");
    assert!(lost[0] > lost[1] && lost[1] > lost[2] && lost[3] == 0.0);
}

#[test]
fn recoil_pushes_light_cars_back_and_flips_nobody() {
    for shell in Shell::ALL {
        let mut range = Range::new();
        let gun = range.car(0, armed(shell, P::Mortar, S::CapMines), HERE, 0.0);
        range.run(1.0);
        let start = range.position(gun);
        let mut lowest: f32 = 1.0;
        // Across the car, where it is narrowest, and slightly up.
        range.run_with(6.0, |range, _| {
            range.drive(gun, |i| {
                i.aim_yaw = -FRAC_PI_2;
                i.aim_pitch = 0.1;
                i.fire_primary = true;
            });
            lowest = lowest.min(range.upright(gun));
        });
        let moved = range.position(gun).distance(start);
        println!("{shell:?}: leans to {lowest:.2}, moved {moved:.1}");
        assert!(lowest > 0.75, "{shell:?} tips over: {lowest}");
    }
}

#[test]
fn the_rail_charges_pierces_light_cover_and_jumps_to_a_second_car() {
    let mut range = Range::new();
    let gun = range.car(
        0,
        armed(Shell::Skiff, P::RailZapper, S::CapMines),
        HERE,
        0.0,
    );
    let block = range.block(Vec3::new(0.0, 3.0, -30.0), 6.0, 10.0, 25.0);
    let first = range.stock(1, Shell::Thimble, ahead(70.0), FRAC_PI_2);
    let second = range.stock(2, Shell::Brickhouse, Vec3::new(14.0, 0.2, -76.0), 0.0);
    settle(&mut range, gun, first);
    // Tapping does nothing.
    assert_eq!(shoot(&mut range, gun, first, 0.2), 0.0);
    range.run(0.5);
    assert_eq!(range.lost(first), 0.0);
    shoot(&mut range, gun, first, 1.2);
    range.run(0.1);
    let lost = [range.lost(first), range.lost(second)];
    println!("rail: tank {:.1}, second car {:.1}", lost[0], lost[1]);
    assert!(lost[0] > 25.0 && lost[1] > 5.0);
    let left = range.get::<core_sim::arena::Destructible>(block).hit_points;
    assert_eq!(left, 0.0, "the block on the way breaks");
}

#[test]
fn a_flame_keeps_burning_and_lights_oil() {
    let mut range = Range::new();
    let torch = range.car(0, armed(Shell::Zipline, P::Torch, S::CapMines), HERE, 0.0);
    let victim = range.stock(1, Shell::Brickhouse, ahead(16.0), FRAC_PI_2);
    settle(&mut range, torch, victim);
    let direct = shoot(&mut range, torch, victim, 0.5);
    assert!(range.get::<Status>(victim).burning > 1.0);
    let before = range.lost(victim);
    range.run(3.5);
    let after = range.lost(victim) - before;
    println!("torch: {direct:.1} in 0.5 s, then {after:.1} from burning");
    assert!(direct > 5.0 && after > 5.0);
    assert_eq!(range.get::<Status>(victim).burning, 0.0, "it goes out");
    let cues = range.cues();
    let started = cues.iter().filter(|c| matches!(c, FxCue::Fired { .. }));
    assert_eq!(started.count(), 1, "one cue for a long flame");
}

/// Puts a car into the air and keeps it there.
fn hang(range: &mut Range, car: Entity, at: Vec3) {
    range.change::<Position>(car, |p| p.0 = at);
    range.change::<LinearVelocity>(car, |v| v.0 = Vec3::ZERO);
    range.change::<AngularVelocity>(car, |v| v.0 = Vec3::ZERO);
}

#[test]
fn a_blade_flies_falls_and_only_then_rolls() {
    let mut range = Range::new();
    let build = armed(Shell::BigGulch, P::SawLauncher, S::CapMines);
    let gun = range.car(0, build, HERE, 0.0);
    range.run(1.0);
    let mut path = Vec::new();
    range.run_with(3.0, |range, time| {
        // Level, close above the floor: nothing may pull it down there.
        range.drive(gun, |i| {
            i.look_along(Vec3::new(0.0, 0.02, -1.0));
            i.fire_primary = time < 0.9;
        });
        for (entity, blade) in range.all::<Projectile>() {
            path.push((
                range.position(entity),
                range.velocity(entity),
                blade.grounded,
            ));
        }
    });
    let landed = path.iter().position(|p| p.2).expect("it comes down");
    let (start, touch) = (path[0].0, path[landed].0);
    let flown = start.z - touch.z;
    println!("flies {flown:.0} units, from {:.1} high", start.y);
    assert!(flown > 150.0, "only {flown}");
    assert!(
        path[landed / 2].0.y > touch.y + 0.8,
        "it is in the air half way"
    );
    assert!(path[..landed].iter().all(|p| p.1.length() > 470.0));
    let rolling = path[landed + 20];
    assert!(
        rolling.2 && (rolling.0.y - touch.y).abs() < 0.3,
        "then it rolls"
    );
}

#[test]
fn a_charge_buys_distance_and_no_damage() {
    // How far a level blade flies from 20 units up, and what it does to somebody close by.
    let shot = |held: f32| {
        let mut range = Range::new();
        let build = armed(Shell::BigGulch, P::SawLauncher, S::CapMines);
        let gun = range.car(0, build.clone(), HERE, 0.0);
        let near = range.car(1, build, Vec3::X * 200.0, 0.0);
        let target = range.stock(
            2,
            Shell::Brickhouse,
            Vec3::X * 200.0 + ahead(30.0),
            FRAC_PI_2,
        );
        range.run(1.0);
        let mut landed = None;
        range.run_with(3.5, |range, time| {
            hang(range, gun, HERE + Vec3::Y * 20.0);
            let middle = range.center(target);
            range.look_at(near, middle);
            range.drive(gun, |i| i.look_along(Vec3::NEG_Z));
            for car in [gun, near] {
                range.drive(car, |i| i.fire_primary = time > 0.5 && time < 0.5 + held);
            }
            for (entity, blade) in range.all::<Projectile>() {
                let at = range.position(entity);
                if blade.grounded && blade.owner == SlotId(0) && landed.is_none() {
                    landed = Some(HERE.z - at.z);
                }
            }
        });
        (landed.expect("it comes down"), range.lost(target))
    };
    let ((tap, light), (full, heavy)) = (shot(0.05), shot(1.0));
    println!("tap {tap:.0} units and {light:.1}, full {full:.0} units and {heavy:.1}");
    assert!(tap > 180.0 && full > 420.0, "the room is 480 wide");
    assert!(light > 10.0 && (light - heavy).abs() < 1.5);
}

#[test]
fn blades_meet_cars_in_the_air_and_from_the_air() {
    // From the ground up, from the air down, and from the air at somebody else in the air.
    for (from, to) in [(0.0, 45.0), (45.0, 0.0), (60.0, 70.0)] {
        let mut range = Range::new();
        let build = armed(Shell::BigGulch, P::SawLauncher, S::CapMines);
        let gun = range.car(0, build, HERE, 0.0);
        let target = range.stock(1, Shell::Brickhouse, ahead(60.0), FRAC_PI_2);
        range.run(1.0);
        let (mine, theirs) = (HERE + Vec3::Y * from, ahead(60.0) + Vec3::Y * to);
        range.run_with(2.0, |range, time| {
            for (car, at, high) in [(gun, mine, from), (target, theirs, to)] {
                if high > 0.0 {
                    hang(range, car, at);
                    range.change::<VehicleState>(car, |s| s.leap.flying = true);
                }
            }
            let muzzle = range.position(gun) + Vec3::Y * 4.0;
            let shell = Shell::BigGulch;
            let point = aim_point(
                P::SawLauncher,
                shell,
                1.0,
                muzzle,
                range.center(target),
                Vec3::ZERO,
            );
            range.look_at(gun, point);
            range.drive(gun, |i| i.fire_primary = time < 1.0);
        });
        let lost = range.lost(target);
        println!("from {from} to {to}: {lost:.1}");
        assert!(lost > 8.0, "missed from {from} to {to}");
    }
}

#[test]
fn a_saw_bounces_off_walls_and_spares_its_owner() {
    let mut range = Range::new();
    let gun = range.car(
        0,
        armed(Shell::Forkful, P::SawLauncher, S::CapMines),
        HERE,
        0.0,
    );
    // A corner: the target cannot be seen from the gun.
    range.wall(Vec3::new(10.0, 5.0, -45.0), Vec3::new(30.0, 10.0, 2.0));
    range.wall(Vec3::new(-60.0, 5.0, -70.0), Vec3::new(2.0, 10.0, 200.0));
    range.run(1.0);
    range.cues();
    let mut lowest = f32::INFINITY;
    let mut bounces = 0;
    range.run_with(6.0, |range, time| {
        range.drive(gun, |i| {
            i.look_along(Vec3::new(-1.0, 0.0, -0.8));
            i.fire_primary = time > 0.6 && time < 0.7;
        });
        for (entity, blade) in range.all::<Projectile>() {
            bounces = bounces.max(blade.bounces);
            lowest = lowest.min(range.position(entity).y);
        }
    });
    println!("saw: {bounces} bounces, lowest {lowest:.2}");
    assert!(bounces >= 1);
    assert!(lowest > 0.6, "it sinks into the ground: {lowest}");
    assert_eq!(range.lost(gun), 0.0);
    assert_eq!(range.count::<Projectile>(), 0, "it wears out");
}

#[test]
fn nothing_flies_through_a_thin_wall() {
    for primary in P::ALL {
        let mut range = Range::new();
        let gun = range.car(
            0,
            armed(Shell::Thimble, primary, S::HomingMissiles),
            HERE,
            0.0,
        );
        let target = range.stock(1, Shell::Slabside, ahead(22.0), FRAC_PI_2);
        range.wall(Vec3::new(0.0, 10.0, -14.0), Vec3::new(200.0, 20.0, 0.1));
        settle(&mut range, gun, target);
        range.run_with(4.0, |range, time| {
            let point = range.center(target);
            range.look_at(gun, point);
            range.drive(gun, |i| {
                i.fire_primary = (time % 1.6) < 1.4;
                i.fire_secondary = true;
            });
        });
        assert_eq!(range.lost(target), 0.0, "{primary:?}");
    }
}

#[test]
fn missiles_need_a_lock_and_then_follow_a_moving_car() {
    let mut range = Range::new();
    let rack = range.car(
        0,
        armed(Shell::Brickhouse, P::NailGatling, S::HomingMissiles),
        HERE,
        0.0,
    );
    let runner = range.stock(
        1,
        Shell::Nightshift,
        Vec3::new(-60.0, 0.2, -90.0),
        -FRAC_PI_2,
    );
    range.run(0.3);
    range.cues();
    let mut locked_after = None;
    range.run_with(4.5, |range, time| {
        let point = range.center(runner);
        range.look_at(rack, point);
        range.drive(runner, |i| i.throttle = 0.8);
        let item = *range.get::<SecondaryState>(rack);
        if item.lock_progress >= 1.0 {
            locked_after.get_or_insert(time);
            assert_eq!(item.lock, Some(SlotId(1)));
        }
        range.drive(rack, |i| {
            i.fire_secondary = locked_after.is_some() && time < 2.4
        });
    });
    let locked = locked_after.expect("never locks on");
    let fired = 4 - range.get::<SecondaryState>(rack).ammo;
    let lost = range.lost(runner);
    println!("locked after {locked:.2} s, {fired} missiles, {lost:.1} damage");
    assert!((0.6..1.2).contains(&locked));
    assert!(fired >= 2 && lost > 15.0, "{fired} missiles did {lost}");
    let cues = range.cues();
    assert!(cues.iter().any(|c| matches!(c, FxCue::LockOn { .. })));
}

#[test]
fn a_wall_in_between_saves_the_target_from_missiles() {
    let mut range = Range::new();
    let rack = range.car(
        0,
        armed(Shell::Brickhouse, P::NailGatling, S::HomingMissiles),
        HERE,
        0.0,
    );
    let target = range.stock(1, Shell::Slabside, ahead(120.0), FRAC_PI_2);
    range.run_with(1.3, |range, _| {
        let point = range.center(target);
        range.look_at(rack, point);
    });
    range.drive(rack, |i| i.fire_secondary = true);
    range.run(0.15);
    range.drive(rack, |i| i.fire_secondary = false);
    range.wall(Vec3::new(0.0, 20.0, -100.0), Vec3::new(200.0, 40.0, 2.0));
    range.run(3.5);
    assert_eq!(range.lost(target), 0.0);
    assert_eq!(range.count::<Projectile>(), 0);
}

#[test]
fn mines_arm_beep_and_go_off_under_somebody_else() {
    let mut range = Range::new();
    let layer = range.car(
        0,
        armed(Shell::Dustmite, P::NailGatling, S::CapMines),
        HERE,
        0.0,
    );
    range.run(0.5);
    range.drive(layer, |i| i.fire_secondary = true);
    range.run(0.1);
    range.drive(layer, |i| i.fire_secondary = false);
    range.run(2.0);
    let mines = range.all::<Projectile>();
    assert_eq!(mines.len(), 1);
    assert!(mines[0].1.armed && mines[0].1.grounded, "{:?}", mines[0].1);
    assert_eq!(range.lost(layer), 0.0, "it knows its owner");
    let mine = range.position(mines[0].0);
    let victim = range.stock(
        1,
        Shell::Brickhouse,
        mine + Vec3::new(50.0, 0.2, 0.0),
        FRAC_PI_2,
    );
    range.cues();
    range.run_with(3.0, |range, _| range.drive(victim, |i| i.throttle = 0.6));
    let cues = range.cues();
    let beeps = cues
        .iter()
        .filter(|c| matches!(c, FxCue::MineBeep { .. }))
        .count();
    println!("mine: {beeps} beeps, {:.1} damage", range.lost(victim));
    assert!(beeps >= 1 && range.lost(victim) > 8.0);
    assert_eq!(range.count::<Projectile>(), 0);
}

#[test]
fn one_mine_sets_off_the_next() {
    let mut range = Range::new();
    let layer = range.car(
        0,
        armed(Shell::Dustmite, P::NailGatling, S::CapMines),
        HERE,
        0.0,
    );
    range.run(0.5);
    // Four mines in a row, a car length apart.
    range.run_with(3.6, |range, _| {
        range.drive(layer, |i| {
            i.throttle = 0.12;
            i.fire_secondary = true;
        });
    });
    range.drive(layer, |i| *i = DriveInput::default());
    range.run(1.5);
    let laid = range.count::<Projectile>();
    assert!(laid >= 3, "{laid}");
    let last = range.all::<Projectile>()[0].0;
    let at = range.position(last);
    range.cues();
    range.stock(1, Shell::Slabside, at + Vec3::new(3.0, 0.3, 0.0), 0.0);
    range.run(2.5);
    let bangs = range
        .cues()
        .iter()
        .filter(|c| matches!(c, FxCue::Explosion { .. }))
        .count();
    println!("{laid} mines, {bangs} explosions");
    assert!(bangs >= 2);
}

/// Lays a puddle behind a parked car and returns where it is.
fn puddle(range: &mut Range, slot: u8, item: SecondaryWeapon, at: Vec3) -> (Entity, Vec3) {
    let sprayer = range.car(slot, armed(Shell::Zipline, P::Torch, item), at, 0.0);
    range.run(0.5);
    range.drive(sprayer, |i| i.fire_secondary = true);
    range.run(0.1);
    range.drive(sprayer, |i| i.fire_secondary = false);
    range.run(1.0);
    let (patch, _) = range.all::<GroundPatch>()[0];
    (sprayer, range.position(patch))
}

#[test]
fn glue_slows_and_oil_burns() {
    let mut range = Range::new();
    let (_, glue) = puddle(&mut range, 0, S::GlueDispenser, HERE);
    let victim = range.stock(
        1,
        Shell::Brickhouse,
        glue + Vec3::new(60.0, 0.2, 0.0),
        FRAC_PI_2,
    );
    let mut glued: f32 = 0.0;
    range.run_with(2.5, |range, _| {
        range.drive(victim, |i| i.throttle = 1.0);
        glued = glued.max(range.get::<Status>(victim).glued);
    });
    assert!(glued > 0.2, "wheels in glue");

    let mut range = Range::new();
    let (torch, oil) = puddle(&mut range, 0, S::OilDispenser, HERE);
    let victim = range.stock(1, Shell::Brickhouse, oil + Vec3::Y * 0.2, 0.0);
    range.run(0.5);
    assert!(range.get::<Status>(victim).oiled > 0.0);
    assert_eq!(range.lost(victim), 0.0, "oil alone does not hurt");
    range.run_with(1.0, |range, _| {
        range.look_at(torch, oil);
        range.drive(torch, |i| i.fire_primary = true);
    });
    range.drive(torch, |i| i.fire_primary = false);
    let cues = range.cues();
    assert!(cues.iter().any(|c| matches!(c, FxCue::PatchIgnited { .. })));
    let before = range.lost(victim);
    range.run(2.0);
    let burned = range.lost(victim) - before;
    println!("2 s in burning oil: {burned:.1}");
    assert!(burned > 8.0);
}

#[test]
fn an_emp_stops_cars_and_missiles_but_not_twice_in_a_row() {
    let mut range = Range::new();
    let coil = range.car(
        0,
        armed(Shell::Nightshift, P::NailGatling, S::EmpShock),
        HERE,
        0.0,
    );
    let near = range.stock(1, Shell::Brickhouse, ahead(12.0), 0.0);
    let far = range.stock(2, Shell::Brickhouse, ahead(30.0), 0.0);
    let out = range.stock(3, Shell::Brickhouse, ahead(60.0), 0.0);
    range.run(0.5);
    range.drive(coil, |i| i.fire_secondary = true);
    range.run(0.05);
    range.drive(coil, |i| i.fire_secondary = false);
    let stuns = [near, far, out].map(|c| range.get::<Status>(c).emp);
    println!(
        "short circuit: near {:.2}, far {:.2}, outside {:.2}",
        stuns[0], stuns[1], stuns[2]
    );
    assert!(stuns[0] > stuns[1] && stuns[1] > 0.4 && stuns[2] == 0.0);
    range.run(2.5);
    assert_eq!(range.get::<Status>(near).emp, 0.0);
    // A second coil right after the first one.
    let other = range.car(
        4,
        armed(Shell::Nightshift, P::NailGatling, S::EmpShock),
        Vec3::new(14.0, 0.2, -12.0),
        0.0,
    );
    range.run(0.3);
    range.drive(other, |i| i.fire_secondary = true);
    range.run(0.05);
    let again = range.get::<Status>(near).emp;
    assert!(again < stuns[0] * 0.5, "stunned again for {again}");
}

#[test]
fn an_emp_switches_a_sentry_off_for_a_while() {
    let mut range = Range::new();
    let rig = range.car(
        0,
        armed(Shell::Longhaul, P::NailGatling, S::SentryTrailer),
        HERE,
        0.0,
    );
    let coil = range.car(
        1,
        armed(Shell::Nightshift, P::NailGatling, S::EmpShock),
        Vec3::new(20.0, 0.2, 14.0),
        0.0,
    );
    range.run(0.4);
    range.drive(rig, |i| i.fire_secondary = true);
    range.run(2.5);
    let before = range.lost(coil);
    assert!(before > 2.0, "the sentry shoots: {before}");
    range.drive(coil, |i| i.fire_secondary = true);
    range.run(0.2);
    let (_, sentry) = range.all::<Sentry>()[0];
    assert!(sentry.disabled > 2.0, "{sentry:?}");
    let quiet = range.lost(coil);
    range.run(2.0);
    assert_eq!(range.lost(coil), quiet, "a dead gun does not shoot");
    range.run(3.0);
    assert!(range.lost(coil) > quiet, "it wakes up again");
}

#[test]
fn a_sentry_stands_in_the_way_of_cars() {
    let mut range = Range::new();
    let rig = range.car(
        0,
        armed(Shell::Longhaul, P::NailGatling, S::SentryTrailer),
        HERE,
        0.0,
    );
    range.run(0.4);
    range.drive(rig, |i| i.fire_secondary = true);
    range.run(1.0);
    let (sentry, _) = range.all::<Sentry>()[0];
    let stands = range.position(sentry);
    // Comes from the side and drives straight at it.
    let start = stands + Vec3::X * 60.0;
    let car = range.stock(1, Shell::Brickhouse, start, FRAC_PI_2);
    range.run_with(2.6, |range, _| range.drive(car, |i| i.throttle = 1.0));
    let past = range.position(car).x - stands.x;
    let pushed = range.all::<Sentry>().len() == 1 && range.position(sentry).distance(stands) > 0.5;
    println!("car {past:.1} units from the sentry, pushed: {pushed}");
    assert!(pushed || range.all::<Sentry>().is_empty(), "drove through");
}

#[test]
fn optional_teams_protect_their_own() {
    use core_sim::modes::Combatant;
    let mut range = Range::new();
    let config = MatchConfig {
        teams: true,
        friendly_fire: false,
        ..MatchConfig::for_mode(GameMode::KingOfTheDresser)
    };
    range.app.insert_resource(config);
    for (slot, team) in [(0, 1), (1, 1), (2, 0)] {
        range.app.world_mut().spawn(Combatant {
            slot: SlotId(slot),
            name: format!("Seat {slot}"),
            team,
            bot: None,
        });
    }
    let shooter = range.stock(0, Shell::Dustmite, HERE, 0.0);
    let mate = range.stock(1, Shell::Brickhouse, ahead(25.0), 0.0);
    range.look_at(shooter, range.center(mate));
    range.drive(shooter, |i| i.fire_primary = true);
    range.run(2.0);
    assert_eq!(range.lost(mate), 0.0);
    let enemy = range.stock(2, Shell::Brickhouse, Vec3::new(25.0, 0.2, 0.0), 0.0);
    range.run(0.1);
    range.look_at(shooter, range.center(enemy));
    range.run(2.0);
    assert!(range.lost(enemy) > 5.0);
}

#[test]
fn the_plow_shoves_whoever_is_in_front() {
    let mut range = Range::new();
    let plow = range.car(
        0,
        armed(Shell::BigGulch, P::SawLauncher, S::RamPlow),
        HERE,
        0.0,
    );
    let victim = range.stock(1, Shell::Brickhouse, ahead(12.0), 0.0);
    range.run(0.5);
    let start = range.position(victim);
    range.drive(plow, |i| i.fire_secondary = true);
    range.run(1.0);
    let moved = range.position(victim).distance(start);
    println!("shoved {moved:.1} units, {:.1} damage", range.lost(victim));
    assert!(moved > 8.0 && range.lost(victim) > 2.0);
    assert!(
        range.get::<SecondaryState>(plow).ammo > 0,
        "it never runs out"
    );
}

#[test]
fn a_dropped_trailer_shoots_on_its_own_and_can_be_destroyed() {
    let mut range = Range::new();
    let rig = range.stock(0, Shell::Longhaul, HERE, 0.0);
    let target = range.stock(1, Shell::Brickhouse, Vec3::new(40.0, 0.2, 20.0), 0.0);
    range.run(0.5);
    range.drive(rig, |i| i.action = true);
    range.run(0.1);
    range.drive(rig, |i| i.action = false);
    assert_eq!(range.count::<Sentry>(), 1);
    range.run(4.0);
    let lost = range.lost(target);
    println!("sentry: {lost:.1} in 4 s");
    assert!(lost > 5.0);
    assert_eq!(range.lost(rig), 0.0);
    // Somebody shoots back.
    let (sentry, _) = range.all::<Sentry>()[0];
    let at = range.position(sentry);
    let avenger = range.car(
        2,
        armed(Shell::Thimble, P::Mortar, S::EmpShock),
        at + Vec3::new(0.0, 0.2, 60.0),
        0.0,
    );
    range.run_with(8.0, |range, _| {
        range.look_at(avenger, at + Vec3::Y * 1.5);
        range.drive(avenger, |i| i.fire_primary = true);
    });
    assert_eq!(range.count::<Sentry>(), 0, "shot apart");
}

/// Drives one car into another and returns the hit points both lost.
fn ram(attacker: Shell, victim: Shell, victim_yaw: f32) -> (f32, f32, Range, Entity) {
    let mut range = Range::new();
    let a = range.stock(0, attacker, HERE, 0.0);
    let b = range.stock(1, victim, ahead(45.0), victim_yaw);
    range.run_with(3.0, |range, _| {
        range.drive(a, |i| i.throttle = 1.0);
    });
    let lost = (range.lost(a), range.lost(b));
    println!(
        "{attacker:?} into {victim:?}: {:.1} and {:.1}",
        lost.0, lost.1
    );
    (lost.0, lost.1, range, b)
}

#[test]
fn heavy_cars_flatten_light_ones() {
    let (own, victim, mut range, buggy) = ram(Shell::Thimble, Shell::Dustmite, FRAC_PI_2);
    assert!(victim > 50.0 && own < 5.0, "{own} and {victim}");
    let cues = range.cues();
    assert!(cues.iter().any(|c| matches!(c, FxCue::Crushed { .. })));
    let _ = buggy;

    // The same crash the other way round: the buggy is the one that breaks.
    let (own, victim, ..) = ram(Shell::Dustmite, Shell::Thimble, FRAC_PI_2);
    assert!(own > victim * 2.0 && own < 40.0, "{own} and {victim}");
}

#[test]
fn a_big_rig_throws_what_it_hits() {
    let (own, victim, mut range, _) = ram(Shell::Longhaul, Shell::Brickhouse, FRAC_PI_2);
    assert!(victim > 40.0 && own < victim * 0.2);
    assert!(
        range
            .cues()
            .iter()
            .any(|c| matches!(c, FxCue::Crushed { .. }))
    );
}

#[test]
fn leaning_on_somebody_is_free() {
    let mut range = Range::new();
    let a = range.stock(0, Shell::Thimble, HERE, 0.0);
    let b = range.stock(1, Shell::Brickhouse, ahead(8.6), 0.0);
    range.run_with(4.0, |range, _| {
        range.drive(a, |i| i.throttle = 0.5);
    });
    assert!(
        range.position(b).z < -12.0,
        "it pushes: {}",
        range.position(b)
    );
    assert_eq!((range.lost(a), range.lost(b)), (0.0, 0.0));
}

#[test]
fn parts_come_off_with_what_hangs_on_them_and_a_repair_brings_them_back() {
    let mut range = Range::new();
    let car = range.car(
        0,
        armed(Shell::Longhaul, P::NailGatling, S::EmpShock),
        HERE,
        0.0,
    );
    range.run(0.5);
    range.cues();
    // Beside the coil, on the bumper itself.
    let nose = range.position(car) + Vec3::new(1.4, 1.5, -5.6);
    let max = range.get::<Health>(car).max;
    for _ in 0..3 {
        range.app.world_mut().write_message(DealDamage {
            target: car,
            from: Some(SlotId(3)),
            source: DamageSource::Primary(P::NailGatling),
            amount: max * 0.3,
            point: nose,
            direction: Vec3::Z,
        });
        range.run(0.1);
    }
    let parts = *range.get::<Parts>(car);
    assert!(parts.is_lost(PartId::FrontBumper), "{parts:?}");
    assert!(
        parts.is_lost(PartId::Secondary),
        "the coil was bolted to it"
    );
    let lost: Vec<_> = range
        .cues()
        .into_iter()
        .filter(|c| matches!(c, FxCue::PartLost { .. }))
        .collect();
    assert_eq!(lost.len(), 2);
    range.drive(car, |i| i.fire_secondary = true);
    range.run(0.2);
    assert_eq!(
        range.get::<SecondaryState>(car).ammo,
        2,
        "nothing left to fire"
    );
    // The pad lies in front of the nose, well away from the middle of the truck.
    range.app.world_mut().spawn((
        Pickup {
            kind: PickupKind::Repair,
            pad: 0,
            air: false,
            cooldown: 0.5,
        },
        Transform::from_xyz(0.0, 0.5, -7.0),
    ));
    range.run(1.0);
    assert_eq!(range.get::<Parts>(car).lost, 0);
    let cues = range.cues();
    assert!(cues.iter().any(|c| matches!(c, FxCue::PickupReady { .. })));
    assert!(cues.iter().any(|c| matches!(c, FxCue::PickedUp { .. })));
}

#[test]
fn a_spawn_shield_ends_with_the_first_shot_and_a_star_does_not() {
    for (star, expect) in [(false, 0.0), (true, 1.0)] {
        let mut range = Range::new();
        let car = range.stock(0, Shell::Nightshift, HERE, 0.0);
        range.change::<Status>(car, |s| {
            s.shielded = 5.0;
            s.star = star;
        });
        range.run(0.2);
        assert!(range.get::<Status>(car).shielded > 4.0);
        range.drive(car, |i| i.fire_primary = true);
        range.run(1.0);
        let left = range.get::<Status>(car).shielded;
        assert!((left > 0.0) == (expect > 0.0), "star {star}: {left}");
    }
}

#[test]
fn the_number_of_projectiles_is_limited() {
    let mut range = Range::new();
    for i in 0..400 {
        let mut mine = Projectile::new(ProjectileKind::Shell, SlotId(0), 1.0);
        mine.age = i as f32 * 0.001;
        range.app.world_mut().spawn((
            mine,
            RigidBody::Kinematic,
            Transform::from_xyz(i as f32, 500.0, 0.0),
        ));
    }
    range.run(0.1);
    assert!(range.count::<Projectile>() <= core_sim::combat::PROJECTILE_CAP);
}

#[test]
fn a_fight_replays_exactly() {
    let fight = || {
        let mut range = Range::new();
        let cars = [
            range.stock(0, Shell::Brickhouse, HERE, 0.0),
            range.stock(1, Shell::Longhaul, ahead(70.0), PI),
            range.stock(2, Shell::Dustmite, Vec3::new(40.0, 0.2, -30.0), FRAC_PI_2),
            range.stock(3, Shell::Forkful, Vec3::new(-40.0, 0.2, -30.0), -FRAC_PI_2),
        ];
        range.run_with(6.0, |range, time| {
            for (i, car) in cars.into_iter().enumerate() {
                let next = cars[(i + 1) % 4];
                if !range.alive(car) || !range.alive(next) {
                    continue;
                }
                let target = range.center(next);
                range.look_at(car, target);
                range.drive(car, |input| {
                    input.throttle = 0.6;
                    input.steer = (time + i as f32).sin();
                    input.fire_primary = (time % 1.6) < 1.4;
                    input.fire_secondary = (time % 2.0) < 1.0;
                });
            }
        });
        cars.map(|c| (range.alive(c).then(|| range.position(c)), range.lost(c)))
    };
    let (a, b) = (fight(), fight());
    assert_eq!(a, b);
    assert!(a.iter().any(|(_, lost)| *lost > 0.0), "nobody was hit");
    println!("{a:?}");
}

#[test]
fn hits_name_the_shooter_and_the_part() {
    let mut range = Range::new();
    let gun = range.stock(0, Shell::Nightshift, HERE, 0.0);
    let target = range.stock(1, Shell::Slabside, ahead(30.0), FRAC_PI_2);
    settle(&mut range, gun, target);
    let lost = shoot(&mut range, gun, target, 1.5);
    let cues = range.cues();
    assert!(hits(&cues, 1) > 5);
    let total: f32 = cues
        .iter()
        .filter_map(|c| match c {
            FxCue::Hit { by, amount, .. } if *by == Some(SlotId(0)) => Some(*amount),
            _ => None,
        })
        .sum();
    assert!(
        (total - lost).abs() < 0.01,
        "cues add up: {total} and {lost}"
    );
}

/// What a car does with its trigger held for four seconds at somebody close by, plain and supercharged.
fn worth(primary: P, secondary: S, gun: bool) -> [f32; 2] {
    [false, true].map(|supercharged| {
        let mut range = Range::new();
        let me = range.car(0, armed(Shell::Longhaul, primary, secondary), HERE, 0.0);
        let far = match secondary {
            _ if gun => 20.0,
            S::HomingMissiles => 80.0,
            _ => 14.0,
        };
        let way = match secondary {
            // These are left behind.
            S::CapMines | S::GlueDispenser | S::OilDispenser if !gun => -1.0,
            _ => 1.0,
        };
        let foe = range.stock(
            1,
            Shell::Bulwark,
            HERE + (ahead(far) - HERE) * way,
            FRAC_PI_2,
        );
        range.run(1.0);
        for car in [me, foe] {
            range.change::<Health>(car, |h| (h.max, h.current) = (9.0e4, 9.0e4));
        }
        range.run_with(5.0, |range, time| {
            if supercharged {
                range.change::<Status>(me, |s| {
                    if gun {
                        s.super_gun = 5.0;
                    } else {
                        s.super_item = 5.0;
                    }
                });
            }
            let point = range.center(foe);
            range.look_at(me, point);
            let down = if primary.charges() {
                time % 1.0 < 0.9
            } else {
                true
            };
            range.drive(me, |i| {
                if gun {
                    i.fire_primary = down;
                } else {
                    i.fire_secondary = time % 0.2 < 0.1;
                }
            });
        });
        range.run(2.5);
        range.lost(foe)
    })
}

#[test]
fn a_supercharger_makes_every_main_weapon_much_stronger() {
    for primary in P::ALL {
        let [plain, more] = worth(primary, S::HomingMissiles, true);
        println!("{primary:?}: {plain:.0} and supercharged {more:.0}");
        assert!(more > plain * 1.6, "{primary:?}: {plain} and {more}");
    }
}

#[test]
fn a_supercharger_makes_the_items_much_stronger() {
    for item in [S::HomingMissiles, S::CapMines, S::EmpShock, S::RamPlow] {
        let [plain, more] = worth(P::NailGatling, item, false);
        println!("{item:?}: {plain:.0} and supercharged {more:.0}");
        assert!(more > plain * 1.6, "{item:?}: {plain} and {more}");
    }
}
