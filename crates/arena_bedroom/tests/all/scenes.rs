//! The room is spawned as Bevy scenes. A scene that fails says so in the log and leaves an empty entity
//! behind, so this counts what really stands in the world.

use crate::common;

use arena_bedroom::level::Level;
use arena_bedroom::{ArenaEntity, solid_collider, toy_collider};
use asset_gen::prelude::Detail;
use avian3d::prelude::*;
use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::prelude::*;
use common::Crowd;
use core_sim::arena::{PropHome, PropId, PropKind, Volume};
use core_sim::pickups::Pickup;
use core_sim::surface::GroundSurface;

fn count<D: QueryData, F: QueryFilter>(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query_filtered::<D, F>().iter(world).count()
}

#[test]
fn everything_of_the_level_stands_in_the_world() {
    let mut app = Crowd::new().app;
    let level = Level::build(Detail::SolidsOnly);
    type Placed = (With<ArenaEntity>, With<Name>, With<Transform>);

    let solids = level.piece.solids.iter();
    let solids = solids.filter(|s| solid_collider(s).is_some()).count();
    type Fixed = (
        &'static Collider,
        &'static GroundSurface,
        &'static CollisionLayers,
    );
    assert_eq!(
        count::<Fixed, (Placed, Without<PropId>)>(&mut app),
        solids,
        "floor, walls and furniture"
    );

    type Acting = (&'static Volume, &'static GlobalTransform);
    assert_eq!(
        count::<Acting, Placed>(&mut app),
        level.volumes.len(),
        "hazards"
    );
    assert_eq!(
        count::<&'static Pickup, Placed>(&mut app),
        level.info.pickups.len(),
        "pickup pads"
    );

    let loose = level.props.iter();
    let loose = loose
        .filter(|p| toy_collider(&level.toys[p.toy]).is_some())
        .count();
    type Loose = (
        (&'static PropId, &'static PropKind, &'static PropHome),
        (
            &'static Collider,
            &'static ColliderDensity,
            &'static GroundSurface,
        ),
        (
            &'static Restitution,
            &'static Friction,
            &'static SleepThreshold,
        ),
    );
    assert_eq!(count::<Loose, Placed>(&mut app), loose, "loose things");
}
