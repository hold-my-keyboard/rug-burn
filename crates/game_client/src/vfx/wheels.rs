//! What wheels throw up: tyre smoke, dust, fluff, spray, sparks from a bare rim.

use super::cars::{CarFx, CarItem};
use super::impacts::drops;
use super::kit::{Fx, SparkBurst, Spot, shade};
use super::palette::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::shells::DriveKind;
use render_rt::prelude::*;

/// Puffs per second and wheel in a full slide.
const SMOKE_RATE: f32 = 46.0;
/// Dust puffs per second and wheel at full speed without sliding.
const DUST_RATE: f32 = 10.0;
/// Bits of fluff per second and wheel in a full slide on the rug.
const FLUFF_RATE: f32 = 40.0;
/// Speed at which a rolling wheel begins to stir up dust.
const DUSTY_SPEED: f32 = 24.0;
/// And the speed at which it cannot stir up more.
const DUSTIEST_SPEED: f32 = 72.0;
/// [`WheelState::slip`] of a tyre at the limit of its grip, and of one that has let go. The best push
/// needs a little slip, so a car at full power is always somewhere below the first number.
const LETS_GO: [f32; 2] = [0.35, 0.85];
/// How fast rubber has to rub over the ground until it starts to smoke, and until it smokes for all it
/// is worth, in units/s. Slip alone is not enough: at walking pace it is large and heats nothing.
const SMOKES: [f32; 2] = [7.0, 26.0];
/// The same for the first and for the darkest line on a floor.
const MARKS: [f32; 2] = [3.5, 21.0];
/// Width of an ordinary tyre: wider ones make bigger clouds.
const NORMAL_WIDTH: f32 = 0.8;

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// Speed of the rubber over the ground in units/s: 0 for a wheel that rolls, however fast that is.
pub fn rubbing(car: &CarItem, index: usize) -> f32 {
    let spec = car.vehicle.spec();
    let (wheel, state) = (&spec.wheels[index], &car.wheels.each[index]);
    let turning = car.turning.map_or(Vec3::ZERO, |turning| turning.0);
    let ground = car.velocity.0 + turning.cross(state.point - car.at.translation);
    let up = car.direction(Vec3::Y);
    let ahead = Quat::from_axis_angle(up, state.steer) * car.direction(Vec3::NEG_Z);
    let [along, across] = slides(ground, ahead, up, state.spin_speed * wheel.radius);
    // The rollers of a mecanum wheel run sideways without rubbing.
    if spec.drive == DriveKind::Mecanum {
        along.abs()
    } else {
        along.hypot(across)
    }
}

/// How fast a tyre slides along and across the way it points. `ground`: how fast the car moves over the
/// ground there, `rim`: how fast the tread runs.
fn slides(ground: Vec3, ahead: Vec3, up: Vec3, rim: f32) -> [f32; 2] {
    [rim - ground.dot(ahead), ground.dot(ahead.cross(up))]
}

/// How much a tyre smokes, 0 to 1.
fn smokes(slip: f32, rubbing: f32) -> f32 {
    ramp(LETS_GO[0], LETS_GO[1], slip) * ramp(SMOKES[0], SMOKES[1], rubbing)
}

/// How much rubber it leaves on a floor, 0 to 1.
pub fn leaves_rubber(slip: f32, rubbing: f32) -> f32 {
    ramp(LETS_GO[0] * 0.7, LETS_GO[1], slip) * ramp(MARKS[0], MARKS[1], rubbing)
}

pub fn roll(fx: &mut Fx, car: &CarItem, memory: &mut CarFx, step: f32) {
    let spec = car.vehicle.spec();
    let velocity = car.velocity.0;
    let speed = velocity.length();
    if spec.drive == DriveKind::Hover {
        cushion(fx, car, memory, step);
        return;
    }
    // Tanks have many small wheels in one belt: each one adds less.
    let share = (4.0 / spec.wheels.len() as f32).min(1.0);
    for (i, wheel) in spec.wheels.iter().enumerate() {
        let state = &car.wheels.each[i];
        if !state.contact {
            continue;
        }
        let slide = smokes(state.slip, rubbing(car, i)) * state.load.min(1.2) * share;
        let rolling = ramp(DUSTY_SPEED, DUSTIEST_SPEED, speed) * share;
        let pace = (state.spin_speed * wheel.radius).abs().max(speed);
        let wet = matches!(
            state.surface,
            GroundSurface::Soda | GroundSurface::Oil | GroundSurface::Glue
        );
        let bare = car.status.is_popped(i) && is_hard(state.surface) && speed > 8.5;
        if slide < 0.02 && rolling < 0.01 && !wet && !bare {
            continue;
        }
        let forward = car.direction(Vec3::NEG_Z);
        let spot = Spot {
            floor: state.point.y,
            ground: state.surface,
            ..memory.spot(state.point + state.normal * 0.12)
        };
        // The tyre throws backwards what it tears loose.
        let thrown = -forward * state.spin_speed.signum() * pace * 0.16 * state.slip;
        let size = (wheel.width / NORMAL_WIDTH).clamp(0.7, 1.9);
        match state.surface {
            GroundSurface::Carpet | GroundSurface::Fabric => {
                fluff(fx, spot, velocity, thrown, slide, rolling, size, step);
            }
            _ if wet => spray(fx, spot, velocity, thrown, pace, share, step),
            _ => {
                smoke(fx, spot, velocity, thrown, slide, size, step);
                dust_cloud(fx, spot, velocity, rolling, size, step);
            }
        }
        if bare {
            fx.spark_burst(
                spot,
                SparkBurst {
                    count: 70.0 * step * ramp(6.0, 54.0, speed).max(0.2),
                    axis: -velocity.normalize_or(Vec3::Z) + Vec3::Y * 0.4,
                    angle: 0.5,
                    speed: [speed * 0.25, speed * 1.1],
                    life: [0.12, 0.4],
                    size: 0.032,
                    ..default()
                },
            );
        }
    }
}

/// Burnt rubber: a veil behind a tyre that slides, thin enough to see the car through it. Many large,
/// faint puffs instead of a few dense ones, which looked like popcorn. Not quite white, or the side
/// in the sun would lose its warm colour.
fn smoke(fx: &mut Fx, spot: Spot, velocity: Vec3, thrown: Vec3, slide: f32, size: f32, step: f32) {
    if slide < 0.02 {
        return;
    }
    let color = WHITE_SMOKE.mix(&dust(spot.ground), 0.25);
    for _ in 0..fx.count(spot.at, SMOKE_RATE * slide.sqrt() * step) {
        // Born somewhere between the last picture and this one: a band, not a row of balls.
        let ago = fx.dice.unit() * step;
        let puff = Puff {
            position: spot.at - velocity * ago + fx.dice.ball() * 0.2 * size,
            velocity: velocity * fx.dice.range(0.08, 0.30)
                + thrown * fx.dice.range(0.4, 1.0)
                + fx.dice.around(Vec3::Y) * fx.dice.range(0.5, 5.0)
                + Vec3::Y * fx.dice.range(0.5, 4.0),
            delay: -ago,
            life: fx.dice.range(0.5, 1.1),
            size: [0.35 * size, fx.dice.range(1.5, 2.9) * size],
            drag: 3.2,
            lift: 2.2,
            swirl: 1.1,
            spin: fx.dice.range(-1.2, 1.2),
            color: shade(color, fx.dice.range(0.62, 0.80)),
            opacity: 0.04 + 0.10 * slide.min(1.0),
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// House dust that whirls up behind a fast car.
fn dust_cloud(fx: &mut Fx, spot: Spot, velocity: Vec3, amount: f32, size: f32, step: f32) {
    for _ in 0..fx.count(spot.at, DUST_RATE * amount * step) {
        let ago = fx.dice.unit() * step;
        let puff = Puff {
            position: spot.at - velocity * ago + fx.dice.ball() * 0.2,
            velocity: velocity * fx.dice.range(0.1, 0.3)
                + fx.dice.around(Vec3::Y) * fx.dice.range(1.0, 5.0)
                + Vec3::Y * fx.dice.range(1.0, 4.0),
            delay: -ago,
            life: fx.dice.range(0.5, 1.2),
            size: [0.3 * size, fx.dice.range(0.9, 1.9) * size],
            drag: 3.5,
            lift: 0.5,
            swirl: 0.9,
            spin: fx.dice.range(-1.0, 1.0),
            color: dust(spot.ground),
            opacity: 0.02 + 0.05 * amount.min(1.0),
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

#[expect(clippy::too_many_arguments)]
fn fluff(
    fx: &mut Fx,
    spot: Spot,
    velocity: Vec3,
    thrown: Vec3,
    slide: f32,
    rolling: f32,
    size: f32,
    step: f32,
) {
    dust_cloud(fx, spot, velocity, slide * 2.4 + rolling, size, step);
    let rate = FLUFF_RATE * slide + 9.0 * rolling;
    for _ in 0..fx.count(spot.at, rate * step) {
        let length = fx.dice.range(0.03, 0.085);
        let puff = Puff {
            look: PuffLook::Fibre,
            position: spot.at + fx.dice.ball() * 0.2,
            velocity: velocity * fx.dice.range(0.1, 0.5)
                + thrown * fx.dice.range(0.5, 1.4)
                + fx.dice.around(Vec3::Y) * fx.dice.range(1.0, 7.0)
                + Vec3::Y * fx.dice.range(4.0, 16.0),
            life: fx.dice.range(1.0, 2.4),
            size: [length, length],
            drag: 4.0,
            lift: -9.0,
            swirl: 1.3,
            spin: fx.dice.range(1.0, 4.0),
            color: shade(bit_color(spot.ground), fx.dice.range(0.5, 1.1)),
            opacity: fx.dice.range(0.6, 1.0),
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

fn spray(fx: &mut Fx, spot: Spot, velocity: Vec3, thrown: Vec3, pace: f32, share: f32, step: f32) {
    let fast = ramp(6.0, 72.0, pace);
    if fast <= 0.0 {
        return;
    }
    let sticky = spot.ground == GroundSurface::Glue;
    let rate = if sticky { 14.0 } else { 70.0 };
    let back = (thrown - velocity * 0.25).normalize_or(Vec3::Y);
    drops(
        fx,
        spot,
        back + Vec3::Y * 0.7,
        bit_color(spot.ground),
        rate * fast * share * step,
        0.7,
        [4.0, 8.0 + pace * 0.45],
    );
}

/// The air cushion of a hovercraft blows the dust away in a ring.
fn cushion(fx: &mut Fx, car: &CarItem, memory: &CarFx, step: f32) {
    let spec = car.vehicle.spec();
    let hem = Vec2::new(spec.size.x, spec.size.z) * 0.45;
    for (i, _) in spec.wheels.iter().enumerate() {
        let pad = &car.wheels.each[i];
        if !pad.contact {
            continue;
        }
        let spot = Spot {
            floor: pad.point.y,
            ground: pad.surface,
            ..memory.spot(pad.point)
        };
        let wet = matches!(pad.surface, GroundSurface::Soda | GroundSurface::Oil);
        for _ in 0..fx.count(spot.at, 9.0 * step) {
            let out = fx.dice.around(Vec3::Y);
            let edge = Vec3::new(out.x * hem.x, 0.0, out.z * hem.y);
            let at = car.point(edge).with_y(pad.point.y + 0.15);
            if wet {
                let drop = Spot { at, ..spot };
                drops(
                    fx,
                    drop,
                    out + Vec3::Y * 0.4,
                    bit_color(pad.surface),
                    3.0,
                    0.4,
                    [6.0, 22.0],
                );
                continue;
            }
            let puff = Puff {
                position: at,
                velocity: car.direction(out).with_y(0.0) * fx.dice.range(12.0, 26.0)
                    + car.velocity.0 * 0.35
                    + Vec3::Y * fx.dice.range(0.5, 3.0),
                life: fx.dice.range(0.35, 0.7),
                size: [0.35, fx.dice.range(1.1, 1.9)],
                drag: 5.0,
                lift: 1.0,
                swirl: 0.8,
                spin: fx.dice.range(-1.5, 1.5),
                color: dust(pad.surface),
                opacity: 0.10,
                floor: spot.floor,
                light: spot.light,
                ..default()
            };
            fx.puff(puff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How fast a tyre rubs that points ahead while the car moves `drift` radians beside that.
    fn rubs(speed: f32, drift: f32, rim: f32) -> f32 {
        let ground = Quat::from_rotation_y(drift) * Vec3::NEG_Z * speed;
        let [along, across] = slides(ground, Vec3::NEG_Z, Vec3::Y, rim);
        along.hypot(across)
    }

    #[test]
    fn a_rolling_tyre_makes_no_smoke() {
        // Full power at any speed: the tread runs a little ahead of the ground. Even if the physics
        // calls that a full slide, nothing burns.
        for speed in [3.0, 18.0, 36.0, 60.0] {
            assert_eq!(smokes(1.0, rubs(speed, 0.0, speed * 1.05 + 3.0)), 0.0);
        }
        // Creeping along with locked wheels squeals, but it burns nothing either.
        assert_eq!(smokes(1.0, rubs(5.0, 0.0, 0.0)), 0.0);
        // Neither does a fast bend at the limit of the grip.
        assert_eq!(smokes(0.3, rubs(48.0, 0.2, 48.0)), 0.0);
    }

    #[test]
    fn a_sliding_tyre_smokes_and_marks_more_the_faster_it_rubs() {
        let drift = rubs(36.0, 0.5, 35.0);
        assert!(drift > 16.8 && drift < 18.6, "{drift}");
        assert!(smokes(0.95, drift) > 0.4 && smokes(0.95, drift) < 0.8);
        // Wheels that spin at the start, and locked ones at full speed.
        assert_eq!(smokes(1.0, rubs(3.0, 0.0, 30.0)), 1.0);
        assert_eq!(smokes(1.0, rubs(36.0, 0.0, 0.0)), 1.0);
        assert!(leaves_rubber(0.95, drift) > smokes(0.95, drift));
        assert!(leaves_rubber(0.95, 7.0) < 0.3);
        assert_eq!(leaves_rubber(0.1, 36.0), 0.0);
    }
}
