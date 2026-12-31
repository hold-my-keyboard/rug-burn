//! What flying things leave behind them.

use super::kit::{Fx, SparkBurst, Spot, daylight, shade, to_the_eye};
use super::lights::Flash;
use super::palette::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Candela that glowing shells and rocket motors throw around them, in the dark and in daylight. Under
/// the bed they light the way they fly.
const SHELL_LIGHT: [f32; 2] = [2_500.0, 14_000.0];
const ROCKET_LIGHT: [f32; 2] = [6_000.0, 45_000.0];

/// Where a flying thing was, so its trail has no gaps however fast it is.
#[derive(Component)]
pub struct Trail {
    last: Vec3,
    /// Distance since the last puff.
    carry: f32,
}

impl Trail {
    pub fn new(at: Vec3) -> Self {
        Self {
            last: at,
            carry: 0.0,
        }
    }

    /// Points every `spacing` units along the way since the last call, with the share of the frame
    /// that has passed since each of them. A jump across the room leaves no trail.
    pub fn advance(&mut self, now: Vec3, spacing: f32) -> Vec<(Vec3, f32)> {
        const MOST: f32 = 40.0;
        let way = now - self.last;
        let length = way.length();
        let mut points = Vec::new();
        if length > 1e-4 && length < MOST {
            let mut at = spacing - self.carry;
            while at <= length {
                points.push((self.last + way * (at / length), 1.0 - at / length));
                at += spacing;
            }
            self.carry = length - (at - spacing);
        } else {
            self.carry = 0.0;
        }
        self.last = now;
        points
    }
}

pub fn trails(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    mut shots: Query<(Entity, &Projectile, &Transform, Option<&mut Trail>)>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for (entity, shot, at, trail) in &mut shots {
        let Some(mut trail) = trail else {
            commands.entity(entity).insert(Trail::new(at.translation));
            continue;
        };
        let velocity = (at.translation - trail.last) / step;
        let forward = velocity.normalize_or(at.forward().as_vec3());
        match shot.kind {
            ProjectileKind::Shell => shell(&mut fx, &mut trail, at.translation, step),
            ProjectileKind::Missile => missile(&mut fx, &mut trail, at.translation, forward, step),
            ProjectileKind::Saw => saw(&mut fx, &mut trail, at.translation, velocity, step),
            ProjectileKind::GlueGlob => {
                glob(&mut fx, &mut trail, at.translation, GroundSurface::Glue)
            }
            ProjectileKind::OilGlob => {
                glob(&mut fx, &mut trail, at.translation, GroundSurface::Oil)
            }
            ProjectileKind::Mine => {}
        }
    }
}

/// One frame of light at a place that moves.
fn steady_glow(fx: &mut Fx, at: Vec3, size: f32, color: LinearRgba, step: f32) {
    fx.spark(Spark {
        shape: SparkShape::Glow,
        position: at,
        life: step * 0.95,
        size: [size, size],
        lift: 0.0,
        color,
        fade: 0.0,
        ..default()
    });
}

fn shell(fx: &mut Fx, trail: &mut Trail, now: Vec3, step: f32) {
    steady_glow(fx, now, 0.55, glow(2300.0, 26_000.0), step);
    let light = fx.light_at(now);
    fx.flash(Flash {
        at: now,
        color: FIRE_LIGHT,
        candela: to_the_eye(SHELL_LIGHT, daylight(light)),
        radius: 0.3,
        life: 0.0,
    });
    for (point, ago) in trail.advance(now, 0.6) {
        let puff = Puff {
            position: point,
            velocity: fx.dice.ball() * 1.4,
            delay: -ago * step,
            life: fx.dice.range(0.45, 0.9),
            size: [0.28, fx.dice.range(0.7, 1.05)],
            drag: 2.0,
            lift: 1.5,
            swirl: 0.6,
            spin: fx.dice.range(-1.0, 1.0),
            color: GREY_SMOKE,
            opacity: 0.20,
            light,
            ..default()
        };
        fx.puff(puff);
    }
}

fn missile(fx: &mut Fx, trail: &mut Trail, now: Vec3, forward: Vec3, step: f32) {
    let nozzle = now - forward * 0.7;
    steady_glow(fx, nozzle, 0.6, glow(2500.0, 28_000.0), step);
    let flicker = fx.dice.range(0.8, 1.2);
    fx.spark(Spark {
        shape: SparkShape::Jet,
        position: nozzle,
        axis: -forward * 2.2 * flicker,
        life: step * 0.95,
        size: [0.26, 0.26],
        lift: 0.0,
        color: glow(2700.0, 26_000.0),
        fade: 0.0,
        ..default()
    });
    let light = fx.light_at(now);
    fx.flash(Flash {
        at: nozzle - forward * 0.6,
        color: FIRE_LIGHT,
        candela: to_the_eye(ROCKET_LIGHT, daylight(light)) * flicker,
        radius: 0.2,
        life: 0.0,
    });
    let from = nozzle - forward * 0.8;
    for (point, ago) in trail.advance(from, 0.42) {
        let puff = Puff {
            position: point + fx.dice.ball() * 0.08,
            velocity: -forward * 6.0 + fx.dice.ball() * 1.6,
            delay: -ago * step,
            life: fx.dice.range(0.6, 1.3),
            size: [0.26, fx.dice.range(0.8, 1.35)],
            drag: 2.5,
            lift: 1.2,
            swirl: 1.1,
            spin: fx.dice.range(-1.2, 1.2),
            color: shade(WHITE_SMOKE, fx.dice.range(0.7, 1.0)),
            opacity: 0.26,
            light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Height of a blade's axis when it runs on its rim.
const SAW_RIM: f32 = 1.3;

fn saw(fx: &mut Fx, trail: &mut Trail, now: Vec3, velocity: Vec3, step: f32) {
    let spot = fx.spot(now);
    let points = trail.advance(now, 1.6);
    if now.y - spot.floor > SAW_RIM {
        // The air it cuts: a thin pale line that shows from where it came and how it falls.
        let light = fx.light_at(now);
        for (point, ago) in points {
            fx.puff(Puff {
                position: point,
                velocity: velocity * 0.02,
                delay: -ago * step,
                life: 0.28,
                size: [0.30, 0.10],
                drag: 3.0,
                color: WHITE_SMOKE,
                opacity: 0.22,
                light,
                ..default()
            });
        }
        return;
    }
    if !is_hard(spot.ground) {
        return;
    }
    let back = -velocity.normalize_or(Vec3::Z);
    for (point, _) in points {
        fx.spark_burst(
            Spot {
                at: point.with_y(spot.floor + 0.08),
                ..spot
            },
            SparkBurst {
                count: 2.4,
                axis: back + Vec3::Y * 0.45,
                angle: 0.45,
                speed: [20.0, 75.0],
                life: [0.10, 0.36],
                size: 0.034,
                kelvin: 2500.0,
                ..default()
            },
        );
    }
}

fn glob(fx: &mut Fx, trail: &mut Trail, now: Vec3, liquid: GroundSurface) {
    let spot = fx.spot(now);
    for (point, _) in trail.advance(now, 2.2) {
        super::impacts::drops(
            fx,
            Spot { at: point, ..spot },
            Vec3::NEG_Y,
            bit_color(liquid),
            1.0,
            1.2,
            [1.0, 5.0],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puffs_are_evenly_spaced_whatever_the_frame_rate() {
        let mut trail = Trail::new(Vec3::ZERO);
        let mut points = Vec::new();
        for x in [0.3, 1.9, 2.0, 7.4, 10.05] {
            points.extend(
                trail
                    .advance(Vec3::X * x, 1.0)
                    .into_iter()
                    .map(|(p, _)| p.x),
            );
        }
        assert_eq!(points.len(), 10);
        for (i, x) in points.iter().enumerate() {
            assert!((x - (i + 1) as f32).abs() < 1e-3, "{points:?}");
        }
    }

    #[test]
    fn a_respawn_leaves_no_trail() {
        let mut trail = Trail::new(Vec3::ZERO);
        assert!(trail.advance(Vec3::X * 300.0, 1.0).is_empty());
        assert_eq!(trail.advance(Vec3::X * 302.5, 1.0).len(), 2);
    }
}
