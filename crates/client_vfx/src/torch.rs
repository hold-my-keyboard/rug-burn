//! The torch: a stream of burning fuel that lights whatever it passes, breaks on walls and leaves soot.

use super::cars::{CarFx, CarItem};
use super::kit::{Fx, SparkBurst, Spot, Stain, shade};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use core_sim::layers::shot_filter;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Speed of the fuel at the nozzle, and how much the air slows it.
const SPEED: f32 = 105.0;
const DRAG: f32 = 2.4;
/// Tongues, rolling fire and soot per second.
const TONGUES: f32 = 75.0;
const ROLLS: f32 = 42.0;
const SOOT: f32 = 16.0;

/// Seconds the fuel takes for this distance.
fn flight_time(distance: f32) -> f32 {
    -(1.0 - (distance * DRAG / SPEED).min(0.95)).ln() / DRAG
}

pub fn burn(fx: &mut Fx, car: &CarItem, memory: &CarFx, step: f32) {
    if car.loadout.primary != PrimaryWeapon::Torch || !car.primary.firing {
        return;
    }
    let (muzzle, ahead) =
        core_sim::combat::muzzle(car.vehicle, car.turret, car.at.translation, car.at.rotation);
    let spec = PrimaryWeapon::Torch.spec();
    let reach = spec.range
        * if car.status.super_gun > 0.0 {
            core_sim::combat::SUPER_FLAME
        } else {
            1.0
        };
    // The ray must not end at the shooter's own body.
    let filter = shot_filter().with_excluded_entities([car.entity]);
    let wall = fx.ray(muzzle, ahead, reach, &filter);
    let length = wall.map_or(reach, |(distance, _)| distance);
    let carried = car.velocity.0 * 0.8;
    let spot = memory.spot(muzzle);

    nozzle(fx, muzzle, ahead, length, step);
    let full = flight_time(length).max(0.05);
    for _ in 0..fx.count(muzzle, TONGUES * step) {
        let along = fx.dice.cone(ahead, spec.spread * 0.55);
        let far = fx.dice.range(0.55, 1.0);
        let puff = Puff {
            look: PuffLook::Flame,
            position: muzzle + ahead * 0.5,
            velocity: along * SPEED * fx.dice.range(0.8, 1.05) + carried,
            axis: along,
            delay: -fx.dice.unit() * step,
            life: full * far * 1.15,
            size: [0.30, fx.dice.range(1.0, 2.0) * (length / reach).max(0.4)],
            drag: DRAG,
            lift: 14.0,
            swirl: 0.8,
            opacity: 0.55,
            heat: fx.dice.range(1.0, 1.7),
            color: DARK_SMOKE,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
    for _ in 0..fx.count(muzzle, ROLLS * step) {
        let along = fx.dice.cone(ahead, spec.spread * 0.8);
        let puff = Puff {
            look: PuffLook::Blast,
            position: muzzle + ahead * 0.8,
            velocity: along * SPEED * fx.dice.range(0.7, 1.0) + carried,
            delay: -fx.dice.unit() * step,
            life: full * fx.dice.range(1.2, 1.7),
            size: [0.25, fx.dice.range(1.6, 2.9) * (length / reach).max(0.4)],
            drag: DRAG,
            lift: 18.0,
            swirl: 0.8,
            spin: fx.dice.range(-3.0, 3.0),
            opacity: 0.5,
            heat: fx.dice.range(1.3, 2.0),
            color: DARK_SMOKE,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
    soot(fx, spot, muzzle + ahead * length * 0.85, carried, step);
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 34.0 * step,
            axis: ahead,
            angle: 0.35,
            speed: [40.0, 120.0],
            life: [0.15, 0.5],
            size: 0.03,
            kelvin: 2100.0,
            ..default()
        },
    );
    if let Some((distance, normal)) = wall {
        splash(fx, spot, muzzle + ahead * distance, ahead, normal, step);
    }
}

/// Blue at the nozzle where the gas still has air, and light all along the stream.
fn nozzle(fx: &mut Fx, muzzle: Vec3, ahead: Vec3, length: f32, step: f32) {
    let flicker = fx.dice.range(0.82, 1.15);
    let mut jet = |long: f32, width: f32, color: LinearRgba| {
        fx.spark(Spark {
            shape: SparkShape::Jet,
            position: muzzle,
            axis: ahead * (long * flicker).min(length),
            life: step * 0.95,
            size: [width, width],
            lift: 0.0,
            color,
            fade: 0.0,
            ..default()
        });
    };
    jet(2.4, 0.22, LinearRgba::rgb(7_000.0, 14_000.0, 42_000.0));
    jet(8.0, 0.55, glow(2300.0, 9_000.0));
    for (share, candela) in [(0.2, 70_000.0), (0.5, 130_000.0), (0.85, 110_000.0)] {
        let flicker = fx.dice.range(0.75, 1.2);
        fx.flash(Flash {
            at: muzzle + ahead * length * share + Vec3::Y * 0.6,
            color: FIRE_LIGHT,
            candela: candela * flicker,
            radius: 1.2,
            life: 0.0,
        });
    }
}

fn soot(fx: &mut Fx, spot: Spot, at: Vec3, carried: Vec3, step: f32) {
    for _ in 0..fx.count(at, SOOT * step) {
        let puff = Puff {
            position: at + fx.dice.ball() * 1.4 + Vec3::Y,
            velocity: carried * 0.4 + Vec3::Y * fx.dice.range(6.0, 13.0) + fx.dice.ball() * 5.0,
            life: fx.dice.range(0.6, 1.3),
            size: [0.7, fx.dice.range(1.7, 3.0)],
            drag: 1.8,
            lift: 9.0,
            swirl: 1.8,
            spin: fx.dice.range(-1.0, 1.0),
            color: shade(DARK_SMOKE, 0.6),
            opacity: 0.17,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Fire that meets a wall spreads along it.
fn splash(fx: &mut Fx, spot: Spot, at: Vec3, ahead: Vec3, normal: Vec3, step: f32) {
    let glide = ahead.reject_from_normalized(normal);
    if fx.dice.chance(6.0 * step) {
        let ground = fx.surface_at(at, normal);
        let place = at + fx.dice.around(normal) * fx.dice.range(0.0, 1.2);
        fx.stain(
            place,
            normal,
            ground,
            Stain {
                kind: MarkKind::Soot,
                radius: 2.4,
                strength: 0.35,
                life: 40.0,
                ..default()
            },
        );
    }
    for _ in 0..fx.count(at, 55.0 * step) {
        let along = (fx.dice.around(normal) + glide * 1.2 + Vec3::Y * 0.5 + normal * 0.25)
            .normalize_or(Vec3::Y);
        let puff = Puff {
            look: PuffLook::Flame,
            position: at + normal * 0.4,
            velocity: along * fx.dice.range(12.0, 34.0),
            axis: along,
            life: fx.dice.range(0.18, 0.40),
            size: [0.5, fx.dice.range(0.8, 1.6)],
            drag: 3.0,
            lift: 22.0,
            swirl: 0.7,
            opacity: 0.6,
            heat: fx.dice.range(0.9, 1.5),
            color: DARK_SMOKE,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flame_reaches_as_far_as_it_burns() {
        let reach = PrimaryWeapon::Torch.spec().range;
        let time = flight_time(reach);
        let flown = SPEED / DRAG * (1.0 - (-DRAG * time).exp());
        assert!((flown - reach).abs() < 0.1, "{flown} of {reach}");
        assert!(time < 0.6);
    }
}
