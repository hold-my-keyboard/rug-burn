//! What crashes do to a car.
//!
//! The physics engine is right about what happens when a toy car runs into a wooden block: it hops, it
//! tumbles, it is thrown back. Nobody has fun driving that. A crash still stops a car, pushes it aside
//! and turns it a little, but most of what would throw it up or roll it over is taken away again, and
//! toys that are free to go get out of its way without costing much speed. Whoever catches a book or a
//! board with the chin goes over it.

use super::{Simulated, Vehicle, Wheels};
use crate::arena::PropId;
use crate::combat::{Approach, Sentry};
use crate::layers::ground_filter;
use crate::schedule::{SimPostSet, sim_active};
use crate::space::Space;
use crate::stats::VehicleStats;
use crate::surface::GroundSurface;
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

/// Slower than this, units/s, two things only lean against each other.
const CRASH: f32 = 3.0;
/// What a crash leaves of the speed upwards, of the tumbling, and of the turning on the spot it causes.
/// Each with the most of it, units/s and rad/s.
const KEEP_UP: [f32; 2] = [0.30, 5.0];
const KEEP_TUMBLE: [f32; 2] = [0.30, 1.4];
const KEEP_YAW: [f32; 2] = [0.50, 2.2];
/// Share of the speed lost to a loose toy that a car gets back.
const PLOUGH: f32 = 0.65;
/// As long as the toy leaves at this share of the speed the car came with. One that is wedged in stops
/// the car like a wall.
const GIVES_WAY: f32 = 0.35;

/// A car is taken over an edge this much higher than its wheels are helped up, units; share of its speed
/// that is left; how fast it rises, units/s; and how much further than the edge.
const EDGE_SPARE: f32 = 0.4;
const EDGE_KEEP: f32 = 0.97;
const EDGE_RISE: [f32; 2] = [2.5, 8.0];
const EDGE_OVER: f32 = 0.12;
/// It must come at the edge at least this squarely (share of its speed). Rails are there to hold a car
/// that comes along them, so out of a track it takes much more.
const EDGE_SQUARE: f32 = 0.35;
const RAIL_SQUARE: f32 = 0.80;

/// Everything that hit one car in one physics step, as changes of its speed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blow {
    /// Upwards, from everything together.
    up: f32,
    /// Given back, because it was only a toy.
    back: Vec3,
    /// How fast the car must rise to get over an edge, 0 = there is none.
    rise: f32,
}

/// Cars that caught an edge in the last step, and what it belongs to. That is no crash.
#[derive(Resource, Default)]
pub struct Tripped(EntityHashMap<Entity>);

impl Tripped {
    pub fn over(&self, car: Entity, thing: Entity) -> bool {
        self.0.get(&car) == Some(&thing)
    }
}

/// How fast a car must rise to get over the thing it ran into at `point`, going `into` it. `None` when
/// that stands higher than `climb` above the wheels at `floor`.
fn over_the_edge(space: &Space, point: Vec3, into: Vec3, floor: f32, climb: f32) -> Option<f32> {
    let above = (point + into.with_y(0.0).normalize() * 0.2).with_y(floor + climb + 0.05);
    let reach = above.y - point.y + 0.5;
    if above.y <= point.y {
        return None;
    }
    let top = space.cast_ray(above, Dir3::NEG_Y, reach, true, &ground_filter())?;
    // A ray that starts inside something says that this is a wall.
    if top.distance < 1e-3 || top.normal.y < 0.5 {
        return None;
    }
    let need = above.y - top.distance - point.y + EDGE_OVER;
    Some((need / (2.0 * crate::units::TICK)).clamp(EDGE_RISE[0], EDGE_RISE[1]))
}

fn absorb(
    collisions: Collisions,
    approach: Res<Approach>,
    space: Space,
    mut tripped: ResMut<Tripped>,
    mut cars: Query<
        (
            &VehicleStats,
            &Wheels,
            &Position,
            &Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        (With<Vehicle>, With<Simulated>),
    >,
    toys: Query<(&RigidBody, &LinearVelocity), (With<PropId>, Without<Vehicle>)>,
    machines: Query<(), Or<(With<Vehicle>, With<Sentry>)>>,
    surfaces: Query<&GroundSurface>,
    mut blows: Local<EntityHashMap<Blow>>,
) {
    blows.clear();
    tripped.0.clear();
    for contact in collisions.iter() {
        let (Some(a), Some(b)) = (contact.body1, contact.body2) else {
            continue;
        };
        let impulse = contact.total_normal_impulse();
        let Some(way) = impulse.try_normalize() else {
            continue;
        };
        let (from_a, from_b) = (approach.of(a).0, approach.of(b).0);
        if (from_a - from_b).dot(way) < CRASH {
            continue;
        }
        // `way` points from a to b: that is where b is pushed.
        for (car, other, out, came) in [(a, b, way, from_a), (b, a, -way, from_b)] {
            let Ok((stats, wheels, position, ..)) = cars.get(car) else {
                continue;
            };
            let lost = impulse.length() / stats.mass;
            let blow = blows.entry(car).or_default();
            let track = |s: Option<&GroundSurface>| s == Some(&GroundSurface::PlasticTrack);
            let on_track = wheels
                .each
                .iter()
                .any(|w| w.contact && track(Some(&w.surface)));
            let square = if on_track && track(surfaces.get(other).ok()) {
                RAIL_SQUARE
            } else {
                EDGE_SQUARE
            };
            if came.dot(out) > square * came.length()
                && out.y.abs() < 0.9
                && !machines.contains(other)
            {
                let points = contact.manifolds.iter().flat_map(|m| &m.points);
                let hit = points.filter(|p| p.normal_impulse > 0.0).map(|p| p.point);
                let lowest = hit.min_by(|x, y| x.y.total_cmp(&y.y));
                let climb = stats.climb + EDGE_SPARE;
                let rise = lowest.and_then(|p| over_the_edge(&space, p, out, position.y, climb));
                if let Some(rise) = rise {
                    blow.rise = blow.rise.max(rise);
                    tripped.0.insert(car, other);
                    continue;
                }
            }
            blow.up -= out.y * lost;
            let gives_way = toys.get(other).is_ok_and(|(body, now)| {
                body.is_dynamic() && now.0.dot(out) > GIVES_WAY * came.dot(out).max(0.0)
            });
            if gives_way {
                blow.back += out.with_y(0.0) * lost * PLOUGH;
            }
        }
    }
    for (car, blow) in &*blows {
        let Ok((stats, _, _, rotation, mut velocity, mut spin)) = cars.get_mut(*car) else {
            continue;
        };
        let (before, turning) = approach.of(*car);
        let kept = |change: f32, [share, most]: [f32; 2]| {
            let most = most * stats.bounce;
            (change * (share * stats.bounce).min(1.0)).clamp(-most, most)
        };
        let thrown = (velocity.y - before.y.max(0.0)).min(blow.up).max(0.0);
        if blow.rise > 0.0 {
            // Lifted over it, and neither turned nor tipped by it.
            velocity.0 = (before * EDGE_KEEP).with_y(before.y.max(blow.rise));
            spin.0 = turning;
            continue;
        }
        velocity.0 += blow.back - Vec3::Y * (thrown - kept(thrown, KEEP_UP));
        let turn = rotation.0.inverse() * (spin.0 - turning);
        let turn = Vec3::new(
            kept(turn.x, KEEP_TUMBLE),
            kept(turn.y, KEEP_YAW),
            kept(turn.z, KEEP_TUMBLE),
        );
        spin.0 = turning + rotation.0 * turn;
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Tripped>().add_systems(
        FixedPostUpdate,
        absorb
            .after(PhysicsSystems::Last)
            .before(SimPostSet::Impacts)
            .run_if(sim_active),
    );
}
