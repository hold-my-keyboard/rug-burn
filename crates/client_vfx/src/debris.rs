//! Loose things: parts that were torn off and chunks of broken props. They keep their meshes and
//! paint, fly and bounce as real bodies that touch nothing but the scenery, and disappear after some
//! seconds.

use super::kit::{Fx, SparkBurst, Spot, shade};
use super::palette::*;
use super::remains;
use super::shots::Trail;
use avian3d::prelude::*;
use bevy::prelude::*;
use client_cars::vehicles::LostPart;
use core_sim::layers::debris_layers;
use render_rt::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// The most things that lie around at once. The oldest make room.
const MOST: usize = 48;
/// Seconds a thing lies around, and how long it takes to vanish at the end.
const LIFE: [f32; 2] = [7.0, 11.0];
const VANISH: f32 = 0.45;
/// Parts smoke this long after they came off.
const SMOKES: f32 = 1.1;
/// A change of speed that sounds and looks like a hit.
const BUMP: f32 = 11.0;
/// Faster than this nothing flies, however hard it was hit.
const FASTEST: f32 = 150.0;

/// A thing on its own.
#[derive(Component)]
pub struct Debris {
    age: f32,
    life: f32,
    /// Rough radius.
    size: f32,
    /// Seconds for which it leaves smoke behind.
    smokes: f32,
    velocity: Vec3,
    trail: Trail,
}

/// Something that has come off and flies on its own from now on.
pub struct Loose {
    pub name: String,
    pub place: Transform,
    pub shape: Collider,
    /// Rough radius.
    pub size: f32,
    pub velocity: Vec3,
    /// Radians/s around the world axes.
    pub spin: Vec3,
    /// What it looks like, relative to `place`.
    pub meshes: Vec<(Handle<Mesh>, SurfaceHandle, Transform)>,
    /// Wheels roll for a long time, everything else soon lies still.
    pub rolls: bool,
    /// Seconds for which it leaves smoke behind.
    pub smokes: f32,
}

/// Makes bodies out of lost parts.
fn throw(
    mut commands: Commands,
    mut lost: MessageReader<LostPart>,
    lying: Query<(Entity, &Debris)>,
    mut fx: Fx,
) {
    let mut loose = Vec::new();
    for part in lost.read() {
        let half = part.half.max(Vec3::splat(0.06));
        let shape = match part.wheel {
            // The axle of a wheel lies along x, that of a cylinder along y.
            Some(radius) => Collider::compound(vec![(
                Vec3::ZERO,
                Quat::from_rotation_z(FRAC_PI_2),
                Collider::cylinder(radius, half.x * 2.0),
            )]),
            None => Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
        };
        loose.push(Loose {
            name: format!("{:?} of #{}", part.part, part.slot.0),
            place: part.transform,
            shape,
            size: half.length(),
            velocity: part.velocity,
            spin: part.spin,
            meshes: part.meshes.clone(),
            rolls: part.wheel.is_some(),
            smokes: SMOKES,
        });
    }
    release(&mut commands, &lying, &mut fx, loose);
}

/// Lets things fly. The oldest ones that lie around make room for them.
pub fn release(
    commands: &mut Commands,
    lying: &Query<(Entity, &Debris)>,
    fx: &mut Fx,
    mut loose: Vec<Loose>,
) {
    if loose.is_empty() {
        return;
    }
    loose.truncate(MOST);
    let mut old: Vec<(f32, Entity)> = lying.iter().map(|(e, d)| (d.age, e)).collect();
    old.sort_by(|a, b| b.0.total_cmp(&a.0));
    let surplus = (old.len() + loose.len()).saturating_sub(MOST);
    for (_, entity) in old.into_iter().take(surplus) {
        commands.entity(entity).despawn();
    }
    for thing in loose {
        let velocity = thing.velocity.clamp_length_max(FASTEST);
        let body = commands
            .spawn((
                Name::new(thing.name),
                Debris {
                    age: 0.0,
                    life: fx.dice.range(LIFE[0], LIFE[1]),
                    size: thing.size,
                    smokes: thing.smokes,
                    velocity,
                    trail: Trail::new(thing.place.translation),
                },
                Transform {
                    scale: Vec3::ONE,
                    ..thing.place
                },
                Visibility::default(),
                (
                    RigidBody::Dynamic,
                    thing.shape,
                    debris_layers(),
                    LinearVelocity(velocity),
                    AngularVelocity(thing.spin.clamp_length_max(30.0)),
                    Friction::new(0.55),
                    Restitution::new(0.38),
                    LinearDamping(0.15),
                    AngularDamping(if thing.rolls { 0.15 } else { 0.7 }),
                ),
                DespawnOnExit(client_base::state::AppState::Match),
            ))
            .id();
        for (mesh, surface, at) in thing.meshes {
            commands.spawn((visual(mesh, &surface), at, ChildOf(body)));
        }
    }
}

fn live(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    mut parts: Query<(Entity, &mut Debris, &mut Transform, &LinearVelocity)>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for (entity, mut part, mut at, velocity) in &mut parts {
        part.age += step;
        let left = part.life - part.age;
        if left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if left < VANISH {
            at.scale = Vec3::splat((left / VANISH).max(0.02));
        }
        let hit = (velocity.0 - part.velocity).length();
        part.velocity = velocity.0;
        if hit > BUMP {
            let spot = fx.spot(at.translation);
            touch_down(&mut fx, spot, velocity.0, (hit / 38.0).min(1.0), part.size);
        }
        if part.age < part.smokes {
            smoke(&mut fx, &mut part, at.translation, step);
        }
    }
}

fn smoke(fx: &mut Fx, part: &mut Debris, now: Vec3, step: f32) {
    let fresh = 1.0 - part.age / part.smokes;
    let points = part.trail.advance(now, 0.4);
    if points.is_empty() {
        return;
    }
    let light = fx.light_at(now);
    for (point, ago) in points {
        let puff = Puff {
            position: point,
            velocity: fx.dice.ball() * 1.5,
            delay: -ago * step,
            life: fx.dice.range(0.4, 1.0),
            size: [
                part.size * 0.16 + 0.10,
                (part.size * 0.30 + 0.45) * fx.dice.range(0.8, 1.5),
            ],
            drag: 2.0,
            lift: 4.0,
            swirl: 0.8,
            spin: fx.dice.range(-1.0, 1.0),
            color: shade(DARK_SMOKE, fx.dice.range(1.0, 1.8)),
            opacity: 0.15 * fresh,
            light,
            ..default()
        };
        fx.puff(puff);
    }
}

/// Something heavy bounces off the floor.
fn touch_down(fx: &mut Fx, spot: Spot, velocity: Vec3, hard: f32, size: f32) {
    let on_floor = Spot {
        at: spot.at.with_y(spot.floor + 0.1),
        ..spot
    };
    if is_hard(spot.ground) {
        fx.spark_burst(
            on_floor,
            SparkBurst {
                count: 9.0 * hard,
                axis: Vec3::Y + velocity.normalize_or_zero() * 0.8,
                angle: 0.9,
                speed: [12.0, 45.0],
                size: 0.028,
                ..default()
            },
        );
    }
    for _ in 0..fx.count(spot.at, 5.0 * hard) {
        let out = fx.dice.around(Vec3::Y);
        let puff = Puff {
            position: on_floor.at,
            velocity: out * fx.dice.range(4.0, 12.0) + Vec3::Y * 2.0,
            life: fx.dice.range(0.35, 0.7),
            size: [0.25, 0.5 + size * 0.6],
            drag: 5.0,
            lift: 0.5,
            swirl: 0.5,
            spin: fx.dice.range(-1.0, 1.0),
            color: dust(spot.ground),
            opacity: 0.16,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (throw, remains::fall_apart, live)
            .chain()
            .before(TransformSystems::Propagate),
    );
}
