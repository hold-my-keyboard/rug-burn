//! What is wrong with a vehicle, for everybody to see: damage smoke that grows to fire, burning,
//! short circuits, steam, and an overcharged gun.

use super::blasts::{Bolt, bolt};
use super::cars::{CarFx, CarItem};
use super::kit::{Fx, SparkBurst, Spot, daylight, shade, to_the_eye};
use super::lights::Flash;
use super::palette::*;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use client_cars::vehicles::SmokeEmitter;
use render_rt::prelude::*;

/// Candela of a fire per puff of flame in a second: in the dark, and in daylight. The lamp stands right
/// on the burning thing, and that must not turn white.
const FIRE_GLOW: [f32; 2] = [35.0, 260.0];

/// Smoke and flames from the places on vehicles and wrecks where they come out.
pub fn smoulder(
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    openings: Query<(&SmokeEmitter, &GlobalTransform, &ChildOf)>,
    parents: Query<&ChildOf>,
    cars: Query<(&LinearVelocity, &CarFx)>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for (opening, place, parent) in &openings {
        if opening.smoke <= 0.0 && opening.fire <= 0.0 {
            continue;
        }
        let at = place.translation();
        let car = parents
            .iter_ancestors(parent.parent())
            .chain([parent.parent()])
            .find_map(|e| cars.get(e).ok());
        let (velocity, spot) = match car {
            Some((velocity, memory)) => (velocity.0, memory.spot(at)),
            None => (Vec3::ZERO, fx.spot(at)),
        };
        smoke(&mut fx, spot, velocity, opening.smoke, opening.radius, step);
        if opening.fire > 0.0 {
            let reach = opening.radius * 0.7;
            flames(
                &mut fx,
                spot,
                velocity,
                8.0 + 16.0 * opening.fire,
                0.9,
                step,
                |fx| at + fx.dice.ball() * reach,
            );
        }
    }
}

pub fn suffer(fx: &mut Fx, car: &CarItem, memory: &mut CarFx, step: f32) {
    let status = car.status;
    if status.burning > 0.0 {
        let velocity = car.velocity.0;
        let spot = memory.spot(car.at.translation + Vec3::Y * 1.5);
        flames(fx, spot, velocity, 46.0, 1.0, step, |fx| {
            car.somewhere_on_top(fx)
        });
    }
    if status.emp > 0.0 {
        short_circuit(fx, car, memory, step);
    }
    if car.state.overheated && car.health.alive() {
        steam(fx, car, memory, step);
    }
    let supercharged = status.super_gun > 0.0;
    if (status.overcharge > 0.0 || supercharged) && car.health.alive() {
        overcharge(fx, car, if supercharged { 4.0 * step } else { step });
    }
}

fn smoke(fx: &mut Fx, spot: Spot, velocity: Vec3, bad: f32, radius: f32, step: f32) {
    let color = GREY_SMOKE.mix(&DARK_SMOKE, (bad * 1.3).min(1.0));
    for _ in 0..fx.count(spot.at, (13.0 + 24.0 * bad) * step) {
        let puff = Puff {
            position: spot.at + fx.dice.ball() * radius * 0.6,
            velocity: velocity * fx.dice.range(0.3, 0.5)
                + Vec3::Y * fx.dice.range(3.0, 8.0)
                + fx.dice.ball() * 1.5,
            delay: -fx.dice.unit() * step,
            life: fx.dice.range(0.8, 1.5) * (0.8 + 0.5 * bad),
            size: [radius * 0.7, fx.dice.range(1.2, 2.1) + 1.5 * bad],
            drag: 2.2,
            lift: 10.0,
            swirl: 1.5,
            spin: fx.dice.range(-1.0, 1.0),
            color: shade(color, fx.dice.range(0.85, 1.15)),
            opacity: 0.11 + 0.30 * bad,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Fire that sits on something and is blown back by the wind of driving. `place` picks a point.
fn flames(
    fx: &mut Fx,
    spot: Spot,
    velocity: Vec3,
    rate: f32,
    heat: f32,
    step: f32,
    place: impl Fn(&mut Fx) -> Vec3,
) {
    let wind = (Vec3::Y * 26.0 - velocity).normalize_or(Vec3::Y);
    for _ in 0..fx.count(spot.at, rate * step) {
        let at = place(fx);
        let puff = Puff {
            look: PuffLook::Flame,
            position: at,
            velocity: velocity * 0.9 + wind * fx.dice.range(3.0, 9.0),
            axis: wind + fx.dice.ball() * 0.25,
            life: fx.dice.range(0.16, 0.32),
            size: [0.45, fx.dice.range(0.55, 1.0)],
            drag: 1.0,
            lift: 12.0,
            swirl: 0.3,
            opacity: 0.6,
            heat: heat * fx.dice.range(0.8, 1.5),
            color: DARK_SMOKE,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
    let flicker = fx.dice.range(0.7, 1.2);
    let middle = place(fx);
    fx.flash(Flash {
        at: middle + Vec3::Y * 0.8,
        color: FIRE_LIGHT,
        candela: to_the_eye(FIRE_GLOW, daylight(spot.light)) * rate * heat * flicker,
        radius: 0.8,
        life: 0.0,
    });
    fx.spark_burst(
        Spot { at: middle, ..spot },
        SparkBurst {
            count: rate * 0.3 * step,
            axis: wind,
            angle: 0.7,
            speed: [8.0, 26.0],
            life: [0.3, 0.8],
            size: 0.022,
            kelvin: 1900.0,
            nits: 30_000.0,
            ..default()
        },
    );
}

/// Electricity finds its way along the body.
fn short_circuit(fx: &mut Fx, car: &CarItem, memory: &mut CarFx, step: f32) {
    memory.next_arc -= step;
    if memory.next_arc > 0.0 {
        return;
    }
    memory.next_arc = fx.dice.range(0.03, 0.10);
    let day = daylight(memory.spot(car.at.translation).light);
    let from = car.somewhere_on_top(fx);
    let to = car.somewhere_on_top(fx);
    bolt(
        fx,
        from,
        to,
        Bolt {
            size: 0.05,
            nits: to_the_eye([40_000.0, 180_000.0], day),
            jitter: 0.24,
            life: 0.10,
            ..default()
        },
    );
    if fx.dice.chance(0.4) {
        let glow = to_the_eye([12_000.0, 50_000.0], day);
        fx.glow_at(to, 0.6, 0.06, electric(glow));
        fx.flash(Flash {
            at: to + Vec3::Y * 0.5,
            color: ARC_LIGHT,
            candela: 18_000.0,
            radius: 0.1,
            life: 0.05,
        });
        fx.spark_burst(
            memory.spot(to),
            SparkBurst {
                count: 5.0,
                angle: 1.4,
                speed: [10.0, 40.0],
                size: 0.026,
                kelvin: 9_000.0,
                nits: 40_000.0,
                ..default()
            },
        );
    }
}

/// The weapon is too hot and hisses.
fn steam(fx: &mut Fx, car: &CarItem, memory: &CarFx, step: f32) {
    let (muzzle, ahead) =
        core_sim::combat::muzzle(car.vehicle, car.turret, car.at.translation, car.at.rotation);
    let light = memory.spot(muzzle).light;
    for _ in 0..fx.count(muzzle, 24.0 * step) {
        let back = fx.dice.range(0.0, 1.6);
        let puff = Puff {
            position: muzzle - ahead * back,
            velocity: car.velocity.0 * 0.6
                + Vec3::Y * fx.dice.range(5.0, 12.0)
                + fx.dice.ball() * 2.0,
            life: fx.dice.range(0.4, 0.9),
            size: [0.16, fx.dice.range(0.9, 1.6)],
            drag: 3.0,
            lift: 8.0,
            swirl: 0.8,
            spin: fx.dice.range(-1.5, 1.5),
            color: WHITE_SMOKE,
            opacity: 0.22,
            light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Too much power in the gun: sparks crawl over it.
fn overcharge(fx: &mut Fx, car: &CarItem, step: f32) {
    let (muzzle, ahead) =
        core_sim::combat::muzzle(car.vehicle, car.turret, car.at.translation, car.at.rotation);
    for _ in 0..fx.count(muzzle, 16.0 * step) {
        let at = muzzle - ahead * fx.dice.range(0.0, 2.2) + fx.dice.ball() * 0.35;
        let spark = Spark {
            shape: SparkShape::Glint,
            position: at,
            velocity: car.velocity.0 + fx.dice.ball() * 3.0 + Vec3::Y * 3.0,
            life: fx.dice.range(0.12, 0.3),
            size: [0.10, 0.03],
            drag: 1.0,
            lift: 0.0,
            color: LinearRgba::rgb(21_000.0, 6_000.0, 750.0),
            fade: 1.0,
            ..default()
        };
        fx.spark(spark);
    }
}
