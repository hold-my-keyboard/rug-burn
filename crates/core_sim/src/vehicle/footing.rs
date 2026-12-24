//! What every car stands on: found once per tick, before anything moves.

use super::assist;
use super::car::DEAD_ZONE;
use super::suspension::{self, Approach, Fan, Mount, Probe};
use super::{DriveInput, Simulated, Vehicle, VehicleState, Wheels, hull};
use crate::arena::PropKind;
use crate::combat::{CRUSH_RATIO, FLAT_FROM, Status, rolls_over};
use crate::layers::{Layer, ground_filter};
use crate::loadout::Loadout;
use crate::shells::{DriveKind, MAX_WHEELS, ShellSpec};
use crate::space::Space;
use crate::stats::VehicleStats;
use crate::surface::{GroundSurface, TireContact};
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Cars faster than this, or on the throttle, look for steps to climb.
const STEP_SPEED: f32 = 1.5;
/// Seconds after losing touch with the ground in which the rear can still be helped over a step. A
/// crawler that climbs two books has its wheels in the air for most of that time.
const STEP_AIR: f32 = 0.18;
/// What is left of the radius of a popped tyre.
const FLAT_RADIUS: f32 = 0.66;
/// Grip on things that roll away under the wheel.
const ROLLER_GRIP: f32 = 0.30;
/// Light cars this close can be driven over by somebody who comes at them this fast, units/s, or is
/// already above them. Slower than that they are pushed. `OTHERS_RUSH`: how fast they may come.
const PREY_DISTANCE: f32 = 34.0;
const PREY_SPEED: f32 = 7.0;
const PREY_BELOW: f32 = 0.7;
const OTHERS_RUSH: f32 = 45.0;
/// Tyres lose their grip on ground steeper than this (cosine of the slope, from full to none), except
/// on track pieces, which are made for loops.
const WALL: [f32; 2] = [0.20, 0.50];
/// Steeper than this it does not carry a wheel at all. A car that is pushed against a wall would climb it
/// and fall over backwards.
const SHEER: f32 = 0.34;
/// Distance over which a flying car turns its wheels to the ground below it.
const LANDING_SIGHT: f32 = 26.0;
/// How far down a car that has lost the ground looks for it.
const GROUND_SIGHT: f32 = 6.0;

/// What a vehicle stands on, found before anything moves.
#[derive(Clone, Debug)]
pub struct Footing {
    pub entity: Entity,
    pub probes: [Option<Probe>; MAX_WHEELS],
    pub contact: [TireContact; MAX_WHEELS],
    pub surface: [GroundSurface; MAX_WHEELS],
    /// Velocity of the ground under each wheel.
    pub ground: [Vec3; MAX_WHEELS],
    /// Upward speed each corner needs for a step in front of it.
    pub hoist: [f32; MAX_WHEELS],
    /// Up direction to land on, while no wheel touches.
    pub landing: Vec3,
    /// How far below the wheels the ground is, while no wheel touches: [`f32::MAX`] when it is out of
    /// sight.
    pub height: f32,
    /// A wheel is on something that rolls away under it.
    pub rollers: bool,
    /// How hard the car was pushed against something that does not give way during the last step, along the
    /// floor and into the wall, in mass times units/s.
    pub wall: Vec3,
}

pub type Standing<'a> = (
    (
        Entity,
        &'a Vehicle,
        &'a Loadout,
        &'a VehicleStats,
        &'a Wheels,
        &'a DriveInput,
    ),
    &'a VehicleState,
    &'a Status,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
);

pub type Support<'a> = (
    &'a RigidBody,
    &'a Position,
    &'a Rotation,
    &'a ComputedCenterOfMass,
    &'a LinearVelocity,
    &'a AngularVelocity,
);

/// Any vehicle that somebody may drive over, whoever simulates it.
pub type Prey<'a> = (
    Entity,
    &'a Vehicle,
    &'a VehicleStats,
    &'a Status,
    &'a Position,
    &'a LinearVelocity,
);

/// What the rays of a wheel can find out about the things they hit.
#[derive(SystemParam)]
pub struct Surroundings<'w, 's> {
    space: Space<'w, 's>,
    pub surfaces: Query<
        'w,
        's,
        (
            Option<&'static GroundSurface>,
            Option<&'static PropKind>,
            Option<&'static VehicleStats>,
        ),
    >,
    crash_boxes: Query<'w, 's, &'static ColliderOf>,
}

/// Effective radius of a wheel, or the height of the air cushion.
fn wheel_radius(spec: &ShellSpec, index: usize, status: &Status) -> f32 {
    let wheel = &spec.wheels[index];
    if wheel.radius <= 0.0 {
        wheel.pos.y
    } else if status.is_popped(index) {
        wheel.radius * FLAT_RADIUS
    } else {
        wheel.radius
    }
}

/// Where the car goes, or wants to go, and how fast. `None` when it rests.
fn travel_way(input: &DriveInput, velocity: Vec3, forward: Vec3) -> Option<(Vec3, f32)> {
    let speed = velocity.length();
    if speed > STEP_SPEED {
        Some((velocity / speed, speed))
    } else if input.throttle.abs() > DEAD_ZONE {
        Some((forward * input.throttle.signum(), speed))
    } else {
        None
    }
}

/// How far the body reaches out from a wheel centre along `way` (local). Only the wheels that come
/// first have bodywork in front of them.
fn overhang(spec: &ShellSpec, index: usize, way: Vec3) -> f32 {
    let along = |p: Vec3| p.dot(way);
    let me = spec.wheels[index].pos;
    let first = spec
        .wheels
        .iter()
        .map(|w| along(w.pos))
        .fold(f32::MIN, f32::max);
    if along(me) < first - 0.4 {
        return 0.0;
    }
    let edge = |half: f32, at: f32, step: f32| {
        if step.abs() < 1e-3 {
            f32::MAX
        } else {
            (half * step.signum() - at) / step
        }
    };
    let half = spec.size / 2.0;
    edge(half.x, me.x, way.x)
        .min(edge(half.z, me.z, way.z))
        .max(0.0)
}

/// Things that roll away under a wheel.
fn rolls(kind: Option<&PropKind>) -> bool {
    matches!(
        kind,
        Some(PropKind::Marble | PropKind::Pencil | PropKind::Ball)
    )
}

/// Whether a corner of a car may be helped over this thing when it stands in the way. Marbles and
/// pencils roll away under the wheel, and the rails of the stunt track are there to hold a car.
fn is_step(surface: Option<&GroundSurface>, kind: Option<&PropKind>) -> bool {
    !rolls(kind) && surface != Some(&GroundSurface::PlasticTrack)
}

/// Whether `by`, on its way at `velocity`, is about to drive over somebody rather than push them.
fn hunts(
    (entity, by, stats, position, velocity): (Entity, &Vehicle, &VehicleStats, Vec3, Vec3),
    everybody: &Query<Prey>,
) -> bool {
    everybody
        .iter()
        .any(|(other, vehicle, theirs, status, at, their_velocity)| {
            let offset = at.0 - position;
            let closing = (velocity - their_velocity.0).dot(offset.normalize_or_zero());
            other != entity
                && offset.length_squared() < PREY_DISTANCE * PREY_DISTANCE
                && stats.mass >= theirs.mass * CRUSH_RATIO
                && rolls_over(by, vehicle)
                && (closing > PREY_SPEED || status.squash >= FLAT_FROM || offset.y < -PREY_BELOW)
        })
}

/// Looks where every wheel of every simulated car stands, and what is in front of it.
pub fn find_ground(
    around: &Surroundings,
    vehicles: &Query<Standing, With<Simulated>>,
    everybody: &Query<Prey>,
    supports: &Query<Support>,
    out: &mut Vec<Footing>,
) {
    out.clear();
    let Surroundings {
        space,
        surfaces,
        crash_boxes,
    } = around;
    for (car, state, status, position, rotation, velocity) in vehicles {
        let (entity, vehicle, loadout, stats, wheels, input) = car;
        let spec = vehicle.spec();
        let up = rotation.0 * Vec3::Y;
        let forward = rotation.0 * Vec3::NEG_Z;
        let mut footing = Footing {
            entity,
            probes: [None; MAX_WHEELS],
            contact: [GroundSurface::Hardwood.contact(loadout.drivetrain); MAX_WHEELS],
            surface: [GroundSurface::Hardwood; MAX_WHEELS],
            ground: [Vec3::ZERO; MAX_WHEELS],
            hoist: [0.0; MAX_WHEELS],
            landing: Vec3::Y,
            height: f32::MAX,
            rollers: false,
            wall: Vec3::ZERO,
        };
        let Ok(down) = Dir3::new(-up) else {
            out.push(footing);
            continue;
        };
        // Other cars are flat boxes to a wheel.
        let ground = ground_filter();
        let cars = SpatialQueryFilter::from_mask(Layer::CrashBox);
        let anything = SpatialQueryFilter::from_mask([Layer::World, Layer::Prop, Layer::CrashBox]);
        let me = (entity, vehicle, stats, position.0, velocity.0);
        let prey = hunts(me, everybody);
        let owner = |part: Entity| crash_boxes.get(part).map_or(part, |of| of.body);
        let stands_on = |part: Entity| {
            let body = owner(part);
            body != entity
                && surfaces.get(body).is_ok_and(|(_, _, car)| {
                    car.is_none_or(|car| stats.mass >= car.mass * CRUSH_RATIO)
                })
        };
        let under = if prey { &anything } else { &ground };
        let way = travel_way(input, velocity.0, forward)
            .filter(|_| status.emp <= 0.0 && state.air_time < STEP_AIR);
        let last = spec.wheels.len() - 1;
        for (index, wheel) in spec.wheels.iter().enumerate() {
            let radius = wheel_radius(spec, index, status);
            let hub = wheel.pos + Vec3::Y * wheel.travel;
            let mount = Mount {
                top: position.0 + rotation.0 * hub,
                up,
                heading: Quat::from_axis_angle(up, wheels.each[index].steer) * forward,
                radius,
                // Mirrored, so that both sides of the car feel the same edge.
                width: wheel.width * -wheel.pos.x.signum(),
                travel: wheel.travel,
                droop: wheel.droop(),
                headroom: wheel.radius.max(0.4),
                fan: match spec.drive {
                    DriveKind::Hover => Fan::Single,
                    DriveKind::Tracked if index > 1 && index < last - 1 => Fan::Single,
                    DriveKind::Tracked => Fan::Narrow,
                    _ => Fan::Full,
                },
            };
            let track = |part: Entity| {
                surfaces
                    .get(part)
                    .is_ok_and(|(surface, ..)| surface == Some(&GroundSurface::PlasticTrack))
            };
            let cast = |from: Vec3, reach: f32| {
                let carries = |hit: &RayHitData| {
                    hit.distance > 0.0 && (hit.normal.y > SHEER || track(hit.entity))
                };
                let hit = space.cast_ray_predicate(from, down, reach, true, under, &stands_on)?;
                if carries(&hit) {
                    return Some(hit);
                }
                // The wheel touches a wall, or reaches into one. What holds it up is the floor next to it.
                let beside = |part: Entity| part != hit.entity && stands_on(part);
                space
                    .cast_ray_predicate(from, down, reach, true, under, &beside)
                    .filter(carries)
            };
            if let Some((way, speed)) = way {
                let mut approach = Approach {
                    way,
                    speed,
                    nose: overhang(spec, index, rotation.0.inverse() * way).max(radius),
                    climb: stats.climb,
                    foot: mount.roll_over(),
                    rush: 0.0,
                };
                let moving = |id: Entity| supports.get(owner(id)).map_or(Vec3::ZERO, |s| s.4.0);
                let solid = |part: Entity| {
                    surfaces
                        .get(part)
                        .map_or(true, |(surface, kind, _)| is_step(surface, kind))
                };
                let step = |from: Vec3, way: Vec3, reach: f32| {
                    let way = Dir3::new(way).ok()?;
                    space.cast_ray_predicate(from, way, reach, true, &ground, &solid)
                };
                let step = suspension::hoist(&mount, &approach, step, moving);
                footing.hoist[index] = step.unwrap_or_default();
                if prey {
                    // Over other cars the crash box has to be lifted too, and they are narrow.
                    let low = wheel.radius.max(wheel.pos.y) + wheel.travel - hull::CRASH_BOX_LOW;
                    approach.climb += low - approach.foot;
                    approach.foot = low;
                    approach.rush = OTHERS_RUSH;
                    let car = |from: Vec3, way: Vec3, reach: f32| {
                        let way = Dir3::new(way).ok()?;
                        space.cast_ray_predicate(from, way, reach, true, &cars, &stands_on)
                    };
                    for inwards in [0.0, 0.65] {
                        let middle = rotation.0 * Vec3::X * wheel.pos.x * inwards;
                        let mount = Mount {
                            top: mount.top - middle,
                            ..mount
                        };
                        if let Some(rise) = suspension::hoist(&mount, &approach, car, moving) {
                            footing.hoist[index] = footing.hoist[index].max(rise);
                        }
                    }
                }
            }
            let Some(hit) = suspension::probe(&mount, cast) else {
                continue;
            };
            let hit = Probe {
                entity: owner(hit.entity),
                ..hit
            };
            let (surface, kind, car) = surfaces.get(hit.entity).unwrap_or_default();
            let surface = surface.copied().unwrap_or(if car.is_some() {
                GroundSurface::Metal
            } else {
                GroundSurface::Hardwood
            });
            footing.surface[index] = surface;
            footing.contact[index] = surface.contact(loadout.drivetrain);
            if surface != GroundSurface::PlasticTrack {
                footing.contact[index].grip *= assist::fade(hit.normal.y, WALL);
            }
            if rolls(kind) {
                footing.contact[index].grip *= ROLLER_GRIP;
                footing.rollers = true;
            }
            if let Ok((body, at, turn, middle, speed, spin)) = supports.get(hit.entity)
                && !body.is_static()
            {
                let arm = hit.point - (at.0 + turn.0 * middle.0);
                footing.ground[index] = speed.0 + spin.0.cross(arm);
            }
            footing.probes[index] = Some(hit);
        }
        if footing.probes.iter().all(Option::is_none) {
            let ahead = velocity.0 * 0.25 + Vec3::NEG_Y * 12.0;
            if let Ok(way) = Dir3::new(ahead)
                && let Some(hit) = space.cast_ray(position.0, way, LANDING_SIGHT, true, &ground)
                && hit.normal.y > 0.3
            {
                footing.landing = hit.normal;
            }
            // From a little above the floor of the car, in case it has sunk in.
            let from = position.0 + Vec3::Y;
            if let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, GROUND_SIGHT, true, &ground) {
                footing.height = (hit.distance - 1.0).max(0.0);
            }
        }
        out.push(footing);
    }
}

/// Notes which cars push against a wall.
pub fn find_walls(collisions: &Collisions, supports: &Query<Support>, footings: &mut [Footing]) {
    for contact in collisions.iter() {
        let (Some(a), Some(b)) = (contact.body1, contact.body2) else {
            continue;
        };
        // Points from the first body to the second.
        let push = contact.total_normal_impulse().with_y(0.0);
        for (car, wall, into) in [(a, b, push), (b, a, -push)] {
            if let Some(footing) = footings.iter_mut().find(|f| f.entity == car)
                && supports.get(wall).is_ok_and(|s| !s.0.is_dynamic())
            {
                footing.wall += into;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    #[test]
    fn books_are_steps_and_rails_and_marbles_are_not() {
        assert!(is_step(Some(&GroundSurface::Paper), Some(&PropKind::Book)));
        assert!(is_step(Some(&GroundSurface::Hardwood), None));
        assert!(is_step(None, None), "a thing that does not say what it is");
        // Lifted over the rail in the middle of a curve, light cars flew out of the track.
        assert!(!is_step(Some(&GroundSurface::PlasticTrack), None));
        assert!(!is_step(None, Some(&PropKind::Marble)));
        assert!(!is_step(
            Some(&GroundSurface::Hardwood),
            Some(&PropKind::Pencil)
        ));
    }

    #[test]
    fn a_popped_tyre_still_reaches_the_ground() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let status = Status {
                popped: 1,
                ..default()
            };
            let whole = wheel_radius(spec, 1, &status);
            let flat = wheel_radius(spec, 0, &status);
            // A quarter of the difference is left to every corner of a car with one flat tyre.
            assert!((whole - flat) / 4.0 < spec.wheels[0].droop(), "{shell:?}");
        }
    }
}
