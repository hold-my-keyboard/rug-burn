//! What a shot looks like where it leaves, and on its way.

use super::blasts::{Bolt, bolt};
use super::kit::{Fx, Ring, SparkBurst, Spot, shade};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Speed at which the streak of an instant shot crosses the room.
const TRACER_SPEED: f32 = 1500.0;
/// Half the thickness of that streak.
const TRACER_WIDTH: f32 = 0.024;

/// A weapon went off.
pub fn muzzle(fx: &mut Fx, weapon: DamageSource, at: Vec3, direction: Vec3) {
    use PrimaryWeapon as P;
    use SecondaryWeapon as S;
    let direction = direction.normalize_or(Vec3::NEG_Z);
    let spot = fx.spot(at);
    match weapon {
        DamageSource::Primary(P::NailGatling) => {
            burst(fx, spot, direction, 0.85, 70_000.0);
        }
        DamageSource::Primary(P::Mortar) => {
            burst(fx, spot, direction, 2.0, 1_100_000.0);
            powder_smoke(fx, spot, direction, 2.0, 10.0);
            // The pressure sweeps the ground clean.
            if at.y - spot.floor < 6.0 {
                super::blasts::dust_skirt(fx, spot, 9.0, 24.0, 40.0);
            }
        }
        DamageSource::Primary(P::RailZapper) => {
            fx.flash(Flash {
                at,
                color: ARC_LIGHT,
                candela: 600_000.0,
                radius: 0.4,
                life: 0.12,
            });
            fx.glow_at(at, 2.0, 0.08, electric(40_000.0));
            fx.ring(Ring {
                at: at + direction * 0.4,
                axis: direction,
                size: [0.2, 2.4],
                life: 0.16,
                color: electric(8_000.0),
                ..default()
            });
        }
        // The flame itself runs as long as the trigger is held; see `cars`.
        DamageSource::Primary(P::Torch) => {}
        DamageSource::Primary(P::SawLauncher) => {
            fx.spark_burst(
                spot,
                SparkBurst {
                    count: 14.0,
                    axis: direction,
                    angle: 0.5,
                    speed: [20.0, 80.0],
                    ..default()
                },
            );
            powder_smoke(fx, spot, direction, 0.6, 4.0);
        }
        DamageSource::Secondary(S::HomingMissiles) => {
            burst(fx, spot, -direction, 1.0, 240_000.0);
            powder_smoke(fx, spot, -direction, 1.2, 8.0);
        }
        DamageSource::Secondary(S::GlueDispenser | S::OilDispenser) => {
            splutter(fx, spot, direction, weapon);
        }
        _ => {}
    }
}

/// Flash, glow and light in front of a barrel. `size` is the length of the flame.
fn burst(fx: &mut Fx, spot: Spot, direction: Vec3, size: f32, candela: f32) {
    let at = spot.at + direction * size * 0.45;
    fx.flash(Flash {
        at,
        color: FLASH_LIGHT,
        candela,
        radius: size * 0.25,
        life: 0.045,
    });
    let warmth = fx.dice.range(2700.0, 3300.0);
    fx.spark(Spark {
        shape: SparkShape::Flash,
        position: at,
        velocity: direction * size * 6.0,
        life: 0.045,
        size: [size * 1.25, size * 0.9],
        lift: 0.0,
        color: glow(warmth, 34_000.0),
        fade: 0.8,
        ..default()
    });
    fx.glow_at(at, size * 1.3, 0.05, glow(warmth, 10_000.0));
    // One long tongue out of the barrel, short ones to the sides.
    for i in 0..4 {
        let (angle, length, width) = if i == 0 {
            (0.05, 2.6, 0.30)
        } else {
            (0.75, 1.2, 0.15)
        };
        let along = fx.dice.cone(direction, angle);
        let jet = Spark {
            shape: SparkShape::Jet,
            position: spot.at,
            axis: along * size * length * fx.dice.range(0.7, 1.15),
            life: 0.042,
            size: [size * width, size * width * 0.6],
            lift: 0.0,
            color: glow(warmth * 0.92, fx.dice.range(24_000.0, 46_000.0)),
            fade: 0.6,
            ..default()
        };
        fx.spark(jet);
    }
    let puff = Puff {
        position: at,
        velocity: direction * size * 22.0,
        life: fx.dice.range(0.35, 0.6),
        size: [size * 0.35, size * 1.1],
        drag: 9.0,
        lift: 3.0,
        swirl: size * 0.3,
        spin: fx.dice.range(-1.0, 1.0),
        color: GREY_SMOKE,
        opacity: 0.22,
        floor: spot.floor,
        light: spot.light,
        ..default()
    };
    fx.puff(puff);
}

/// White smoke pushed out of a barrel.
fn powder_smoke(fx: &mut Fx, spot: Spot, direction: Vec3, size: f32, count: f32) {
    for _ in 0..fx.count(spot.at, count) {
        let along = fx.dice.cone(direction, 0.55);
        let puff = Puff {
            position: spot.at + along * size * 0.4,
            velocity: along * size * fx.dice.range(5.0, 24.0),
            delay: fx.dice.range(0.0, 0.03),
            life: fx.dice.range(0.6, 1.3),
            size: [size * 0.35, size * fx.dice.range(1.0, 1.7)],
            drag: 6.0,
            lift: 3.5,
            swirl: size * 0.6,
            spin: fx.dice.range(-0.8, 0.8),
            color: shade(WHITE_SMOKE, fx.dice.range(0.7, 1.0)),
            opacity: 0.17,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Drops from the nozzle of a sprayer.
fn splutter(fx: &mut Fx, spot: Spot, direction: Vec3, weapon: DamageSource) {
    let glue = weapon == DamageSource::Secondary(SecondaryWeapon::GlueDispenser);
    let color = bit_color(if glue {
        GroundSurface::Glue
    } else {
        GroundSurface::Oil
    });
    super::impacts::drops(fx, spot, direction, color, 10.0, 0.35, [10.0, 34.0]);
}

/// Path of an instant shot.
pub fn tracer(fx: &mut Fx, weapon: DamageSource, from: Vec3, to: Vec3) {
    let span = to - from;
    let length = span.length();
    if length < 1.0 {
        return;
    }
    match weapon {
        DamageSource::Primary(PrimaryWeapon::RailZapper) => rail_beam(fx, from, to),
        _ => fx.spark(nail_streak(from, span / length, length)),
    }
}

/// A nail on its way: a thin needle of light that fades towards its tail.
fn nail_streak(from: Vec3, direction: Vec3, length: f32) -> Spark {
    Spark {
        position: from,
        velocity: direction * TRACER_SPEED,
        life: (length / TRACER_SPEED - 0.004).max(0.004),
        size: [TRACER_WIDTH; 2],
        drag: 0.0,
        lift: 0.0,
        stretch: 0.010,
        color: glow(2700.0, 60_000.0),
        fade: 0.0,
        bounce: 0.0,
        ..default()
    }
}

/// A straight bolt with a spiral of sparks and lightning around it.
fn rail_beam(fx: &mut Fx, from: Vec3, to: Vec3) {
    let span = to - from;
    let length = span.length();
    let direction = span / length;
    for (size, life, nits) in [
        (0.045, 0.30, 260_000.0),
        (0.16, 0.16, 60_000.0),
        (0.9, 0.10, 2_600.0),
    ] {
        fx.spark(Spark {
            shape: SparkShape::Beam,
            position: from,
            axis: span,
            life,
            size: [size, size * 0.25],
            lift: 0.0,
            color: electric(nits),
            fade: 1.5,
            ..default()
        });
    }
    for share in [0.15, 0.5, 0.85] {
        fx.flash(Flash {
            at: from + span * share,
            color: ARC_LIGHT,
            candela: 140_000.0,
            radius: 0.3,
            life: 0.12,
        });
    }
    let (side, up) = direction.any_orthonormal_pair();
    let turns = (length / 0.9).min(170.0);
    for i in 0..fx.count(from + span * 0.5, turns) {
        let t = i as f32 * 0.9 / length;
        if t > 1.0 {
            break;
        }
        let (s, c) = (i as f32 * 0.75).sin_cos();
        let out = side * c + up * s;
        let life = fx.dice.range(0.22, 0.55);
        let spark = Spark {
            shape: SparkShape::Glow,
            position: from + span * t + out * 0.32,
            velocity: out * fx.dice.range(1.5, 4.0),
            life,
            size: [0.10, 0.03],
            drag: 3.0,
            lift: 0.0,
            color: electric(26_000.0),
            fade: 1.0,
            ..default()
        };
        fx.spark(spark);
    }
    let pieces = (length / 16.0).ceil().min(14.0) as usize;
    for i in 0..pieces {
        let a = from + span * (i as f32 / pieces as f32);
        let b = from + span * ((i + 1) as f32 / pieces as f32);
        bolt(
            fx,
            a,
            b,
            Bolt {
                life: 0.09,
                size: 0.03,
                nits: 60_000.0,
                jitter: 0.05,
                ..default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracer_is_a_needle_that_ends_where_it_hits() {
        for length in [2.0, 40.0, 300.0] {
            let streak = nail_streak(Vec3::ZERO, Vec3::X, length);
            assert!(2.0 * streak.size[0].max(streak.size[1]) <= 0.05);
            // The shader draws it a little ahead of its time.
            let last = streak.velocity.x * (streak.life + 0.004);
            assert!(last <= length.max(12.0) + 0.01, "{last} of {length}");
        }
    }
}
