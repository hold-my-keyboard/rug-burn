//! Window-less checks of the rules around the weapons: who gets the credit, what friends and races
//! change, what cover is worth, what goes with a lost part. The weapons themselves are in
//! `combat.rs`.

use crate::support;

use bevy::prelude::*;
use core_sim::combat::{Afflict, Affliction};
use core_sim::prelude::*;
use std::f32::consts::FRAC_PI_2;
use support::{Range, armed};

use PrimaryWeapon as P;
use SecondaryWeapon as S;

const HERE: Vec3 = Vec3::new(0.0, 0.2, 0.0);

/// A place straight ahead at this distance.
fn ahead(distance: f32) -> Vec3 {
    Vec3::new(0.0, 0.2, -distance)
}

/// Hits a car once, from its left side.
fn strike(range: &mut Range, target: Entity, from: Option<u8>, source: DamageSource, amount: f32) {
    let point = range.center(target);
    range.app.world_mut().write_message(DealDamage {
        target,
        from: from.map(SlotId),
        source,
        amount,
        point,
        direction: Vec3::X,
    });
}

/// Who got the credit for the wreck since the last look at the cues.
fn credit(range: &mut Range) -> Option<SlotId> {
    let by = range.cues().into_iter().find_map(|cue| match cue {
        FxCue::Wrecked { by, .. } => Some(by),
        _ => None,
    });
    by.expect("nobody was wrecked")
}

/// A match in which these seats play in one team.
fn mates(range: &mut Range, slots: &[u8]) {
    range.app.insert_resource(MatchConfig {
        teams: true,
        friendly_fire: false,
        ..MatchConfig::for_mode(GameMode::KingOfTheDresser)
    });
    for slot in slots {
        range.app.world_mut().spawn(Combatant {
            slot: SlotId(*slot),
            name: format!("Seat {slot}"),
            team: 1,
            bot: None,
        });
    }
}

#[test]
fn a_deadly_fall_counts_for_whoever_hit_last_but_only_for_a_while() {
    // The car tumbles down the furniture in steps. Its own falls must not keep the credit alive.
    for (pause, expect) in [(1.0, Some(SlotId(1))), (4.0, None)] {
        let mut range = Range::new();
        let car = range.stock(0, Shell::Brickhouse, HERE, 0.0);
        range.run(0.5);
        let nails = DamageSource::Primary(P::NailGatling);
        strike(&mut range, car, Some(1), nails, 10.0);
        range.run(pause);
        strike(&mut range, car, None, DamageSource::Fall, 10.0);
        range.run(pause);
        strike(&mut range, car, None, DamageSource::Fall, 1000.0);
        range.run(0.1);
        assert_eq!(credit(&mut range), expect, "two falls, {pause} s apart");
    }
}

#[test]
fn whoever_lays_the_glue_gets_the_credit_too() {
    for (shell, expect) in [
        (Shell::Brickhouse, Some(SlotId(1))),
        // It floats over the glue: nothing happened to it.
        (Shell::Skiff, None),
    ] {
        let mut range = Range::new();
        let car = range.stock(0, shell, HERE, 0.0);
        range.run(0.5);
        range.app.world_mut().write_message(Afflict {
            target: car,
            by: Some(SlotId(1)),
            what: Affliction::Glue(1.0),
        });
        range.run(0.5);
        strike(&mut range, car, None, DamageSource::Fall, 1000.0);
        range.run(0.1);
        assert_eq!(credit(&mut range), expect, "{shell:?}");
    }
}

#[test]
fn in_a_race_the_others_only_disturb_but_the_road_is_as_hard_as_ever() {
    let lost = |mode: GameMode, from: Option<u8>, source: DamageSource| {
        let mut range = Range::new();
        range.app.insert_resource(MatchConfig::for_mode(mode));
        let car = range.stock(0, Shell::Brickhouse, HERE, 0.0);
        range.run(0.5);
        strike(&mut range, car, from, source, 20.0);
        range.run(0.1);
        range.lost(car)
    };
    let nails = DamageSource::Primary(P::NailGatling);
    let usual = lost(GameMode::Deathmatch, Some(1), nails);
    let race = lost(GameMode::RaceToKill, Some(1), nails);
    assert!(race > 0.0 && race < usual * 0.7, "{race} against {usual}");
    let usual = lost(GameMode::Deathmatch, None, DamageSource::Fall);
    let race = lost(GameMode::RaceToKill, None, DamageSource::Fall);
    assert_eq!(race, usual);
}

#[test]
fn friends_bump_into_each_other_but_flatten_nobody() {
    let mut range = Range::new();
    mates(&mut range, &[0, 1]);
    let truck = range.stock(0, Shell::Longhaul, HERE, 0.0);
    let mate = range.stock(1, Shell::Brickhouse, ahead(50.0), FRAC_PI_2);
    range.run_with(2.5, |range, _| range.drive(truck, |i| i.throttle = 1.0));
    let cues = range.cues();
    let met = |c: &FxCue| matches!(c, FxCue::Ram { b: Some(_), .. });
    assert!(cues.iter().any(met), "the truck missed");
    let flattened = |c: &FxCue| matches!(c, FxCue::Crushed { .. });
    assert!(!cues.iter().any(flattened));
    assert_eq!((range.lost(truck), range.lost(mate)), (0.0, 0.0));
}

#[test]
fn a_flame_does_not_reach_behind_a_wall() {
    let left = |wall: bool| {
        let mut range = Range::new();
        let torch = range.car(0, armed(Shell::Zipline, P::Torch, S::CapMines), HERE, 0.0);
        let at = Vec3::new(0.0, 2.0, -16.0);
        let block = range.block(at, 4.0, 6.0, 200.0);
        if wall {
            range.wall(Vec3::new(0.0, 5.0, -10.0), Vec3::new(30.0, 10.0, 0.5));
        }
        range.run_with(1.5, |range, time| {
            range.look_at(torch, at);
            range.drive(torch, |i| i.fire_primary = time > 0.4);
        });
        range.get::<Destructible>(block).hit_points
    };
    assert_eq!(left(true), 200.0, "the wall takes the heat");
    let burnt = left(false);
    assert!(burnt < 190.0, "nothing in between: {burnt}");
}

#[test]
fn a_missile_without_a_lock_flies_where_the_driver_looks() {
    let mut range = Range::new();
    let rack = range.car(
        0,
        armed(Shell::Brickhouse, P::NailGatling, S::HomingMissiles),
        HERE,
        0.0,
    );
    let target = range.stock(1, Shell::Slabside, ahead(120.0), FRAC_PI_2);
    // Much too short for a lock.
    range.run_with(0.4, |range, time| {
        let point = range.center(target);
        range.look_at(rack, point);
        range.drive(rack, |i| i.fire_secondary = time > 0.3);
    });
    range.drive(rack, |i| i.fire_secondary = false);
    let missiles = range.all::<Projectile>();
    assert_eq!(missiles.len(), 1);
    assert_eq!(missiles[0].1.target, None);
    range.run(2.5);
    let lost = range.lost(target);
    println!("missile without a lock: {lost:.1}");
    assert!(lost > 3.0, "it flew over the target: {lost}");
    assert_eq!(range.count::<Projectile>(), 0);
}

#[test]
fn a_lock_is_news_only_once() {
    let mut range = Range::new();
    let rack = range.car(
        0,
        armed(Shell::Brickhouse, P::NailGatling, S::HomingMissiles),
        HERE,
        0.0,
    );
    let target = range.stock(1, Shell::Slabside, ahead(60.0), FRAC_PI_2);
    range.run(0.3);
    range.cues();
    // Looks at the target or far aside, and counts the reports.
    let mut reports = |at_target: bool, seconds: f32| {
        range.run_with(seconds, |range, _| {
            let point = if at_target {
                range.center(target)
            } else {
                Vec3::new(90.0, 2.0, 0.0)
            };
            range.look_at(rack, point);
        });
        let locked = |c: &FxCue| matches!(c, FxCue::LockOn { .. });
        range.cues().into_iter().filter(locked).count()
    };
    assert_eq!(reports(true, 1.2), 1);
    // As if it drove past a table leg.
    assert_eq!(reports(false, 0.1), 0);
    assert_eq!(reports(true, 0.6), 0);
    // Really lost, then found again.
    assert_eq!(reports(false, 1.0), 0);
    assert_eq!(reports(true, 1.2), 1);
}

#[test]
fn a_sentry_waits_until_its_own_rig_is_out_of_the_line() {
    let mut range = Range::new();
    let rig = range.car(
        0,
        armed(Shell::Longhaul, P::NailGatling, S::SentryTrailer),
        HERE,
        0.0,
    );
    // The trailer stands behind the rig, the enemy in front of it.
    let target = range.stock(1, Shell::Brickhouse, ahead(40.0), FRAC_PI_2);
    range.run(0.5);
    range.drive(rig, |i| i.action = true);
    range.run(0.1);
    range.drive(rig, |i| i.action = false);
    range.run(4.0);
    assert_eq!(range.count::<Sentry>(), 1);
    assert_eq!(range.lost(rig), 0.0, "it shoots its own rig in the back");
    range.app.world_mut().despawn(rig);
    range.run(2.0);
    let lost = range.lost(target);
    println!("sentry with a free line: {lost:.1} in 2 s");
    assert!(lost > 2.0, "{lost}");
}

#[test]
fn overcharge_works_for_the_plow_as_well() {
    let shove = |overcharge: f32| {
        let mut range = Range::new();
        let plow = range.car(
            0,
            armed(Shell::BigGulch, P::SawLauncher, S::RamPlow),
            HERE,
            0.0,
        );
        range.stock(1, Shell::Brickhouse, ahead(12.0), 0.0);
        range.run(0.5);
        range.change::<Status>(plow, |s| s.overcharge = overcharge);
        range.cues();
        range.drive(plow, |i| i.fire_secondary = true);
        range.run(0.5);
        let blade = DamageSource::Secondary(S::RamPlow);
        let blow = range.cues().into_iter().find_map(|cue| match cue {
            FxCue::Hit { source, amount, .. } if source == blade => Some(amount),
            _ => None,
        });
        blow.expect("the blade met nobody")
    };
    let (plain, charged) = (shove(0.0), shove(5.0));
    let more = charged / plain;
    assert!((more - 1.5).abs() < 0.01, "{plain} and {charged}");
}

#[test]
fn the_rear_hub_of_a_truck_takes_both_tyres_with_it() {
    let mut range = Range::new();
    let car = range.car(
        0,
        armed(Shell::Longhaul, P::NailGatling, S::EmpShock),
        HERE,
        0.0,
    );
    range.run(0.5);
    range.cues();
    let max = range.get::<Health>(car).max;
    // Between the two rear axles on the left.
    let hub = range.position(car) + Vec3::new(-1.6, 0.76, 3.2);
    range.app.world_mut().write_message(DealDamage {
        target: car,
        from: Some(SlotId(3)),
        source: DamageSource::Hazard,
        amount: max * 0.4,
        point: hub,
        direction: Vec3::X,
    });
    range.run(0.1);
    assert!(range.get::<Parts>(car).is_lost(PartId::HubRearLeft));
    let popped = |c: &FxCue| matches!(c, FxCue::TirePopped { .. });
    assert_eq!(range.cues().into_iter().filter(popped).count(), 2);
    assert_eq!(range.get::<Status>(car).popped.count_ones(), 2);
}
