//! Exhausts: breath at idle, soot under load, pops at a gear change, flames while boosting.
//!
//! All of this happens between the own car and the camera, so it is thin and small: the car has to
//! stay readable.

use super::cars::{CarFx, CarItem};
use super::kit::{Fx, SparkBurst, Spot, daylight, shade, to_the_eye};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// An exhaust higher than this is a stack that blows upwards.
const STACK_HEIGHT: f32 = 2.6;
/// Candela of the light behind a boosting car: in the dark, and in daylight. All its pipes share one
/// lamp that stands off the body. A lamp in every pipe burnt the rear of the car to a white patch.
const BOOST_LIGHT: [f32; 2] = [1_400.0, 9_000.0];
const BOOST_COLOR: LinearRgba = LinearRgba::rgb(1.0, 0.50, 0.22);
/// Units from the mouths of the pipes to that lamp.
const LAMP_OFF: f32 = 2.2;
/// How much brighter it is for a tenth of a second when the boost lights.
const IGNITION: f32 = 3.0;
/// The blue middle of the flame, in nits.
const BOOST_CORE: LinearRgba = LinearRgba::rgb(350.0, 1_200.0, 3_800.0);

/// How an engine breathes.
struct Breath {
    /// Puffs per second at idle and at full load.
    rate: [f32; 2],
    opacity: [f32; 2],
    color: LinearRgba,
    size: f32,
    /// Fire out of the pipe when it changes gear.
    pops: bool,
}

fn breath(class: VehicleClass) -> Breath {
    let small = Breath {
        rate: [6.0, 20.0],
        opacity: [0.05, 0.10],
        color: GREY_SMOKE,
        size: 0.65,
        pops: true,
    };
    match class {
        VehicleClass::Buggy => small,
        VehicleClass::Muscle => Breath {
            rate: [7.0, 22.0],
            opacity: [0.06, 0.11],
            size: 0.8,
            ..small
        },
        VehicleClass::Crawler => Breath {
            rate: [8.0, 24.0],
            opacity: [0.06, 0.14],
            color: shade(GREY_SMOKE, 0.5),
            size: 1.1,
            pops: false,
        },
        VehicleClass::BigRig => Breath {
            rate: [8.0, 26.0],
            opacity: [0.06, 0.17],
            color: DARK_SMOKE,
            size: 1.35,
            pops: false,
        },
        VehicleClass::Tank => Breath {
            rate: [7.0, 22.0],
            opacity: [0.05, 0.12],
            color: shade(GREY_SMOKE, 0.5),
            size: 1.0,
            pops: false,
        },
        VehicleClass::Loader => Breath {
            rate: [7.0, 22.0],
            opacity: [0.05, 0.12],
            color: shade(GREY_SMOKE, 0.55),
            size: 0.9,
            pops: false,
        },
    }
}

pub fn run(fx: &mut Fx, car: &CarItem, memory: &mut CarFx, step: f32) {
    let spec = car.vehicle.spec();
    let state = car.state;
    let breath = breath(spec.class);
    let started = state.boosting && !memory.was_boosting;
    let shifting = car.motor.is_some_and(|motor| motor.shift > 0.0);
    let shifted = shifting && !memory.was_shifting;
    memory.was_boosting = state.boosting;
    memory.was_shifting = shifting;

    let day = daylight(memory.spot(car.at.translation).light);
    jump_jets(fx, car, memory, day, step);
    let mut lamp = Vec3::ZERO;
    for pipe in spec.exhausts {
        let spot = memory.spot(car.point(*pipe));
        let out = if pipe.y > STACK_HEIGHT {
            car.direction(Vec3::new(0.0, 1.0, 0.35).normalize())
        } else {
            car.direction(Vec3::new(0.0, 0.12, 1.0).normalize())
        };
        if state.boosting {
            lamp += spot.at + out * LAMP_OFF;
            flame(fx, car, spot, out, day, step);
            if started {
                ignite(fx, car, spot, out);
            }
            continue;
        }
        smoke(fx, car, &breath, spot, out, step);
        if shifted && breath.pops && state.load > 0.4 && fx.dice.chance(0.8) {
            pop(fx, car, spot.at, out);
        }
    }
    if state.boosting && !spec.exhausts.is_empty() {
        let light = Flash {
            at: lamp / spec.exhausts.len() as f32 + car.direction(Vec3::Y) * 0.6,
            color: BOOST_COLOR,
            candela: to_the_eye(BOOST_LIGHT, day) * fx.dice.range(0.85, 1.15),
            radius: 0.5,
            life: 0.0,
        };
        fx.flash(light);
        if started {
            fx.flash(Flash {
                candela: light.candela * (IGNITION - 1.0),
                life: 0.1,
                ..light
            });
        }
    }
}

/// Seconds the jets under the wheels burn after a jump. Holding the key keeps them going.
const JETS: f32 = 0.16;

/// Four flames under the corners of the car, on the ground and in the air.
fn jump_jets(fx: &mut Fx, car: &CarItem, memory: &mut CarFx, day: f32, step: f32) {
    let state = car.state;
    let jumped = state.hop > memory.hop + step;
    memory.hop = state.hop;
    memory.jets = if jumped {
        JETS
    } else {
        (memory.jets - step).max(0.0)
    };
    if memory.jets <= 0.0 && state.leap.lift == 0 {
        return;
    }
    let half = car.vehicle.spec().size / 2.0;
    let out = car.direction(Vec3::NEG_Y);
    for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
        let nozzle = car.point(Vec3::new(x * half.x, 0.5, z * half.z));
        let spot = memory.spot(nozzle);
        flame(fx, car, spot, out, day, step);
        if jumped {
            ignite(fx, car, spot, out);
        }
    }
    if jumped {
        let middle = car.point(Vec3::ZERO);
        fx.flash(Flash {
            at: middle,
            color: BOOST_COLOR,
            candela: to_the_eye(BOOST_LIGHT, day) * IGNITION,
            radius: 0.8,
            life: 0.12,
        });
        if state.grounded > 0 || state.air_time < 0.1 {
            super::world::landed(fx, middle, 18.0);
        }
    }
}

fn smoke(fx: &mut Fx, car: &CarItem, breath: &Breath, spot: Spot, out: Vec3, step: f32) {
    let at = spot.at;
    let load = car.state.load.clamp(0.0, 1.0);
    let rate = breath.rate[0] + (breath.rate[1] - breath.rate[0]) * load;
    for _ in 0..fx.count(at, rate * step) {
        let puff = Puff {
            position: at + out * 0.1,
            velocity: car.velocity.0 * 0.55 + out * (7.0 + 16.0 * load) + fx.dice.ball() * 1.5,
            delay: -fx.dice.unit() * step,
            life: fx.dice.range(0.45, 1.0),
            size: [
                0.13 * breath.size.max(0.7),
                breath.size * fx.dice.range(0.8, 1.5),
            ],
            drag: 3.5,
            lift: 5.0,
            swirl: 0.6,
            spin: fx.dice.range(-1.5, 1.5),
            color: shade(breath.color, fx.dice.range(0.85, 1.1)),
            opacity: breath.opacity[0] + (breath.opacity[1] - breath.opacity[0]) * load,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Unburnt fuel goes off in the pipe.
fn pop(fx: &mut Fx, car: &CarItem, at: Vec3, out: Vec3) {
    let length = fx.dice.range(0.6, 1.3);
    let warmth = fx.dice.range(1900.0, 2600.0);
    fx.spark(Spark {
        shape: SparkShape::Jet,
        position: at,
        velocity: car.velocity.0,
        axis: out * length,
        life: 0.07,
        size: [0.2, 0.14],
        drag: 0.0,
        lift: 0.0,
        color: glow(warmth, 9_000.0),
        fade: 1.0,
        ..default()
    });
    fx.flash(Flash {
        at: at + out * 0.4,
        color: FIRE_LIGHT,
        candela: 5_000.0,
        radius: 0.15,
        life: 0.07,
    });
}

/// The boost is a small rocket: a blue core at the mouth of the pipe, orange tongues behind it, and
/// sparks. `day`: where it is dark, half of the light is still bright.
fn flame(fx: &mut Fx, car: &CarItem, spot: Spot, out: Vec3, day: f32, step: f32) {
    let at = spot.at;
    let flicker = fx.dice.range(0.8, 1.15);
    let bright = 0.5 + 0.5 * day;
    // Drawn once per frame, so it is glued to the pipe.
    let jet = |root: Vec3, axis: Vec3, width: f32, color: LinearRgba| Spark {
        shape: SparkShape::Jet,
        position: root,
        axis,
        life: step * 0.95,
        size: [width, width],
        lift: 0.0,
        color: shade(color, bright),
        fade: 0.0,
        ..default()
    };
    // The orange begins where the blue ends: on top of each other they would only be white.
    let root = at + out * 0.7;
    fx.spark(jet(root, out * 2.4 * flicker, 0.28, glow(1750.0, 2_200.0)));
    for _ in 0..2 {
        let tongue = fx.dice.cone(out, 0.30) * fx.dice.range(1.0, 2.1);
        fx.spark(jet(root, tongue, 0.15, glow(1600.0, 1_800.0)));
    }
    fx.spark(jet(at, out * 1.3 * flicker, 0.16, BOOST_CORE));
    fx.spark(Spark {
        shape: SparkShape::Glow,
        position: at + out * 0.2,
        life: step * 0.95,
        size: [0.32, 0.32],
        lift: 0.0,
        color: shade(BOOST_CORE, 0.3 * bright),
        fade: 0.0,
        ..default()
    });
    fx.spark_burst(
        Spot { at: root, ..spot },
        SparkBurst {
            count: 26.0 * step,
            axis: out,
            angle: 0.35,
            speed: [20.0, 60.0],
            life: [0.12, 0.4],
            size: 0.02,
            kelvin: 2000.0,
            nits: 24_000.0,
            ..default()
        },
    );
    // Tongues of real fire that stay behind in the air.
    for _ in 0..fx.count(at, 18.0 * step) {
        let puff = Puff {
            look: PuffLook::Flame,
            position: root,
            velocity: car.velocity.0 * 0.8 + out * fx.dice.range(14.0, 28.0),
            axis: out,
            life: fx.dice.range(0.10, 0.18),
            size: [0.18, 0.36],
            drag: 4.0,
            opacity: 0.6,
            heat: 0.7,
            ..default()
        };
        fx.puff(puff);
    }
}

/// The moment the boost lights: a jolt in every pipe and a little white breath.
fn ignite(fx: &mut Fx, car: &CarItem, spot: Spot, out: Vec3) {
    let at = spot.at;
    fx.glow_at(at + out * 0.5, 0.7, 0.07, glow(2600.0, 6_000.0));
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 9.0,
            axis: out,
            angle: 0.5,
            speed: [30.0, 80.0],
            life: [0.1, 0.3],
            size: 0.03,
            nits: 40_000.0,
            ..default()
        },
    );
    for _ in 0..fx.count(at, 4.0) {
        let puff = Puff {
            position: at + out * 0.4,
            velocity: car.velocity.0 * 0.4 + fx.dice.cone(out, 0.6) * fx.dice.range(12.0, 34.0),
            life: fx.dice.range(0.3, 0.6),
            size: [0.25, fx.dice.range(0.8, 1.3)],
            drag: 5.0,
            lift: 3.0,
            swirl: 0.8,
            spin: fx.dice.range(-1.5, 1.5),
            color: WHITE_SMOKE,
            opacity: 0.12,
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
    fn the_boost_does_not_burn_the_rear_of_the_car() {
        // Lux on the body right in front of the lamp. The sun in the room has 8000, under the bed
        // there are a few hundred.
        let on_body = |day| to_the_eye(BOOST_LIGHT, day) / LAMP_OFF.powi(2);
        assert!(on_body(1.0) > 1_000.0 && on_body(1.0) < 2_700.0);
        assert!(on_body(0.0) > 100.0 && on_body(0.0) < 400.0);
        assert!(on_body(1.0) * IGNITION < 8_000.0);
    }
}
