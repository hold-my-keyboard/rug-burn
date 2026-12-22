//! Bodies that grind along something: sparks on hard things, fluff on soft ones.

use super::cars::CarFx;
use super::impacts::bits_of;
use super::kit::{Fx, SparkBurst, Spot};
use super::palette::*;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Slower than this, metal only scratches.
const SPARKING_SPEED: f32 = 18.0;
/// Sparks per second at full speed from one contact.
const RATE: f32 = 160.0;

pub fn grind(
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    contacts: Collisions,
    cars: Query<(&LinearVelocity, &AngularVelocity, &Transform, &CarFx), With<Vehicle>>,
    grounds: Query<&GroundSurface>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for pair in contacts.iter() {
        let (Some(a), Some(b)) = (pair.body1, pair.body2) else {
            continue;
        };
        let (first, second) = (cars.get(a).ok(), cars.get(b).ok());
        let Some((_, _, _, memory)) = first.or(second) else {
            continue;
        };
        // The deepest point of the pair is enough: one spray per contact.
        let deepest = pair
            .manifolds
            .iter()
            .flat_map(|m| m.points.iter().map(move |p| (p, m.normal)))
            .filter(|(p, _)| p.penetration > 0.0)
            .max_by(|(p, _), (q, _)| p.penetration.total_cmp(&q.penetration));
        let Some((contact, normal)) = deepest else {
            continue;
        };
        let point: Vec3 = contact.point;
        let moving = |car: Option<(&LinearVelocity, &AngularVelocity, &Transform, &CarFx)>| {
            car.map_or(Vec3::ZERO, |(linear, angular, at, _)| {
                linear.0 + angular.0.cross(point - at.translation)
            })
        };
        let rubbing = (moving(first) - moving(second)).reject_from_normalized(normal);
        let speed = rubbing.length();
        if speed < SPARKING_SPEED {
            continue;
        }
        let between_cars = first.is_some() && second.is_some();
        let other = if first.is_some() {
            pair.collider2
        } else {
            pair.collider1
        };
        let ground = if between_cars {
            GroundSurface::Metal
        } else {
            grounds.get(other).copied().unwrap_or_default()
        };
        let spot = Spot {
            ground,
            ..memory.spot(point)
        };
        let amount = (speed / 90.0).min(1.5) * step;
        let along = rubbing / speed;
        if is_hard(ground) {
            fx.spark_burst(
                spot,
                SparkBurst {
                    count: RATE * amount,
                    axis: along + Vec3::Y * 0.35,
                    angle: 0.45,
                    speed: [speed * 0.3, speed * 1.1],
                    life: [0.12, 0.45],
                    size: 0.034,
                    kelvin: 2450.0,
                    ..default()
                },
            );
        }
        bits_of(
            &mut fx,
            spot,
            along + Vec3::Y,
            bits(ground),
            bit_color(ground),
            9.0 * amount,
            0.6,
        );
    }
}
