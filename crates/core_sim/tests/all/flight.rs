//! Jumping and flying, for all twelve cars on a flat floor without a window.
//!
//! `cargo test -p core_sim --test flight -- --nocapture` prints how high and how far each of them gets.

use crate::support;

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use support::Range;

const ME: u8 = 0;

fn ready(shell: Shell) -> (Range, Entity) {
    let mut range = Range::new();
    let car = range.stock(ME, shell, Vec3::ZERO, 0.0);
    range.run(0.6);
    (range, car)
}

fn state(range: &Range, car: Entity) -> VehicleState {
    *range.get::<VehicleState>(car)
}

/// How high the car gets when the key is down for this long.
fn jump(shell: Shell, held: f32) -> f32 {
    let (mut range, car) = ready(shell);
    let mut top = 0.0_f32;
    range.run_with(2.5, |range, t| {
        range.drive(car, |i| i.jump = t < held);
        top = top.max(range.position(car).y);
    });
    assert!(range.upright(car) > 0.97, "{shell:?} lands on its wheels");
    assert!(state(&range, car).grounded >= 2, "{shell:?} is down again");
    top
}

/// Looks somewhere, as a person does who steers the car through the air.
fn look(range: &mut Range, car: Entity, yaw: f32, pitch: f32) {
    range.drive(car, |i| {
        i.guide = true;
        (i.heading_yaw, i.heading_pitch) = (yaw, pitch);
    });
}

fn nose(range: &Range, car: Entity) -> Vec3 {
    range.get::<Rotation>(car).0 * Vec3::NEG_Z
}

/// One tank, flown by looking up: a run-up, a held jump and full boost until it is dry. Height, distance
/// over the floor from the jump to the landing, and seconds in the air.
fn flight(shell: Shell) -> [f32; 3] {
    let (mut range, car) = ready(shell);
    let (mut top, mut left, mut landed) = (0.0_f32, Vec3::ZERO, None);
    range.run_with(26.0, |range, t| {
        if t <= 1.0 {
            left = range.position(car);
        }
        look(range, car, 0.0, 0.75);
        range.drive(car, |i| {
            i.throttle = if t < 3.0 { 1.0 } else { 0.0 };
            i.boost = t > 1.12;
            i.jump = (1.0..1.4).contains(&t);
        });
        top = top.max(range.position(car).y);
        if t > 1.6 && state(range, car).grounded >= 2 && landed.is_none() {
            landed = Some((t, range.position(car)));
        }
    });
    let (t, at) = landed.unwrap_or_else(|| panic!("{shell:?} never came down"));
    assert!(range.alive(car), "{shell:?} survives its own landing");
    [top, (at - left).with_y(0.0).length(), t - 1.0]
}

#[test]
fn every_car_jumps_and_holding_the_key_jumps_higher() {
    for shell in Shell::ALL {
        let (tap, held) = (jump(shell, 0.03), jump(shell, 0.5));
        println!("{shell:?}: tap {tap:.1}, held {held:.1}");
        assert!((1.5..6.0).contains(&tap), "{shell:?} taps {tap}");
        assert!(held > tap * 1.6 && held < 14.0, "{shell:?} holds {held}");
    }
}

/// The bed is 52 high, the desk 75, the top of the dresser 84.
#[test]
fn one_tank_gets_every_car_onto_the_furniture() {
    let flights = Shell::ALL.map(|shell| (shell, flight(shell)));
    for (shell, [high, far, seconds]) in flights {
        println!("{shell:?}: {high:.0} high, {far:.0} far, {seconds:.1} s");
    }
    for (shell, [high, _, seconds]) in flights {
        let heavy = matches!(shell.class(), VehicleClass::BigRig | VehicleClass::Tank);
        let least = if heavy { 55.0 } else { 90.0 };
        assert!(high > least, "{shell:?} gets {high} high");
        assert!(seconds > 4.5, "{shell:?} is up for {seconds} s");
    }
}

#[test]
fn a_car_in_the_air_turns_to_where_the_driver_looks() {
    for shell in Shell::ALL {
        let (mut range, car) = ready(shell);
        range.change::<Position>(car, |p| p.0.y = 150.0);
        look(&mut range, car, 1.2, 0.6);
        range.run(1.4);
        let looks = range.get::<DriveInput>(car).heading();
        let off = nose(&range, car).angle_between(looks);
        assert!(off < 0.08, "{shell:?} is {off} off");
        assert!(range.upright(car) > 0.6);
        // The handbrake lets go of it: the view may go anywhere, the car keeps its line.
        range.drive(car, |i| i.handbrake = true);
        look(&mut range, car, -1.5, -0.8);
        range.drive(car, |i| (i.boost, i.throttle) = (true, 1.0));
        range.run(0.6);
        let off = nose(&range, car).angle_between(looks);
        assert!(off < 0.12, "{shell:?} has drifted {off} from its line");
    }
}

#[test]
fn whoever_only_falls_lands_on_the_wheels_however_they_look() {
    for shell in Shell::ALL {
        let (mut range, car) = ready(shell);
        range.change::<Position>(car, |p| p.0.y = 40.0);
        look(&mut range, car, 0.4, 0.9);
        range.run(4.0);
        assert!(range.upright(car) > 0.97 && range.alive(car), "{shell:?}");
    }
}

#[test]
fn small_bottles_fill_a_third_and_are_left_alone_by_a_full_tank() {
    let (mut range, car) = ready(Shell::ALL[0]);
    let kind = PickupKind::Fuel;
    let bottle = Pickup {
        kind,
        pad: 0,
        air: false,
        cooldown: 0.0,
    };
    let at = (
        Transform::from_xyz(0.0, 1.2, 0.0),
        GlobalTransform::from_xyz(0.0, 1.2, 0.0),
    );
    let bottle = range.app.world_mut().spawn((bottle, at)).id();
    range.run(0.2);
    assert_eq!(range.get::<Pickup>(bottle).cooldown, 0.0);
    range.change::<VehicleState>(car, |s| s.boost = 0.2);
    range.run(0.1);
    assert!((0.54..0.62).contains(&state(&range, car).boost));
    assert!(range.get::<Pickup>(bottle).cooldown > 5.0);
}

#[test]
fn the_tank_refills_on_the_ground_only() {
    let (mut range, car) = ready(Shell::ALL[0]);
    range.drive(car, |i| i.jump = true);
    range.run(0.1);
    range.change::<VehicleState>(car, |s| s.boost = 0.5);
    range.run(0.3);
    assert_eq!(state(&range, car).boost, 0.5);
    range.run(3.0);
    assert!(state(&range, car).boost > 0.7);
}

#[test]
fn the_second_jump_works_once_and_costs_fuel() {
    let (mut range, car) = ready(Shell::ALL[0]);
    let press = |range: &mut Range, down: bool| {
        range.drive(car, |i| i.jump = down);
        range.run(0.05);
    };
    press(&mut range, true);
    press(&mut range, false);
    range.run(0.2);
    let before = range.velocity(car).y;
    press(&mut range, true);
    assert!(range.velocity(car).y > before + 8.0);
    let tank = state(&range, car).boost;
    assert!(tank < 0.95 && state(&range, car).leap.spent);
    press(&mut range, false);
    let before = range.velocity(car).y;
    press(&mut range, true);
    assert!(range.velocity(car).y < before, "a third one does nothing");
    assert_eq!(state(&range, car).boost, tank);
}

#[test]
fn a_dodge_goes_to_its_side_and_lands_on_the_wheels() {
    for shell in Shell::ALL {
        for side in [-1.0, 1.0] {
            let (mut range, car) = ready(shell);
            range.run_with(0.45, |range, t| range.drive(car, |i| i.jump = t < 0.25));
            range.drive(car, |i| (i.jump, i.steer) = (true, side));
            range.run(0.1);
            assert!(range.velocity(car).x * side > 15.0, "{shell:?}");
            range.drive(car, |i| (i.jump, i.steer) = (false, 0.0));
            range.run(3.0);
            assert!(range.upright(car) > 0.95, "{shell:?} {side}");
        }
    }
}

#[test]
fn a_landed_flip_pays_and_a_plain_jump_does_not() {
    let (mut range, car) = ready(Shell::ALL[0]);
    let fall = |range: &mut Range, flip: bool| {
        range.change::<Position>(car, |p| p.0.y = 60.0);
        range.change::<VehicleState>(car, |s| s.boost = 0.1);
        range.run(0.1);
        range.cues();
        range.run_with(1.0, |range, _| {
            range.drive(car, |i| {
                (i.handbrake, i.throttle) = (flip, if flip { -1.0 } else { 0.0 })
            });
        });
        range.drive(car, |i| (i.handbrake, i.throttle) = (false, 0.0));
        range.run(1.6);
        range
            .cues()
            .iter()
            .filter(|c| matches!(c, FxCue::Trick { .. }))
            .count()
    };
    assert_eq!(fall(&mut range, false), 0);
    assert_eq!(fall(&mut range, true), 1);
    assert!(state(&range, car).boost > 0.35);
}

#[test]
fn no_jump_without_power_or_out_of_glue() {
    for glued in [false, true] {
        let (mut range, car) = ready(Shell::ALL[0]);
        range.change::<Status>(car, |s| if glued { s.glued = 2.0 } else { s.emp = 2.0 });
        range.drive(car, |i| i.jump = true);
        range.run(0.3);
        assert!(range.position(car).y < 0.5);
    }
}

#[test]
fn what_hangs_in_the_air_is_only_for_those_who_fly() {
    let (mut range, car) = ready(Shell::ALL[0]);
    let at = Vec3::Y * 14.0;
    range.app.world_mut().spawn((
        Pickup {
            kind: PickupKind::SuperGun,
            pad: 0,
            air: true,
            cooldown: 0.0,
        },
        Transform::from_translation(at),
        GlobalTransform::from_translation(at),
    ));
    range.run(0.3);
    assert_eq!(range.get::<Status>(car).super_gun, 0.0, "out of reach");
    range.drive(car, |i| i.jump = true);
    range.run(0.6);
    assert!(range.get::<Status>(car).super_gun > 13.0);
}

/// Heading a car turns through in a second from full speed, radians, with these keys on the gas.
fn turned(shell: Shell, steer: f32, strafe: f32, handbrake: bool) -> f32 {
    let (mut range, car) = ready(shell);
    range.drive(car, |i| i.throttle = 1.0);
    range.run(2.0);
    range.drive(car, |i| {
        (i.steer, i.strafe, i.handbrake) = (steer, strafe, handbrake)
    });
    let mut angle = 0.0;
    range.run_with(1.0, |range, _| {
        angle -= range.get::<AngularVelocity>(car).0.y / TICK_HZ as f32;
    });
    assert!(range.upright(car) > 0.9, "{shell:?} stays on its wheels");
    let speed = range.velocity(car).length();
    assert!(speed > 12.0, "{shell:?} keeps going: {speed}");
    angle
}

#[test]
fn sideways_and_steering_on_the_gas_is_a_power_turn() {
    for shell in [Shell::Skiff, Shell::Forkful] {
        let plain = turned(shell, 1.0, 0.0, false);
        for strafe in [-0.8, 1.0] {
            let power = turned(shell, 1.0, strafe, false);
            println!("{shell:?}: {plain:.2} rad, power turn {power:.2} rad ({strafe})");
            assert!(
                power > plain * 1.3,
                "{shell:?} turns {power} instead of {plain}"
            );
        }
    }
}

#[test]
fn a_powerslide_needs_speed_swings_the_tail_out_and_holds_it() {
    let cars = Shell::ALL.map(|shell| (shell, shell.spec().drive == DriveKind::Wheeled));
    for shell in cars.into_iter().filter(|c| c.1).map(|c| c.0) {
        // On the spot nothing happens but driving off.
        let (mut range, car) = ready(shell);
        range.drive(car, |i| i.strafe = 1.0);
        range.run(1.0);
        assert!(nose(&range, car).z < -0.999, "{shell:?} turns on the spot");
        // Up to speed, then a second of slide to the right.
        range.drive(car, |i| (i.strafe, i.throttle) = (0.0, 1.0));
        range.run(2.5);
        let before = range.velocity(car).length();
        range.drive(car, |i| i.strafe = 1.0);
        let (mut angles, mut round) = (Vec::new(), 0.0);
        range.run_with(1.6, |range, _| {
            round -= range.get::<AngularVelocity>(car).0.y / TICK_HZ as f32;
            let (way, nose) = (range.velocity(car), nose(range, car));
            let cross = way.normalize_or_zero().cross(nose).y;
            angles.push(-cross.clamp(-1.0, 1.0).asin());
        });
        let (first, late) = (angles[6], &angles[50..]);
        let (least, most) = late
            .iter()
            .fold((9.0_f32, -9.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        let kept = range.velocity(car).length() / before;
        println!("{shell:?}: {first:.2}, then {least:.2} to {most:.2} rad, keeps {kept:.2}");
        assert!(first < 0.3, "the tail takes a moment");
        assert!(least > 0.22 && most < 1.0, "{shell:?}: {least} to {most}");
        assert!(kept > 0.5, "{shell:?} keeps {kept} of its speed");
        assert!(round > 0.9, "and comes round to the right: {round}");
        // Let go, and it catches itself.
        range.drive(car, |i| i.strafe = 0.0);
        range.run(1.0);
        let off = range
            .velocity(car)
            .normalize()
            .angle_between(nose(&range, car));
        assert!(off < 0.12, "{shell:?} still slides {off}");
    }
}
