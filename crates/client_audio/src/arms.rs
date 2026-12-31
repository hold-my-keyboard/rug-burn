//! Weapons as machines: barrels that spin up, a coil that charges, the torch, turrets and lifts that
//! move, and the player's own seeker, magazine and trigger.

use super::alarm::{About, Nags, quieter};
use super::cars::{Heard, HeardItem};
use super::ears::Place;
use super::stage::{CarSound, Hold, LoopKey, Shot, Stage};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{clamp01, lerp};
use sound_gen::live::{Controls, Patch, TextureControls, TextureId};
use sound_gen::mix::Group;
use std::f32::consts::{PI, TAU};

/// Turret speeds below this in radians/s are a crosshair being nudged.
const TURRET_CREEP: f32 = 0.15;
/// Speeds of a fork or claw, per second, at which its pump runs and stops.
const LIFT: (f32, f32) = (0.06, 0.03);
/// A coil that loses more than this much charge without a shot has fizzled out.
const FIZZLE: f32 = 0.25;
/// Seconds between two beeps of a missile seeker: just after it found somebody, and just before it
/// locks.
const SEEK: (f32, f32) = (0.24, 0.07);
/// From this progress on a lock counts as good. It drops a little below 1 whenever the target passes
/// behind something thin, and that is no new search.
const NEARLY: f32 = 0.9;
/// A magazine that took longer than this to have a round again says so.
const SLOW_RELOAD: f32 = 1.0;

/// What a vehicle did a frame ago.
#[derive(Clone, Copy, Default)]
pub struct Before {
    turret: f32,
    lift: f32,
    /// Smoothed speeds of both, so that a stepping input does not chop the motor.
    turning: f32,
    lifting: f32,
    lift_moves: bool,
    torch: bool,
    charge: f32,
    spinning: bool,
}

/// A continuous sound at a car.
pub fn hum(car: &HeardItem, part: CarSound, id: TextureId, how: TextureControls) -> Hold {
    let mut hold = Hold::new(
        LoopKey::Car(car.vehicle.slot, part),
        Patch::Texture(id),
        Controls::Texture(how),
        if car.local { Group::Mine } else { Group::Sfx },
        car.place(),
    );
    hold.priority = if car.local { 6 } else { 3 };
    hold.level = if car.local { 0.0 } else { -2.0 };
    hold
}

pub fn how(intensity: f32, pitch: f32) -> TextureControls {
    TextureControls { intensity, pitch }
}

pub fn weapons(
    time: Res<Time>,
    cars: Query<(Heard, &PrimaryState, &Turret)>,
    mut stage: ResMut<Stage>,
    mut before: Local<HashMap<SlotId, Before>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    before.retain(|slot, _| cars.iter().any(|(car, ..)| car.vehicle.slot == *slot));
    for (car, gun, turret) in &cars {
        let last = before.entry(car.vehicle.slot).or_insert(Before {
            turret: turret.yaw,
            lift: car.state.lift,
            ..default()
        });
        match car.loadout.primary {
            PrimaryWeapon::NailGatling => barrels(&car, gun, last, &mut stage),
            PrimaryWeapon::RailZapper => coil(&car, gun, last, &mut stage),
            PrimaryWeapon::Torch => torch(&car, gun, last, &mut stage),
            PrimaryWeapon::SawLauncher => blade(&car, gun, &mut stage),
            PrimaryWeapon::Mortar => {}
        }
        motors(&car, turret, last, dt, &mut stage);
    }
}

fn barrels(car: &HeardItem, gun: &PrimaryState, last: &mut Before, stage: &mut Stage) {
    let spin = gun.charge;
    let spinning = gun.firing || spin > last.charge;
    if spinning && !last.spinning && spin < 0.5 {
        stage.play(Shot::new(Sfx::GatlingUp, car.place()));
    } else if !spinning && last.spinning && spin > 0.4 {
        stage.play(Shot::new(Sfx::GatlingDown, car.place()));
    }
    last.spinning = spinning;
    last.charge = spin;
    if spin > 0.02 {
        let busy = if gun.firing { 1.0 } else { 0.75 };
        let mut hold = hum(
            car,
            CarSound::Barrels,
            TextureId::BarrelSpin,
            how(spin.sqrt() * busy, lerp(0.3, 1.0, spin)),
        );
        hold.level -= 3.0;
        hold.settles = 4.0;
        stage.hold(hold);
    }
}

fn coil(car: &HeardItem, gun: &PrimaryState, last: &mut Before, stage: &mut Stage) {
    let charge = gun.charge;
    if last.charge - charge > FIZZLE && gun.recoil < 0.5 {
        stage.play(Shot::new(Sfx::RailFizzle, car.place()));
    }
    last.charge = charge;
    let (id, controls) = if charge >= 1.0 {
        (TextureId::CoilHold, how(1.0, 1.0))
    } else {
        let pitch = lerp(0.55, 2.4, charge.powi(2));
        (TextureId::CoilCharge, how(0.3 + 0.7 * charge, pitch))
    };
    if charge > 0.02 {
        stage.hold(hum(car, CarSound::Coil, id, controls));
    }
}

/// The blade spins up in the launcher and sings until it is let go.
fn blade(car: &HeardItem, gun: &PrimaryState, stage: &mut Stage) {
    if gun.charge > 0.02 {
        let pitch = lerp(0.45, 1.7, gun.charge);
        let controls = how(0.35 + 0.65 * gun.charge, pitch);
        stage.hold(hum(car, CarSound::Barrels, TextureId::BarrelSpin, controls));
    }
}

fn torch(car: &HeardItem, gun: &PrimaryState, last: &mut Before, stage: &mut Stage) {
    if gun.firing {
        let mut hold = hum(car, CarSound::Torch, TextureId::Torch, how(1.0, 1.0));
        hold.level += 9.0;
        hold.reach = 24.0;
        stage.hold(hold);
    }
    if gun.firing != last.torch {
        last.torch = gun.firing;
        let sfx = if gun.firing {
            Sfx::TorchStart
        } else {
            Sfx::TorchEnd
        };
        stage.play(Shot::new(sfx, car.place()));
    }
}

/// The turret turning, the fork or the claw moving.
fn motors(car: &HeardItem, turret: &Turret, last: &mut Before, dt: f32, stage: &mut Stage) {
    let turn = (turret.yaw - last.turret + PI).rem_euclid(TAU) - PI;
    let ease = 1.0 - (-dt / 0.07).exp();
    last.turning += ((turn / dt).abs() - last.turning) * ease;
    last.lifting += (((car.state.lift - last.lift) / dt).abs() - last.lifting) * ease;
    last.turret = turret.yaw;
    last.lift = car.state.lift;
    if last.turning > TURRET_CREEP {
        let heavy = car.vehicle.shell.class() == VehicleClass::Tank;
        let pace = clamp01(last.turning / 2.4);
        let id = if heavy {
            TextureId::TurretMotor
        } else {
            TextureId::Servo
        };
        let mut hold = hum(
            car,
            CarSound::Turret,
            id,
            how(0.35 + 0.65 * pace, lerp(0.75, 1.3, pace)),
        );
        hold.level += if heavy { -1.0 } else { -10.0 };
        hold.priority -= 2;
        stage.hold(hold);
    }
    if last.lifting > LIFT.0 {
        let pace = clamp01(last.lifting / 1.2);
        let mut hold = hum(
            car,
            CarSound::Lift,
            TextureId::Hydraulics,
            how(0.5 + 0.5 * pace, lerp(0.8, 1.25, pace)),
        );
        hold.level += 2.0;
        stage.hold(hold);
        last.lift_moves = true;
    } else if last.lift_moves && last.lifting < LIFT.1 {
        last.lift_moves = false;
        stage.play(Shot::new(Sfx::LiftStop, car.place()));
    }
    if car.vehicle.shell == Shell::Skiff && car.state.carrying {
        // The claw bit into something and its cable is reeled in.
        let mut hold = hum(car, CarSound::Winch, TextureId::Winch, how(1.0, 1.0));
        hold.level += 2.0;
        stage.hold(hold);
    }
}

/// What the player's own trigger and seeker did a frame ago.
#[derive(Default)]
pub struct Trigger {
    primary: bool,
    secondary: bool,
    /// Seconds until the seeker beeps again.
    seek: f32,
    /// Which targets it has beeped about.
    nags: Nags,
    /// Seconds the magazine has been empty.
    empty: f32,
}

/// Signals of the player's own weapons: the seeker, a dry trigger, a round that is ready.
pub fn own_weapons(
    time: Res<Time>,
    game: Res<MatchState>,
    car: Query<(&DriveInput, &VehicleState, &SecondaryState), With<LocalVehicle>>,
    mut stage: ResMut<Stage>,
    mut last: Local<Trigger>,
) {
    // While the start lights count down the seeker already looks around, but nothing can be fired.
    let live = game.phase == MatchPhase::Live;
    let Some((input, state, item)) = car.single().ok().filter(|_| live) else {
        *last = Trigger::default();
        return;
    };
    let dt = time.delta_secs();
    let mut signal = |sfx| stage.play(Shot::new(sfx, Place::Flat));
    let dry = (input.fire_secondary && !last.secondary && item.ammo == 0 && item.active <= 0.0)
        || (input.fire_primary && !last.primary && state.overheated);
    if dry {
        signal(Sfx::WeaponEmpty);
    }
    last.primary = input.fire_primary;
    last.secondary = input.fire_secondary;
    if item.ammo == 0 {
        last.empty += dt;
    } else {
        if last.empty > SLOW_RELOAD {
            signal(Sfx::WeaponReady);
        }
        last.empty = 0.0;
    }
    last.seek -= dt;
    if let Some(target) = item.lock
        && item.lock_progress < NEARLY
        && let Some(level) = quieter(last.nags.age(About::Sought(target), time.elapsed_secs()))
        && last.seek <= 0.0
    {
        last.seek = lerp(SEEK.0, SEEK.1, item.lock_progress);
        stage.play(Shot::new(Sfx::MissileSeek, Place::Flat).level(level));
    }
}
