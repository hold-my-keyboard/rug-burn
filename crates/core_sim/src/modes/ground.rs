//! Where a car fits: on the ground, clear of walls, props, mines and other cars, with enough room for
//! a big rig.

use super::book::{Ledger, SeatBook};
use super::state::Ghost;
use crate::arena::ArenaInfo;
use crate::combat::{GroundPatch, Health, Projectile, ProjectileKind};
use crate::layers::{Layer, sight_filter};
use crate::shells::Shell;
use crate::space::Space;
use crate::vehicle::{Vehicle, Wheels};
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Free space kept around a new car.
const GAP: f32 = 1.5;
/// Cars are set down this far above the ground and settle on their springs.
const DROP: f32 = 0.25;
/// The lowest part of a car's space is not tested, so that rugs, lips and slopes are no obstacle.
const LIFT: f32 = 1.3;
/// The ground is looked for this far above and below a point.
const SETTLE_UP: f32 = 4.0;
const SETTLE_DOWN: f32 = 9.0;
/// No car appears this close to somebody's mine, or to the edge of a puddle of oil or glue.
const MINE_ROOM: f32 = 12.0;
const PUDDLE_ROOM: f32 = 5.0;
/// Lanes beside the course line for cars that come back at a gate.
const LANES: [f32; 5] = [0.0, 7.0, -7.0, 14.0, -14.0];
/// Race: a car that comes to grief again on the same leg gets this much more run-up...
const RUN_UP: f32 = 16.0;
/// ...and from this time on it continues beyond where it had come to, further along with every time.
/// Nobody has to try the same narrow track all evening.
const MERCY_AFTER: u8 = 2;
const MERCY_STEP: f32 = 25.0;
/// Race: a car comes back rolling at this speed where the road goes straight on, and slower the more
/// it bends within the next stretch. From this much of a bend on it stands (cosine of the angle).
const ROLLING_SPEED: f32 = 18.0;
const ROLLING_AHEAD: f32 = 25.0;
const ROLLING_BEND: f32 = 0.8;
/// Race: units behind the last gate at which a car comes back the first time.
const BEHIND_GATE: f32 = 6.0;
/// Where a driver's eyes and guns are, above the ground.
pub const EYES: f32 = 2.5;
/// The directions in which the view ahead is measured, in radians off the nose.
const VIEW: [f32; 7] = [0.0, 0.15, -0.15, 0.35, -0.35, 0.6, -0.6];

/// A place for a car: on the ground, tilted with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

/// A place for a car, and how fast it is already going there, straight ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pose: Pose,
    pub speed: f32,
}

impl Start {
    pub fn standing(pose: Pose) -> Self {
        Self { pose, speed: 0.0 }
    }

    pub fn velocity(&self) -> Vec3 {
        self.pose.rotation * Vec3::NEG_Z * self.speed
    }

    /// Wheels that already turn as fast as the car goes, or it would come back with a skid.
    pub fn wheels(&self, shell: Shell) -> Wheels {
        let mut wheels = Wheels::default();
        for (state, wheel) in wheels.each.iter_mut().zip(shell.spec().wheels.iter()) {
            if wheel.radius > 0.0 {
                state.spin_speed = self.speed / wheel.radius;
            }
        }
        wheels
    }
}

/// How fast a car may come back on a course that goes `forward` here and is at `later` a moment
/// after that.
fn rolling_speed(here: Vec3, forward: Vec3, later: Vec3) -> f32 {
    let straight = (later - here).normalize_or(forward).dot(forward);
    ROLLING_SPEED * ((straight - ROLLING_BEND) / (1.0 - ROLLING_BEND)).clamp(0.0, 1.0)
}

/// The box of space one car takes up.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    pub pose: Pose,
    half: Vec3,
}

impl Footprint {
    pub fn new(shell: Shell, pose: Pose) -> Self {
        Self {
            pose,
            half: shell.spec().size / 2.0,
        }
    }

    /// Whether two cars come closer than `gap`. Seen from above, as boxes, and by height.
    pub fn overlaps(&self, other: &Self, gap: f32) -> bool {
        let apart = other.pose.position - self.pose.position;
        if apart.y.abs() > 2.0 * self.half.y.max(other.half.y) {
            return false;
        }
        let flat = |r: Quat, axis: Vec3| (r * axis).xz().normalize_or(Vec2::X);
        let axes = [
            flat(self.pose.rotation, Vec3::X),
            flat(self.pose.rotation, Vec3::Z),
            flat(other.pose.rotation, Vec3::X),
            flat(other.pose.rotation, Vec3::Z),
        ];
        // Two boxes are apart if they are apart along one of their four axes.
        axes.iter().all(|axis| {
            let reach = self.half.x * axes[0].dot(*axis).abs()
                + self.half.z * axes[1].dot(*axis).abs()
                + other.half.x * axes[2].dot(*axis).abs()
                + other.half.z * axes[3].dot(*axis).abs();
            apart.xz().dot(*axis).abs() < reach + gap
        })
    }
}

/// Everything the choice of a place depends on, except the seat itself. Reads only.
#[derive(SystemParam)]
pub struct Field<'w, 's> {
    pub arena: Res<'w, ArenaInfo>,
    space: Space<'w, 's>,
    pub cars: Query<
        'w,
        's,
        (
            Entity,
            &'static Vehicle,
            &'static Position,
            &'static Rotation,
            &'static Health,
            Has<Ghost>,
        ),
    >,
    shots: Query<'w, 's, (&'static Projectile, &'static Transform)>,
    puddles: Query<'w, 's, (&'static GroundPatch, &'static Transform)>,
}

impl Field<'_, '_> {
    /// The space all cars take up now, except `skip`.
    pub fn footprints(&self, skip: Option<Entity>) -> Vec<Footprint> {
        self.cars
            .iter()
            .filter(|(entity, ..)| Some(*entity) != skip)
            .map(|(_, vehicle, position, rotation, ..)| {
                Footprint::new(
                    vehicle.shell,
                    Pose {
                        position: position.0,
                        rotation: rotation.0,
                    },
                )
            })
            .collect()
    }

    /// Puts a point on the ground below or just above it. `None` where there is no ground or it is
    /// too steep to stand on.
    pub fn settle(&self, point: Vec3, yaw: f32) -> Option<Pose> {
        let from = point + Vec3::Y * SETTLE_UP;
        let hit = self.space.cast_ray(
            from,
            Dir3::NEG_Y,
            SETTLE_UP + SETTLE_DOWN,
            true,
            &SpatialQueryFilter::from_mask(Layer::World),
        )?;
        if hit.normal.y < 0.7 {
            return None;
        }
        let ground = from - Vec3::Y * hit.distance;
        Some(Pose {
            position: ground + Vec3::Y * DROP,
            rotation: Quat::from_rotation_arc(Vec3::Y, hit.normal) * Quat::from_rotation_y(yaw),
        })
    }

    /// Whether a car fits here without touching anything. `taken` are the cars that count,
    /// including those placed this tick, which the physics does not know yet.
    pub fn is_clear(
        &self,
        shell: Shell,
        pose: Pose,
        taken: &[Footprint],
        skip: Option<Entity>,
    ) -> bool {
        let mine = Footprint::new(shell, pose);
        if taken.iter().any(|other| other.overlaps(&mine, GAP)) {
            return false;
        }
        let far = |at: &Transform, room: f32| at.translation.distance(pose.position) > room;
        let mined = self
            .shots
            .iter()
            .any(|(shot, at)| shot.kind == ProjectileKind::Mine && !far(at, MINE_ROOM));
        let wet = self
            .puddles
            .iter()
            .any(|(puddle, at)| !far(at, puddle.radius + PUDDLE_ROOM));
        if mined || wet {
            return false;
        }
        let size = shell.spec().size;
        let tall = size.y - LIFT;
        let center = pose.position + pose.rotation * Vec3::Y * (LIFT + tall / 2.0);
        let empty = |margin: f32, mask: LayerMask| {
            let space = Collider::cuboid(size.x + margin * 2.0, tall, size.z + margin * 2.0);
            let filter = SpatialQueryFilter::from_mask(mask).with_excluded_entities(skip);
            let mut empty = true;
            self.space
                .shape_intersections_callback(&space, center, pose.rotation, &filter, |_| {
                    empty = false;
                    false
                });
            empty
        };
        // Walls may be close, things that move may not.
        empty(0.2, Layer::World.into()) && empty(GAP, [Layer::Prop, Layer::Vehicle].into())
    }

    /// A clear place at a point, or in rings around it.
    pub fn near(
        &self,
        shell: Shell,
        point: Vec3,
        yaw: f32,
        taken: &[Footprint],
        skip: Option<Entity>,
    ) -> Option<Pose> {
        let rings = [9.0, 16.0, 24.0].into_iter().flat_map(|radius| {
            (0..8).map(move |i| {
                let angle = i as f32 / 8.0 * std::f32::consts::TAU;
                Vec3::new(angle.sin(), 0.0, angle.cos()) * radius
            })
        });
        std::iter::once(Vec3::ZERO)
            .chain(rings)
            .filter_map(|offset| self.settle(point + offset, yaw))
            .filter(|pose| (pose.position.y - point.y).abs() < SETTLE_UP)
            .find(|pose| self.is_clear(shell, *pose, taken, skip))
    }

    /// A clear place on the race course for a car whose next gate is `gate`: at the last one, rolling,
    /// or with some help if it has failed on this leg before.
    pub fn on_course(
        &self,
        shell: Shell,
        ledger: &Ledger,
        book: &SeatBook,
        gate: usize,
        taken: &[Footprint],
        skip: Option<Entity>,
    ) -> Option<Start> {
        let course = &ledger.course;
        if course.is_empty() {
            return None;
        }
        let last = course.before(gate);
        // Units after the last gate, or before it.
        let mut places: Vec<f32> = Vec::new();
        if let Some(times) = book.setbacks.checked_sub(MERCY_AFTER) {
            let furthest = course.leg_length(gate) - BEHIND_GATE;
            let along = (book.reached + (f32::from(times) + 1.0) * MERCY_STEP).min(furthest);
            places.extend([0.0, 12.0, 24.0, 36.0].map(|back| (along - back).max(0.0)));
        } else if book.setbacks == 0 {
            places.push(BEHIND_GATE);
        }
        let run_up = f32::from(book.setbacks.min(MERCY_AFTER - 1)) * RUN_UP;
        places.extend([10.0, 24.0, 38.0, 52.0].map(|back| -(back + run_up)));
        let width = course.gates[last]
            .half_width
            .min(course.gates[gate].half_width);
        for ahead in places {
            let place = course.place_near(last, ahead);
            let later = course.place_near(last, ahead + ROLLING_AHEAD);
            let forward = place.forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
            let yaw = (-forward.x).atan2(-forward.z);
            let right = forward.cross(Vec3::Y);
            for lane in LANES {
                if lane != 0.0 && lane.abs() + shell.spec().size.x / 2.0 > width {
                    continue;
                }
                let spot = place.point + right * lane;
                let pose = self
                    .settle(spot, yaw)
                    .filter(|pose| (pose.position.y - spot.y).abs() < SETTLE_UP)
                    .filter(|pose| self.is_clear(shell, *pose, taken, skip));
                if let Some(pose) = pose {
                    return Some(Start {
                        pose,
                        speed: rolling_speed(place.point, place.forward, later.point),
                    });
                }
            }
        }
        let gate = &course.gates[last];
        let yaw = (-gate.forward.x).atan2(-gate.forward.z);
        self.near(shell, gate.position, yaw, taken, skip)
            .map(Start::standing)
    }

    /// How far a driver at this place sees ahead, on average over a fan of directions. Views longer
    /// than `enough` count as that.
    pub fn view(&self, pose: Pose, enough: f32) -> f32 {
        let eyes = pose.position + pose.rotation * Vec3::Y * EYES;
        let free = |angle: f32| {
            let way = pose.rotation * Vec3::new(angle.sin(), 0.0, -angle.cos());
            let Ok(way) = Dir3::new(way) else {
                return 0.0;
            };
            self.space
                .cast_ray(eyes, way, enough, true, &sight_filter())
                .map_or(enough, |hit| hit.distance)
        };
        VIEW.into_iter().map(free).sum::<f32>() / VIEW.len() as f32
    }

    /// Whether anything blocks the view between two points.
    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let Ok((direction, distance)) = Dir3::new_and_length(to - from) else {
            return true;
        };
        self.space
            .cast_ray(from, direction, distance, true, &sight_filter())
            .is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32, yaw: f32) -> Pose {
        Pose {
            position: Vec3::new(x, 0.0, z),
            rotation: Quat::from_rotation_y(yaw),
        }
    }

    #[test]
    fn a_car_comes_back_rolling_where_the_road_is_straight() {
        let speed = |later: Vec3| rolling_speed(Vec3::ZERO, Vec3::NEG_Z, later);
        assert!(speed(Vec3::NEG_Z * 25.0) > ROLLING_SPEED * 0.99);
        let bend = speed(Vec3::new(8.0, 0.0, -23.0));
        assert!(bend > 5.0 && bend < ROLLING_SPEED * 0.8, "{bend}");
        assert_eq!(speed(Vec3::X * 25.0), 0.0, "round the corner");
        let start = Start {
            pose: at(0.0, 0.0, std::f32::consts::FRAC_PI_2),
            speed: 10.0,
        };
        assert!(start.velocity().distance(Vec3::NEG_X * 10.0) < 1e-4);
        let wheel = &Shell::Dustmite.spec().wheels[0];
        let rim = start.wheels(Shell::Dustmite).each[0].spin_speed * wheel.radius;
        assert!((rim - 10.0).abs() < 1e-3, "the rim turns at {rim}");
    }

    #[test]
    fn footprints_know_which_way_a_car_points() {
        let rig = |pose| Footprint::new(Shell::Longhaul, pose);
        // Side by side two rigs need little room, nose to tail much.
        assert!(!rig(at(0.0, 0.0, 0.0)).overlaps(&rig(at(6.0, 0.0, 0.0)), 1.0));
        assert!(rig(at(0.0, 0.0, 0.0)).overlaps(&rig(at(0.0, 6.0, 0.0)), 1.0));
        assert!(!rig(at(0.0, 0.0, 0.0)).overlaps(&rig(at(0.0, 12.5, 0.0)), 1.0));
        // One across the nose of the other.
        let across = std::f32::consts::FRAC_PI_2;
        assert!(rig(at(0.0, 0.0, 0.0)).overlaps(&rig(at(6.0, 0.0, across)), 1.0));
        // On the shelf above.
        let mut above = at(0.0, 0.0, 0.0);
        above.position.y = 20.0;
        assert!(!rig(at(0.0, 0.0, 0.0)).overlaps(&rig(above), 1.0));
    }
}
