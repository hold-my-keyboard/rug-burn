//! Rays and sweeps through the room that never bring the game down.
//!
//! The geometry library gives up with a panic when a long ray meets the edge of a small convex body just so
//! (parry3d 0.31.1, `point_tetrahedron.rs`, "assertion failed: denom != 0.0"). It is one ray out of very
//! many, but with eight bots looking around it happens about once an hour, and it would close the game in
//! the middle of a match. Here such a ray is asked again from a hair beside.

use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::cell::Cell;
use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// How far beside the first try the next ones start, units. Nothing in the room is that thin.
const BESIDE: f32 = 0.004;
const TRIES: i32 = 4;

thread_local! {
    static ASKING: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread is in the middle of a ray that will be asked again if it fails. A crash report has
/// nothing to say about those.
pub fn asking() -> bool {
    ASKING.get()
}

/// Asks from a hair beside for as long as the answer is a panic. Whoever gets none at all sees nothing.
fn again<T>(ask: impl Fn(Vec3) -> Option<T>) -> Option<T> {
    let before = ASKING.replace(true);
    // The first one asks for exactly what the caller wants, the others leave its plane in all directions.
    let answer = (0..TRIES).find_map(|n| {
        let beside = Vec3::new(1.0, -0.6, 0.8) * (n as f32 * BESIDE);
        catch_unwind(AssertUnwindSafe(|| ask(beside))).ok()
    });
    ASKING.set(before);
    answer.flatten()
}

/// What [`SpatialQuery`] does, for everybody who must not fall over. Use it in place of that one.
#[derive(SystemParam)]
pub struct Space<'w, 's> {
    query: SpatialQuery<'w, 's>,
}

impl<'w, 's> Deref for Space<'w, 's> {
    type Target = SpatialQuery<'w, 's>;

    fn deref(&self) -> &Self::Target {
        &self.query
    }
}

impl Space<'_, '_> {
    pub fn cast_ray(
        &self,
        origin: Vec3,
        direction: Dir3,
        max_distance: f32,
        solid: bool,
        filter: &SpatialQueryFilter,
    ) -> Option<RayHitData> {
        again(|beside| {
            self.query
                .cast_ray(origin + beside, direction, max_distance, solid, filter)
        })
    }

    pub fn cast_ray_predicate(
        &self,
        origin: Vec3,
        direction: Dir3,
        max_distance: f32,
        solid: bool,
        filter: &SpatialQueryFilter,
        predicate: &dyn Fn(Entity) -> bool,
    ) -> Option<RayHitData> {
        again(|beside| {
            self.query.cast_ray_predicate(
                origin + beside,
                direction,
                max_distance,
                solid,
                filter,
                predicate,
            )
        })
    }

    pub fn cast_shape(
        &self,
        shape: &Collider,
        origin: Vec3,
        rotation: Quat,
        direction: Dir3,
        config: &ShapeCastConfig,
        filter: &SpatialQueryFilter,
    ) -> Option<ShapeHitData> {
        again(|beside| {
            self.query
                .cast_shape(shape, origin + beside, rotation, direction, config, filter)
        })
    }

    pub fn cast_shape_predicate(
        &self,
        shape: &Collider,
        origin: Vec3,
        rotation: Quat,
        direction: Dir3,
        config: &ShapeCastConfig,
        filter: &SpatialQueryFilter,
        predicate: &dyn Fn(Entity) -> bool,
    ) -> Option<ShapeHitData> {
        again(|beside| {
            self.query.cast_shape_predicate(
                shape,
                origin + beside,
                rotation,
                direction,
                config,
                filter,
                predicate,
            )
        })
    }

    pub fn project_point(
        &self,
        point: Vec3,
        solid: bool,
        filter: &SpatialQueryFilter,
    ) -> Option<PointProjection> {
        again(|beside| self.query.project_point(point + beside, solid, filter))
    }
}

/// The same for one body that is not where the world has it.
pub fn cast_ray_at(
    collider: &Collider,
    position: Vec3,
    rotation: Quat,
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
    solid: bool,
) -> Option<(f32, Vec3)> {
    again(|beside| {
        let from = origin + beside;
        collider.cast_ray(position, rotation, from, direction, max_distance, solid)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_that_fails_is_asked_again_from_beside() {
        let asked = Cell::new(0);
        let answer = again(|beside| {
            asked.set(asked.get() + 1);
            assert!(asking() && beside != Vec3::ZERO, "the first one fails");
            Some(beside.length())
        });
        assert_eq!(asked.get(), 2);
        assert!(answer.is_some_and(|far| far > 0.0 && far < 0.01));
        let hopeless: Option<()> = again(|_| panic!("always"));
        assert_eq!((hopeless, asking()), (None, false));
        // An honest "nothing there" is an answer.
        asked.set(0);
        let nothing: Option<()> = again(|_| {
            asked.set(asked.get() + 1);
            None
        });
        assert_eq!((nothing, asked.get()), (None, 1));
    }
}
