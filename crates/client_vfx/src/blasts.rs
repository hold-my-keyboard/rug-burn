//! Everything that goes boom.

use super::kit::{Fx, Ring, SparkBurst, Spot, Stain, shade};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use render_rt::prelude::*;

/// A fireball in layers: flash, fire, shock ring, sparks, a skirt of dust, smoke.
pub fn explosion(fx: &mut Fx, at: Vec3, radius: f32) {
    let spot = fx.spot(at);
    let r = radius;
    let grounded = at.y - spot.floor < r * 0.5;
    let heart = if grounded {
        at.with_y(at.y.max(spot.floor + r * 0.14))
    } else {
        at
    };

    // The flash is over before the eye has understood it.
    fx.flash(Flash {
        at: heart,
        color: FLASH_LIGHT,
        candela: 30_000.0 * r * r,
        radius: r * 0.10,
        life: 0.10,
    });
    fx.flash(Flash {
        at: heart + Vec3::Y * r * 0.2,
        color: FIRE_LIGHT,
        candela: 10_000.0 * r * r,
        radius: r * 0.22,
        life: 0.55,
    });
    fx.glow_at(heart, r * 0.5, 0.06, glow(4200.0, 22_000.0));
    fx.spark(Spark {
        shape: SparkShape::Flash,
        position: heart,
        life: 0.06,
        size: [r * 0.75, r * 0.95],
        lift: 0.0,
        color: glow(3600.0, 45_000.0),
        fade: 0.7,
        ..default()
    });

    fireball(fx, spot, heart, r, grounded);
    if grounded {
        let scorch = Stain {
            radius: r * fx.dice.range(0.36, 0.46),
            strength: if is_hard(spot.ground) { 0.85 } else { 0.65 },
            ..default()
        };
        fx.stain(at.with_y(spot.floor), Vec3::Y, spot.ground, scorch);
    }

    fx.ring(Ring {
        at: heart.with_y(if grounded { spot.floor + 0.25 } else { heart.y }),
        size: [r * 0.12, r * 1.05],
        thickness: 0.045,
        life: 0.14,
        color: glow(5200.0, 5_000.0),
        ..default()
    });

    fx.spark_burst(
        Spot { at: heart, ..spot },
        SparkBurst {
            count: 30.0 + r * 2.0,
            axis: Vec3::Y,
            angle: if grounded { 1.45 } else { 3.1 },
            speed: [r * 2.0, r * 10.0],
            life: [0.25, 0.85],
            size: 0.055,
            kelvin: 2500.0,
            nits: 80_000.0,
            drag: 2.2,
            stretch: 0.02,
        },
    );

    if grounded {
        dust_skirt(fx, spot, r, 34.0, r * 6.0);
    }
    for _ in 0..fx.count(at, 7.0) {
        let away = fx
            .dice
            .away_from(if grounded { Vec3::Y } else { Vec3::ZERO });
        let start = fx.dice.range(0.04, 0.14);
        let puff = Puff {
            position: heart + away * r * 0.22,
            velocity: away * r * fx.dice.range(0.7, 1.8) + Vec3::Y * r * 0.5,
            delay: start,
            life: fx.dice.range(1.1, 2.0),
            size: [r * 0.12, r * fx.dice.range(0.30, 0.46)],
            drag: 3.0,
            lift: 5.0,
            swirl: r * 0.22,
            spin: fx.dice.range(-0.5, 0.5),
            color: shade(DARK_SMOKE, fx.dice.range(0.8, 1.6)),
            opacity: 0.62,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Balls of fire that turn into smoke.
fn fireball(fx: &mut Fx, spot: Spot, heart: Vec3, r: f32, grounded: bool) {
    let normal = if grounded { Vec3::Y } else { Vec3::ZERO };
    for i in 0..fx.count(heart, 11.0).max(4) {
        let away = fx.dice.away_from(normal);
        // One big ball in the middle, smaller ones thrown out of it.
        let (reach, size) = if i == 0 {
            (0.0, 0.42)
        } else {
            (fx.dice.range(1.4, 4.4), fx.dice.range(0.16, 0.34))
        };
        let puff = Puff {
            look: PuffLook::Blast,
            position: heart + away * r * 0.10 * reach.min(1.0),
            velocity: away * r * reach,
            delay: if i == 0 {
                0.0
            } else {
                fx.dice.range(0.0, 0.035)
            },
            life: fx.dice.range(0.65, 1.05),
            size: [r * size * 0.42, r * size * 1.15],
            drag: 6.5,
            lift: 14.0,
            swirl: r * 0.06,
            spin: fx.dice.range(-0.9, 0.9),
            color: shade(DARK_SMOKE, fx.dice.range(0.5, 1.0)),
            opacity: 1.0,
            heat: fx.dice.range(0.8, 1.3),
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Dust pushed outwards along the ground.
pub fn dust_skirt(fx: &mut Fx, spot: Spot, r: f32, count: f32, speed: f32) {
    let color = dust(spot.ground);
    for _ in 0..fx.count(spot.at, count) {
        let out = fx.dice.around(Vec3::Y);
        let puff = Puff {
            position: spot.at.with_y(spot.floor + 0.2) + out * r * 0.12,
            velocity: (out * fx.dice.range(0.5, 1.0) + Vec3::Y * 0.08) * speed,
            delay: fx.dice.range(0.0, 0.03),
            life: fx.dice.range(0.45, 1.05),
            size: [r * 0.06, r * fx.dice.range(0.16, 0.34)],
            drag: 7.0,
            lift: 2.0,
            swirl: r * 0.05,
            spin: fx.dice.range(-1.0, 1.0),
            color,
            opacity: 0.24,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// A blue ring of force that runs along the ground, with lightning riding on it.
pub fn emp_pulse(fx: &mut Fx, at: Vec3, radius: f32) {
    let spot = fx.spot(at);
    let ground = at.with_y(spot.floor + 0.3);
    fx.flash(Flash {
        at: at + Vec3::Y,
        color: ARC_LIGHT,
        candela: 350_000.0,
        radius: 0.8,
        life: 0.22,
    });
    fx.glow_at(at, 2.4, 0.10, electric(12_000.0));
    for (delay, share, nits) in [(0.0, 1.0, 7_000.0), (0.06, 0.88, 2_600.0)] {
        fx.ring(Ring {
            at: ground,
            size: [1.0, radius * share],
            thickness: 0.016,
            delay,
            life: PULSE,
            color: electric(nits),
            ..default()
        });
    }
    // First out of the middle in all directions, then along the ring while it grows.
    for _ in 0..fx.count(at, 9.0) {
        let to = ground + fx.dice.around(Vec3::Y) * radius * fx.dice.range(0.16, 0.34);
        let look = Bolt {
            delay: fx.dice.range(0.0, 0.06),
            life: 0.09,
            ..default()
        };
        bolt(fx, at, to, look);
    }
    const RIDERS: f32 = 34.0;
    for i in 0..fx.count(at, RIDERS) {
        let share = (i as f32 / RIDERS).min(1.0);
        let out = fx.dice.around(Vec3::Y);
        let side = out.cross(Vec3::Y);
        // The ring grows like this in the shader.
        let growth = 1.0 - (1.0 - share) * (1.0 - share);
        let here = ground + out * radius * growth.max(0.10);
        let reach = 2.0 + 6.0 * growth;
        let there = here
            + side * fx.dice.range(-reach, reach)
            + out * fx.dice.range(0.0, 2.5)
            + Vec3::Y * fx.dice.range(0.0, 1.8);
        let look = Bolt {
            delay: share * PULSE,
            life: 0.07 + 0.06 * share,
            ..default()
        };
        bolt(fx, here, there, look);
    }
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 26.0,
            angle: 1.5,
            speed: [20.0, 90.0],
            life: [0.1, 0.4],
            size: 0.035,
            kelvin: 11_000.0,
            nits: 50_000.0,
            ..default()
        },
    );
}

/// Seconds the pulse takes to reach its full size.
const PULSE: f32 = 0.34;

/// How a [`bolt`] looks.
#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub delay: f32,
    pub life: f32,
    /// Half width.
    pub size: f32,
    pub nits: f32,
    /// How far it strays from the straight line, as a share of its length.
    pub jitter: f32,
}

impl Default for Bolt {
    fn default() -> Self {
        Self {
            delay: 0.0,
            life: 0.08,
            size: 0.05,
            nits: 60_000.0,
            jitter: 0.16,
        }
    }
}

/// Lightning from one point to another.
pub fn bolt(fx: &mut Fx, from: Vec3, to: Vec3, look: Bolt) {
    const JOINTS: usize = 8;
    let span = to - from;
    let length = span.length();
    if length < 0.05 {
        return;
    }
    // Halve the line again and again, moving the middle a little less every time.
    let mut path = [from; JOINTS + 1];
    path[JOINTS] = to;
    let mut step = JOINTS;
    let mut stray = length * look.jitter;
    while step > 1 {
        for start in (0..JOINTS).step_by(step) {
            let middle = (path[start] + path[start + step]) / 2.0;
            path[start + step / 2] =
                middle + fx.dice.around(span) * stray * fx.dice.range(0.3, 1.0);
        }
        step /= 2;
        stray *= 0.55;
    }
    for pair in path.windows(2) {
        for (width, nits) in [(1.0, look.nits), (4.5, look.nits * 0.05)] {
            fx.spark(Spark {
                shape: SparkShape::Beam,
                position: pair[0],
                axis: pair[1] - pair[0],
                delay: look.delay,
                life: look.life,
                size: [look.size * width, look.size * width * 0.4],
                lift: 0.0,
                color: electric(nits),
                fade: 1.0,
                ..default()
            });
        }
    }
}
