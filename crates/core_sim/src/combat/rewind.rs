//! Hits judged where the shooter saw the target.
//!
//! Somebody who plays over the network sees the other vehicles a moment in the past. If their shots
//! were tested against where everybody is *now*, they would have to aim ahead by their ping. So the
//! authority remembers where every vehicle was during the last ticks, and [`ShotSpace::cast`] tests
//! a shot against the moment its driver was looking at. For bots and for players at this computer
//! it is an ordinary ray cast.

use super::Health;
use crate::space::{Space, cast_ray_at};
use crate::units::TICK;
use crate::vehicle::Vehicle;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Nobody gets to shoot further into the past than this, in seconds. More would let players hit
/// cars that have been behind cover for a while.
pub const MAX_REWIND: f32 = 0.2;

/// Poses kept per vehicle: [`MAX_REWIND`] at 60 Hz, and one more on each side to blend between.
const TRAIL: usize = 14;

/// How far in the past this vehicle's driver sees the others, in seconds. The network layer keeps it
/// up to date; without it a driver sees the present.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub struct ViewDelay(pub f32);

/// Where a vehicle was after each of the last physics steps. Slot 0 is the newest.
#[derive(Component, Clone, Copy, Debug)]
pub struct PoseTrail {
    poses: [(Vec3, Quat); TRAIL],
    len: usize,
}

impl Default for PoseTrail {
    fn default() -> Self {
        Self {
            poses: [(Vec3::ZERO, Quat::IDENTITY); TRAIL],
            len: 0,
        }
    }
}

impl PoseTrail {
    pub fn push(&mut self, position: Vec3, rotation: Quat) {
        self.poses.rotate_right(1);
        self.poses[0] = (position, rotation);
        self.len = (self.len + 1).min(TRAIL);
    }

    /// The pose `seconds` ago, blended between ticks. Older than the trail gives its oldest pose.
    pub fn at(&self, seconds: f32) -> Option<(Vec3, Quat)> {
        let last = self.len.checked_sub(1)?;
        let ticks = (seconds / TICK).clamp(0.0, last as f32);
        let (a, b) = (ticks.floor() as usize, ticks.ceil() as usize);
        let t = ticks - a as f32;
        let (from, to) = (self.poses[a], self.poses[b]);
        Some((from.0.lerp(to.0, t), from.1.slerp(to.1, t)))
    }
}

/// What a shot ran into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotHit {
    pub entity: Entity,
    /// Along the ray.
    pub distance: f32,
    pub normal: Vec3,
    /// Where the shooter saw the hit: use it for tracers and sparks.
    pub point: Vec3,
    /// The same spot on the target where the target is now: use it for
    /// [`DealDamage`](super::DealDamage). Equal to `point` when nothing was rewound.
    pub target_point: Vec3,
    /// The direction of the shot, turned the same way.
    pub target_direction: Vec3,
}

type Target<'a> = (
    Entity,
    &'a PoseTrail,
    &'a Collider,
    &'a Position,
    &'a Rotation,
);

/// Ray casts for weapons that hit at once.
#[derive(SystemParam)]
pub struct ShotSpace<'w, 's> {
    space: Space<'w, 's>,
    targets: Query<'w, 's, Target<'static>, With<Vehicle>>,
    delays: Query<'w, 's, &'static ViewDelay>,
}

impl ShotSpace<'_, '_> {
    /// Plain spatial queries, for everything that needs no rewinding.
    pub fn space(&self) -> &Space<'_, '_> {
        &self.space
    }

    /// The first thing in the way of a shot. The shooter's own body never is.
    pub fn cast(
        &self,
        shooter: Entity,
        from: Vec3,
        direction: Dir3,
        range: f32,
        filter: &SpatialQueryFilter,
    ) -> Option<ShotHit> {
        let mut filter = filter.clone();
        filter.excluded_entities.insert(shooter);
        let delay = self
            .delays
            .get(shooter)
            .map_or(0.0, |d| d.0.clamp(0.0, MAX_REWIND));
        let straight = |hit: RayHitData| {
            let point = from + direction * hit.distance;
            ShotHit {
                entity: hit.entity,
                distance: hit.distance,
                normal: hit.normal,
                point,
                target_point: point,
                target_direction: *direction,
            }
        };
        if delay < TICK * 0.5 {
            return self
                .space
                .cast_ray(from, direction, range, true, &filter)
                .map(straight);
        }

        // Everything that is not a vehicle stands still as far as anybody can tell.
        let excluded = filter.excluded_entities.clone();
        let vehicles_wanted = filter.mask.has_all(crate::layers::Layer::Vehicle);
        filter
            .excluded_entities
            .extend(self.targets.iter().map(|(entity, ..)| entity));
        let mut best = self
            .space
            .cast_ray(from, direction, range, true, &filter)
            .map(straight);
        if !vehicles_wanted {
            return best;
        }
        for (entity, trail, collider, position, rotation) in &self.targets {
            if excluded.contains(&entity) {
                continue;
            }
            let Some((then_position, then_rotation)) = trail.at(delay) else {
                continue;
            };
            let limit = best.map_or(range, |b| b.distance);
            let hit = cast_ray_at(
                collider,
                then_position,
                then_rotation,
                from,
                *direction,
                limit,
                true,
            );
            let Some((distance, normal)) = hit else {
                continue;
            };
            let point = from + direction * distance;
            let turn = rotation.0 * then_rotation.inverse();
            best = Some(ShotHit {
                entity,
                distance,
                normal,
                point,
                target_point: position.0 + turn * (point - then_position),
                target_direction: turn * *direction,
            });
        }
        best
    }
}

/// Runs after the physics step, on the authority.
pub(super) fn record_trails(
    mut commands: Commands,
    mut vehicles: Query<(&Position, &Rotation, &mut PoseTrail), With<Vehicle>>,
    fresh: Query<Entity, (With<Vehicle>, With<Health>, Without<PoseTrail>)>,
) {
    for (position, rotation, mut trail) in &mut vehicles {
        trail.push(position.0, rotation.0);
    }
    for entity in &fresh {
        commands.entity(entity).insert(PoseTrail::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::{shot_filter, vehicle_layers, world_layers};
    use crate::prelude::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            PhysicsPlugins::default(),
            CoreSimPlugin,
        ))
        .insert_resource(Gravity(Vec3::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )));
        app.finish();
        app.cleanup();
        app
    }

    fn step(app: &mut App) {
        app.update();
    }

    fn cast(app: &mut App, shooter: Entity, from: Vec3, direction: Vec3) -> Option<ShotHit> {
        app.world_mut()
            .run_system_once(move |shots: ShotSpace| {
                shots.cast(
                    shooter,
                    from,
                    Dir3::new(direction).unwrap(),
                    300.0,
                    &shot_filter(),
                )
            })
            .unwrap()
    }

    /// A target that drives to the right at 120 units/s, 50 units in front of the shooter.
    fn scene(app: &mut App) -> (Entity, Entity) {
        let shooter = app.world_mut().spawn(Name::new("shooter")).id();
        let target = app
            .world_mut()
            .spawn((
                Vehicle::default(),
                Health::full(100.0),
                RigidBody::Kinematic,
                Collider::cuboid(4.0, 4.0, 4.0),
                vehicle_layers(),
                Transform::from_xyz(-40.0, 0.0, -50.0),
                LinearVelocity(Vec3::X * 120.0),
            ))
            .id();
        for _ in 0..20 {
            step(app);
        }
        let x = app.world().get::<Position>(target).unwrap().x;
        assert!(x > -10.0, "the target drives: {x}");
        (shooter, target)
    }

    #[test]
    fn a_driver_in_the_present_hits_where_things_are() {
        let mut app = app();
        let (shooter, target) = scene(&mut app);
        let x = app.world().get::<Position>(target).unwrap().x;
        let hit = cast(&mut app, shooter, Vec3::X * x, Vec3::NEG_Z).expect("aimed at it");
        assert_eq!(hit.entity, target);
        assert_eq!(hit.point, hit.target_point);
        assert!(cast(&mut app, shooter, Vec3::X * (x - 12.0), Vec3::NEG_Z).is_none());
    }

    #[test]
    fn a_delayed_driver_hits_where_the_target_was() {
        let mut app = app();
        let (shooter, target) = scene(&mut app);
        app.world_mut().entity_mut(shooter).insert(ViewDelay(0.1));
        let x = app.world().get::<Position>(target).unwrap().x;
        // 0.1 s at 120 units/s: it was 12 units further left.
        let then = Vec3::X * (x - 12.0 + 1.0);
        let hit = cast(&mut app, shooter, then, Vec3::NEG_Z).expect("aimed at the past");
        assert_eq!(hit.entity, target);
        assert!(
            (hit.point.x - then.x).abs() < 1e-3,
            "sparks where it was seen"
        );
        assert!(
            (hit.target_point.x - (x + 1.0)).abs() < 0.05,
            "damage lands on the same spot of the car as it is now: {} for {}",
            hit.target_point.x,
            x + 1.0
        );
        assert!(
            cast(&mut app, shooter, Vec3::X * x, Vec3::NEG_Z).is_none(),
            "and not where it is now"
        );
    }

    #[test]
    fn walls_still_stop_delayed_shots_and_nobody_goes_back_for_ever() {
        let mut app = app();
        let (shooter, target) = scene(&mut app);
        app.world_mut().entity_mut(shooter).insert(ViewDelay(5.0));
        let x = app.world().get::<Position>(target).unwrap().x;
        let then = Vec3::X * (x - 120.0 * MAX_REWIND);
        let hit = cast(&mut app, shooter, then, Vec3::NEG_Z);
        assert_eq!(hit.map(|h| h.entity), Some(target), "capped at MAX_REWIND");
        let wall = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(200.0, 20.0, 1.0),
                world_layers(),
                Transform::from_xyz(0.0, 0.0, -20.0),
            ))
            .id();
        step(&mut app);
        step(&mut app);
        let x = app.world().get::<Position>(target).unwrap().x;
        let then = Vec3::X * (x - 120.0 * MAX_REWIND);
        let hit = cast(&mut app, shooter, then, Vec3::NEG_Z).unwrap();
        assert_eq!(hit.entity, wall);
    }

    #[test]
    fn a_short_trail_answers_with_what_it_has() {
        let mut trail = PoseTrail::default();
        assert!(trail.at(0.1).is_none());
        trail.push(Vec3::X, Quat::IDENTITY);
        assert_eq!(trail.at(0.1).unwrap().0, Vec3::X);
        trail.push(Vec3::X * 2.0, Quat::IDENTITY);
        assert_eq!(trail.at(0.0).unwrap().0, Vec3::X * 2.0);
        assert!((trail.at(TICK * 0.5).unwrap().0.x - 1.5).abs() < 1e-4);
    }
}
