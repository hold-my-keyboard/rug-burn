//! Where a shot lands: sparks, splinters, fluff, shards, drops.

use super::kit::{Fx, SparkBurst, Spot, Stain, shade};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use core_sim::fx::HitMaterial;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// How hard a weapon hits, 1 = one nail.
fn force(weapon: DamageSource) -> f32 {
    use PrimaryWeapon as P;
    match weapon {
        DamageSource::Primary(P::NailGatling) => 1.0,
        DamageSource::Primary(P::Mortar) => 4.0,
        DamageSource::Primary(P::RailZapper) => 5.0,
        DamageSource::Primary(P::Torch) => 0.0,
        DamageSource::Primary(P::SawLauncher) => 2.6,
        _ => 1.5,
    }
}

pub fn impact(fx: &mut Fx, weapon: DamageSource, point: Vec3, normal: Vec3, material: HitMaterial) {
    let force = force(weapon);
    if force == 0.0 {
        return;
    }
    let normal = normal.normalize_or(Vec3::Y);
    let spot = fx.spot(point + normal * 0.05);
    let ground = fx.surface_at(point, normal);
    if material == HitMaterial::Vehicle {
        metal(fx, spot, normal, force);
        if fx.dice.chance(0.3 * force) {
            bits_of(
                fx,
                spot,
                normal,
                Bits::Shards,
                paint_chip(),
                2.0 * force,
                force,
            );
        }
    } else {
        // The simulation knows four kinds; the surface itself knows better.
        let kind = match (material, bits(ground)) {
            (HitMaterial::Soft, kind) if kind != Bits::Paper => Bits::Fluff,
            (HitMaterial::Plastic, _) => Bits::Shards,
            (_, kind) => kind,
        };
        hole(fx, spot, normal, ground, kind, force);
    }
    if weapon == DamageSource::Primary(PrimaryWeapon::RailZapper) {
        rail_hit(fx, spot, normal);
    }
}

/// Bare metal and paint under the paint of a toy car.
fn paint_chip() -> LinearRgba {
    super::kit::paint(180, 182, 188)
}

/// Sparks off a car body.
fn metal(fx: &mut Fx, spot: Spot, normal: Vec3, force: f32) {
    let f = force.sqrt();
    fx.glow_at(spot.at, 0.50 * f, 0.05, glow(3200.0, 30_000.0));
    fx.flash(Flash {
        at: spot.at + normal * 0.4,
        color: FLASH_LIGHT,
        candela: 25_000.0 * force,
        radius: 0.1,
        life: 0.04,
    });
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 11.0 * force.min(3.5),
            axis: normal,
            angle: 1.25,
            speed: [18.0, 70.0 * f],
            life: [0.12, 0.45],
            size: 0.045,
            kelvin: 2700.0,
            nits: 75_000.0,
            ..default()
        },
    );
}

/// A hit on something of the room.
fn hole(fx: &mut Fx, spot: Spot, normal: Vec3, ground: GroundSurface, kind: Bits, force: f32) {
    let f = force.sqrt();
    let hard = matches!(kind, Bits::Metal | Bits::Glass);
    let sparks = match kind {
        Bits::Metal => 11.0,
        Bits::Glass | Bits::Shards | Bits::Splinters => 3.5,
        _ => 0.0,
    };
    if sparks > 0.0 {
        fx.spark_burst(
            spot,
            SparkBurst {
                count: sparks * force,
                axis: normal,
                angle: 1.1,
                speed: [15.0, 55.0 * f],
                life: [0.08, 0.28],
                size: 0.032,
                ..default()
            },
        );
    }
    let (bits, amount) = match kind {
        Bits::Splinters => (3.0, 0.9),
        Bits::Fluff => (9.0, 1.0),
        Bits::Paper => (3.0, 0.7),
        Bits::Shards => (3.0, 0.5),
        Bits::Glass => (4.0, 0.3),
        Bits::Metal => (0.0, 0.35),
        Bits::Wet => (6.0, 0.0),
    };
    bits_of(fx, spot, normal, kind, bit_color(ground), bits * force, f);
    if ground == GroundSurface::Fabric {
        feathers(fx, spot, normal, 0.8 * force);
    }
    if amount == 0.0 {
        return;
    }
    if kind == Bits::Fluff {
        // Hot metal singes the fibres.
        let singed = Stain {
            radius: 0.40 * f * fx.dice.range(0.8, 1.25),
            strength: 0.5,
            life: 30.0,
            ..default()
        };
        fx.stain(spot.at, normal, ground, singed);
    } else {
        let tint = match kind {
            Bits::Splinters => LinearRgba::rgb(0.16, 0.10, 0.06),
            Bits::Paper => LinearRgba::rgb(0.22, 0.16, 0.11),
            _ => LinearRgba::rgb(0.30, 0.30, 0.31),
        };
        let chip = Stain {
            kind: MarkKind::Chip,
            radius: 0.30 * f * fx.dice.range(0.8, 1.25),
            strength: 0.9,
            tint,
            life: 45.0,
        };
        fx.stain(spot.at, normal, ground, chip);
    }
    // A little jet of dust straight out of the hole.
    let color = dust(ground);
    for _ in 0..fx.count(spot.at, 2.0 + 1.5 * f) {
        let along = fx.dice.cone(normal, if hard { 0.9 } else { 0.5 });
        let puff = Puff {
            position: spot.at + normal * 0.1,
            velocity: along * fx.dice.range(8.0, 24.0) * f,
            life: fx.dice.range(0.3, 0.7),
            size: [0.10 * f, fx.dice.range(0.5, 1.0) * f],
            drag: 8.0,
            lift: -1.0,
            swirl: 0.3 * f,
            spin: fx.dice.range(-1.5, 1.5),
            color,
            opacity: 0.42 * amount,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Solid little things that fly off and stay on the floor for a while.
pub fn bits_of(
    fx: &mut Fx,
    spot: Spot,
    normal: Vec3,
    kind: Bits,
    color: LinearRgba,
    count: f32,
    force: f32,
) {
    let (look, size, speed, drag, fall, spin) = match kind {
        Bits::Splinters => (PuffLook::Splinter, 0.26, 26.0, 1.2, 1.0, 22.0),
        Bits::Fluff => (PuffLook::Fibre, 0.08, 18.0, 5.0, 0.16, 2.5),
        Bits::Paper => (PuffLook::Paper, 0.26, 18.0, 4.0, 0.30, 7.0),
        Bits::Shards => (PuffLook::Shard, 0.17, 28.0, 0.8, 1.0, 26.0),
        Bits::Glass => (PuffLook::Glass, 0.15, 30.0, 0.8, 1.0, 26.0),
        Bits::Metal => return,
        Bits::Wet => {
            drops(fx, spot, normal, color, count, 0.9, [8.0, 26.0]);
            return;
        }
    };
    // Half lengths. Fluff lies where it came from, so only its shades set it apart.
    let darkest = if kind == Bits::Fluff { 0.42 } else { 0.75 };
    for _ in 0..fx.count(spot.at, count) {
        let along = fx.dice.cone(normal, 1.0);
        let scale = fx.dice.range(0.55, 1.3) * size;
        let puff = Puff {
            look,
            position: spot.at + normal * 0.1,
            velocity: along * speed * fx.dice.range(0.35, 1.0) * force.min(2.5) + Vec3::Y * 4.0,
            life: fx.dice.range(1.3, 3.0),
            size: [scale, scale],
            drag,
            lift: -core_sim::units::GRAVITY * fall,
            swirl: if fall < 0.5 { 1.2 } else { 0.0 },
            spin: spin * fx.dice.range(0.5, 1.3),
            color: shade(color, fx.dice.range(darkest, 1.15)),
            opacity: 1.0,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Down from a pillow: it shoots out, stops at once and sails to the ground.
pub fn feathers(fx: &mut Fx, spot: Spot, normal: Vec3, count: f32) {
    for _ in 0..fx.count(spot.at, count) {
        let size = fx.dice.range(0.35, 0.85);
        let puff = Puff {
            look: PuffLook::Feather,
            position: spot.at + normal * 0.2,
            velocity: fx.dice.cone(normal, 0.9) * fx.dice.range(20.0, 60.0),
            life: fx.dice.range(2.5, 4.5),
            size: [size, size],
            drag: 4.5,
            lift: -9.0,
            swirl: 3.5,
            spin: fx.dice.range(2.0, 4.0),
            color: LinearRgba::rgb(0.86, 0.85, 0.82),
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Drops of a liquid.
pub fn drops(
    fx: &mut Fx,
    spot: Spot,
    axis: Vec3,
    color: LinearRgba,
    count: f32,
    angle: f32,
    speed: [f32; 2],
) {
    for _ in 0..fx.count(spot.at, count) {
        let velocity = fx.dice.cone(axis, angle) * fx.dice.range(speed[0], speed[1]);
        let size = fx.dice.range(0.06, 0.20);
        let puff = Puff {
            look: PuffLook::Shard,
            position: spot.at,
            velocity,
            life: fx.dice.range(0.4, 0.9),
            size: [size, size * 0.8],
            drag: 0.6,
            lift: -core_sim::units::GRAVITY,
            spin: 3.0,
            color,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// The rail leaves a glowing wound and lightning looking for a way out.
fn rail_hit(fx: &mut Fx, spot: Spot, normal: Vec3) {
    fx.flash(Flash {
        at: spot.at + normal * 0.6,
        color: ARC_LIGHT,
        candela: 450_000.0,
        radius: 0.4,
        life: 0.16,
    });
    fx.stain(
        spot.at,
        normal,
        spot.ground,
        Stain {
            radius: 1.5,
            ..default()
        },
    );
    fx.glow_at(spot.at, 2.4, 0.10, electric(50_000.0));
    fx.glow_at(spot.at, 0.7, 0.7, glow(1700.0, 16_000.0));
    for _ in 0..6 {
        let away = fx.dice.away_from(normal);
        let to = spot.at + away * fx.dice.range(1.5, 4.5);
        super::blasts::bolt(
            fx,
            spot.at,
            to.with_y(to.y.max(spot.floor + 0.05)),
            super::blasts::Bolt {
                delay: 0.02,
                life: 0.12,
                size: 0.04,
                ..default()
            },
        );
    }
}
