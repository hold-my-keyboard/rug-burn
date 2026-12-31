//! Bumps, landings, pickups, puddles: things that happen in the room.

use super::kit::{Fx, Ring, SparkBurst, Spot, daylight, paint, shade, to_the_eye};
use super::lights::Flash;
use super::palette::*;
use super::{blasts, impacts};
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Contact impulse of a hit that makes a spectacular shower of sparks.
const HARD_RAM: f32 = 3400.0;
/// Most seconds a sparkle lives.
const SPARKLE_LIFE: f32 = 0.4;

/// Two things met. `metal`: both were vehicles.
pub fn ram(fx: &mut Fx, point: Vec3, normal: Vec3, strength: f32, metal: bool) {
    let power = (strength / HARD_RAM).clamp(0.05, 1.6);
    let normal = normal.normalize_or(Vec3::Y);
    let spot = fx.spot(point);
    let ground = fx.surface_at(point, normal);
    if metal || is_hard(ground) {
        for axis in [normal, -normal] {
            fx.spark_burst(
                spot,
                SparkBurst {
                    count: 14.0 * power,
                    axis: axis + Vec3::Y * 0.5,
                    angle: 1.2,
                    speed: [14.0, 40.0 + 50.0 * power],
                    life: [0.12, 0.5],
                    size: 0.040,
                    kelvin: 2500.0,
                    ..default()
                },
            );
        }
        fx.glow_at(point, 0.7 * power.sqrt(), 0.05, glow(3000.0, 22_000.0));
    }
    if metal {
        impacts::bits_of(
            fx,
            spot,
            normal,
            Bits::Shards,
            paint(190, 190, 196),
            5.0 * power,
            power + 0.6,
        );
    } else {
        impacts::bits_of(
            fx,
            spot,
            normal,
            bits(ground),
            bit_color(ground),
            5.0 * power,
            power + 0.6,
        );
    }
    puffs_of_dust(
        fx,
        spot,
        dust(spot.ground),
        3.0 * power,
        1.4 * power.sqrt(),
        12.0,
        0.25,
    );
}

/// Dust going out in all directions.
fn puffs_of_dust(
    fx: &mut Fx,
    spot: Spot,
    color: LinearRgba,
    count: f32,
    size: f32,
    speed: f32,
    opacity: f32,
) {
    for _ in 0..fx.count(spot.at, count) {
        let away = fx.dice.away_from(Vec3::Y);
        let puff = Puff {
            position: spot.at + away * size * 0.2,
            velocity: away * speed * fx.dice.range(0.4, 1.0),
            life: fx.dice.range(0.4, 0.9),
            size: [size * 0.25, size * fx.dice.range(0.7, 1.2)],
            drag: 6.0,
            lift: 1.0,
            swirl: size * 0.3,
            spin: fx.dice.range(-1.0, 1.0),
            color,
            opacity,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Flattened: a flat ring of dust and a car's worth of plastic.
pub fn crushed(fx: &mut Fx, point: Vec3) {
    let spot = fx.spot(point);
    blasts::dust_skirt(fx, spot, 10.0, 40.0, 62.0);
    let low = Spot {
        at: point.with_y(spot.floor + 0.6),
        ..spot
    };
    for color in [paint(200, 44, 36), paint(40, 42, 48), paint(224, 224, 228)] {
        impacts::bits_of(fx, low, Vec3::Y, Bits::Shards, color, 9.0, 1.4);
    }
    impacts::bits_of(
        fx,
        low,
        Vec3::Y,
        Bits::Glass,
        paint(210, 232, 236),
        10.0,
        1.2,
    );
    fx.spark_burst(
        low,
        SparkBurst {
            count: 22.0,
            axis: Vec3::Y,
            angle: 1.5,
            speed: [30.0, 100.0],
            ..default()
        },
    );
}

/// Tyres thump down. `speed` is the downward speed.
pub fn landed(fx: &mut Fx, point: Vec3, speed: f32) {
    let power = ((speed - 6.0) / 28.0).clamp(0.0, 1.3);
    if power <= 0.0 {
        return;
    }
    let spot = fx.spot(point);
    blasts::dust_skirt(
        fx,
        spot,
        3.5 + 4.5 * power,
        8.0 + 16.0 * power,
        20.0 + 26.0 * power,
    );
    if bits(spot.ground) == Bits::Fluff {
        impacts::bits_of(
            fx,
            Spot {
                at: point.with_y(spot.floor + 0.3),
                ..spot
            },
            Vec3::Y,
            Bits::Fluff,
            bit_color(spot.ground),
            7.0 * power,
            1.0,
        );
    }
}

/// A few small sparkles in the colour of a thing you want. They stay near the place, or near the car
/// that has this `velocity`, and are gone before the player has to look around them.
fn sparkle(fx: &mut Fx, at: Vec3, velocity: Vec3, color: LinearRgba, count: f32, reach: f32) {
    for _ in 0..fx.count(at, count) {
        let out = fx.dice.around(Vec3::Y);
        let size = fx.dice.range(0.05, 0.12);
        let spark = Spark {
            shape: SparkShape::Glint,
            position: at + out * fx.dice.range(0.3, 1.0) * reach,
            velocity: velocity + out * fx.dice.range(1.0, 6.0) + Vec3::Y * fx.dice.range(3.0, 11.0),
            delay: fx.dice.range(0.0, 0.05),
            life: fx.dice.range(0.18, SPARKLE_LIFE),
            size: [size, size * 0.3],
            drag: 0.6,
            lift: -6.0,
            color: shade(color, fx.dice.range(0.5, 1.2)),
            fade: 0.8,
            ..default()
        };
        fx.spark(spark);
    }
}

/// Colour of light for each kind of pickup.
pub fn pickup_color(kind: PickupKind) -> LinearRgba {
    match kind {
        PickupKind::Repair => LinearRgba::rgb(0.10, 1.0, 0.28),
        PickupKind::Ammo => LinearRgba::rgb(1.0, 0.62, 0.10),
        PickupKind::Boost | PickupKind::Fuel => LinearRgba::rgb(0.10, 0.62, 1.0),
        PickupKind::Overcharge => LinearRgba::rgb(0.86, 0.20, 1.0),
        PickupKind::Shield => LinearRgba::rgb(0.55, 0.85, 1.0),
        PickupKind::SuperGun => LinearRgba::rgb(1.0, 0.62, 0.03),
        PickupKind::SuperItem => LinearRgba::rgb(1.0, 0.10, 0.05),
    }
}

/// Brightness of the rings and of the sparkles in this file, under the bed and in the sun.
const RING: [f32; 2] = [1_600.0, 9_000.0];
const SPARKLE: [f32; 2] = [6_000.0, 32_000.0];

/// Somebody took it. `velocity` is that of the car: all of it stays with the car.
pub fn picked_up(fx: &mut Fx, kind: PickupKind, point: Vec3, velocity: Vec3) {
    let color = pickup_color(kind);
    let day = daylight(fx.light_at(point));
    let (ring, sparks) = (to_the_eye(RING, day), to_the_eye(SPARKLE, day));
    fx.flash(Flash {
        at: point + Vec3::Y,
        color,
        candela: 22_000.0,
        radius: 0.6,
        life: 0.16,
    });
    fx.glow_at(point, 1.0, 0.08, shade(color, ring * 1.6));
    fx.ring(Ring {
        at: point,
        velocity: velocity + Vec3::Y * 4.0,
        size: [0.8, 2.6],
        life: 0.26,
        color: shade(color, ring),
        ..default()
    });
    sparkle(fx, point, velocity, shade(color, sparks), 8.0, 1.2);
}

pub fn pickup_ready(fx: &mut Fx, kind: PickupKind, point: Vec3) {
    let color = pickup_color(kind);
    let day = daylight(fx.light_at(point));
    fx.ring(Ring {
        at: point,
        size: [1.8, 0.4],
        life: 0.4,
        color: shade(color, to_the_eye(RING, day)),
        ..default()
    });
    sparkle(
        fx,
        point,
        Vec3::ZERO,
        shade(color, to_the_eye(SPARKLE, day)),
        5.0,
        0.8,
    );
}

/// A fresh car appears.
pub fn spawned(fx: &mut Fx, point: Vec3) {
    let spot = fx.spot(point);
    let color = LinearRgba::rgb(0.55, 0.85, 1.0);
    let day = daylight(spot.light);
    let (ring, sparks) = (to_the_eye(RING, day), to_the_eye(SPARKLE, day));
    fx.flash(Flash {
        at: point + Vec3::Y * 6.0,
        color,
        candela: 60_000.0,
        radius: 1.0,
        life: 0.3,
    });
    // Rings that rise around the car like a scanner, the first one brightest.
    for i in 0..3 {
        let share = i as f32 / 2.0;
        fx.ring(Ring {
            at: point.with_y(spot.floor + 0.3),
            velocity: Vec3::Y * 12.0,
            size: [4.6, 5.0],
            thickness: 0.016,
            delay: share * 0.18,
            life: 0.40,
            color: shade(color, ring * (1.2 - 0.7 * share)),
            ..default()
        });
    }
    sparkle(
        fx,
        point + Vec3::Y,
        Vec3::ZERO,
        shade(color, sparks),
        12.0,
        4.5,
    );
}

/// A car was lifted out of here.
pub fn vanished(fx: &mut Fx, point: Vec3) {
    sparkle(
        fx,
        point,
        Vec3::ZERO,
        LinearRgba::rgb(4_000.0, 6_200.0, 7_500.0),
        9.0,
        3.0,
    );
}

/// Went over a booster. `velocity` is that of the car.
pub fn boosted(fx: &mut Fx, point: Vec3, velocity: Vec3) {
    let color = LinearRgba::rgb(0.12, 0.70, 1.0);
    fx.flash(Flash {
        at: point + Vec3::Y,
        color,
        candela: 28_000.0,
        radius: 0.8,
        life: 0.2,
    });
    sparkle(
        fx,
        point + Vec3::Y * 0.4,
        velocity,
        shade(color, 8_000.0),
        9.0,
        2.4,
    );
}

pub fn tire_popped(fx: &mut Fx, point: Vec3) {
    let spot = fx.spot(point);
    puffs_of_dust(fx, spot, WHITE_SMOKE, 5.0, 1.8, 26.0, 0.4);
    impacts::bits_of(fx, spot, Vec3::Y, Bits::Shards, paint(26, 25, 25), 9.0, 1.1);
}

/// Something in the arena broke. The big pieces are bodies, see `remains`; this is the rest.
pub fn prop_broken(fx: &mut Fx, kind: PropKind, point: Vec3, direction: Vec3) {
    let spot = fx.spot(point);
    let away = (direction.normalize_or(Vec3::Y) + Vec3::Y).normalize_or(Vec3::Y);
    let (kind, color, smoke) = match kind {
        PropKind::LetterBlock | PropKind::Domino | PropKind::Pencil => (
            Bits::Splinters,
            paint(222, 180, 122),
            dust(GroundSurface::Hardwood),
        ),
        PropKind::Brick | PropKind::Ball => (
            Bits::Shards,
            paint(214, 40, 34),
            dust(GroundSurface::HardPlastic),
        ),
        PropKind::Marble => (
            Bits::Glass,
            paint(190, 226, 220),
            dust(GroundSurface::Glass),
        ),
        PropKind::Book | PropKind::Cardboard => (
            Bits::Paper,
            paint(236, 230, 214),
            dust(GroundSurface::Cardboard),
        ),
        PropKind::SodaCan => {
            fountain(fx, spot, away);
            return;
        }
    };
    impacts::bits_of(fx, spot, away, kind, color, 26.0, 1.8);
    puffs_of_dust(fx, spot, smoke, 8.0, 2.3, 30.0, 0.17);
}

/// A shaken can: brown foam in all directions.
fn fountain(fx: &mut Fx, spot: Spot, away: Vec3) {
    let foam = paint(226, 190, 150);
    impacts::drops(
        fx,
        spot,
        away,
        bit_color(GroundSurface::Soda),
        48.0,
        0.7,
        [25.0, 85.0],
    );
    for _ in 0..fx.count(spot.at, 34.0) {
        let along = fx.dice.cone(away, 0.45);
        let puff = Puff {
            position: spot.at,
            velocity: along * fx.dice.range(25.0, 90.0),
            delay: fx.dice.range(0.0, 0.40),
            life: fx.dice.range(0.35, 0.7),
            size: [0.18, fx.dice.range(0.5, 1.3)],
            drag: 3.0,
            lift: -38.0,
            swirl: 0.5,
            spin: fx.dice.range(-1.0, 1.0),
            color: foam,
            opacity: 0.34,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// A part breaks off a car.
pub fn part_torn_off(fx: &mut Fx, point: Vec3, velocity: Vec3) {
    let spot = fx.spot(point);
    let away = velocity.normalize_or(Vec3::Y);
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 16.0,
            axis: away,
            angle: 1.0,
            speed: [20.0, 75.0],
            ..default()
        },
    );
    impacts::bits_of(fx, spot, away, Bits::Shards, paint(188, 190, 196), 6.0, 1.2);
}

/// Fire jumps up.
pub fn ignited(fx: &mut Fx, point: Vec3, radius: f32) {
    let spot = fx.spot(point);
    fx.flash(Flash {
        at: point + Vec3::Y * 1.5,
        color: FIRE_LIGHT,
        candela: 20_000.0 * radius,
        radius: radius * 0.3,
        life: 0.4,
    });
    for _ in 0..fx.count(point, 5.0 + radius) {
        let out = fx.dice.around(Vec3::Y) * radius * fx.dice.unit().sqrt();
        let puff = Puff {
            look: PuffLook::Blast,
            position: point + out * 0.8 + Vec3::Y * 0.4,
            velocity: out * 1.5 + Vec3::Y * fx.dice.range(6.0, 16.0),
            delay: fx.dice.range(0.0, 0.12),
            life: fx.dice.range(0.5, 0.9),
            size: [0.35, fx.dice.range(1.0, 1.9)],
            drag: 3.0,
            lift: 12.0,
            swirl: 0.6,
            spin: fx.dice.range(-1.0, 1.0),
            color: DARK_SMOKE,
            heat: 1.0,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// A glob bursts on the ground.
pub fn splash(fx: &mut Fx, liquid: GroundSurface, point: Vec3, radius: f32) {
    let spot = fx.spot(point);
    let color = bit_color(liquid);
    for _ in 0..fx.count(point, 26.0) {
        let out = fx.dice.around(Vec3::Y);
        let velocity = out * radius * fx.dice.range(1.0, 3.4) + Vec3::Y * fx.dice.range(6.0, 20.0);
        let size = fx.dice.range(0.10, 0.34);
        let puff = Puff {
            look: PuffLook::Shard,
            position: point + out * 0.3 + Vec3::Y * 0.2,
            velocity,
            life: fx.dice.range(0.35, 0.8),
            size: [size, size * 0.7],
            drag: 0.8,
            lift: -GRAVITY,
            spin: 4.0,
            color,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// The lamp of a mine blinks. `warning`: somebody stepped on it.
pub fn mine_light(fx: &mut Fx, point: Vec3, warning: bool) {
    let color = if warning {
        LinearRgba::rgb(1.0, 0.03, 0.01)
    } else {
        LinearRgba::rgb(1.0, 0.45, 0.02)
    };
    let at = point + Vec3::Y * 0.5;
    fx.glow_at(at, 0.7, 0.09, shade(color, 6_000.0));
    fx.flash(Flash {
        at: at + Vec3::Y * 0.4,
        color,
        candela: 6_000.0,
        radius: 0.15,
        life: 0.10,
    });
}
