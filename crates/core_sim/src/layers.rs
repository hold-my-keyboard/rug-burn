//! Collision layers. Every collider in the game picks its layers from here.

use avian3d::prelude::*;

/// What a collider is.
#[derive(PhysicsLayer, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Static arena geometry: floor, furniture, tracks.
    #[default]
    World,
    /// Vehicle bodies.
    Vehicle,
    /// Movable arena objects: blocks, marbles, pencils, bricks.
    Prop,
    /// Physical projectiles (mines, saw blades, shells that use rigid bodies).
    Projectile,
    /// Broken-off parts and shards. They hit the world and nothing else.
    Debris,
    /// Trigger volumes: pickups, boosters, wind, capture zones, checkpoints.
    Sensor,
    /// The box around a vehicle that meets other vehicles, and nothing else. Queries that look for
    /// vehicles want [`Layer::Vehicle`].
    CrashBox,
}

/// Static arena geometry collides with everything that moves.
pub fn world_layers() -> CollisionLayers {
    CollisionLayers::new(
        Layer::World,
        [
            Layer::Vehicle,
            Layer::Prop,
            Layer::Projectile,
            Layer::Debris,
        ],
    )
}

/// The hull of a vehicle. Other vehicles meet its crash box instead, see [`crash_box_layers`].
pub fn vehicle_layers() -> CollisionLayers {
    CollisionLayers::new(
        Layer::Vehicle,
        [Layer::World, Layer::Prop, Layer::Projectile, Layer::Sensor],
    )
}

/// The box that meets the boxes of other vehicles.
pub fn crash_box_layers() -> CollisionLayers {
    CollisionLayers::new(Layer::CrashBox, [Layer::CrashBox])
}

/// A trailer that stands on its own: hull and crash box in one, so that shots, the room and cars all
/// meet it.
pub fn sentry_layers() -> CollisionLayers {
    CollisionLayers::new(
        [Layer::Vehicle, Layer::CrashBox],
        [
            Layer::World,
            Layer::Prop,
            Layer::Projectile,
            Layer::Sensor,
            Layer::CrashBox,
        ],
    )
}

/// The crash box of a car that was pressed flat: wheels roll over it, nothing bumps into it.
pub fn flat_crash_box_layers() -> CollisionLayers {
    CollisionLayers::new(Layer::CrashBox, LayerMask::NONE)
}

/// Blocks, marbles and pencils push each other and are pushed.
pub fn prop_layers() -> CollisionLayers {
    CollisionLayers::new(
        Layer::Prop,
        [Layer::World, Layer::Vehicle, Layer::Prop, Layer::Projectile],
    )
}

/// Shots fly through each other and through debris.
pub fn projectile_layers() -> CollisionLayers {
    CollisionLayers::new(
        Layer::Projectile,
        [Layer::World, Layer::Vehicle, Layer::Prop],
    )
}

/// Broken pieces lie on the room and stop nobody.
pub fn debris_layers() -> CollisionLayers {
    CollisionLayers::new(Layer::Debris, [Layer::World])
}

/// Zones notice vehicles only.
pub fn sensor_layers() -> CollisionLayers {
    CollisionLayers::new(Layer::Sensor, [Layer::Vehicle])
}

/// Everything a wheel can stand on.
pub fn ground_filter() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop])
}

/// Everything that stops a shot.
pub fn shot_filter() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop, Layer::Vehicle])
}

/// What blocks a line of sight.
pub fn sight_filter() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop])
}
