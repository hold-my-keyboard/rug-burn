//! Keeps the [`RoadMap`] up to date: compiles a new graph when the arena changes and finds out what
//! the roads are made of, a few per tick.

use super::{RoadMap, is_special};
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::Layer;
use core_sim::prelude::*;

/// Roads looked at per tick. A map of 1500 roads is done before the countdown is over.
const PER_TICK: usize = 14;
/// Where along a road the ground is sampled.
const SAMPLES: [f32; 3] = [0.25, 0.5, 0.75];

pub fn survey(
    arena: Res<ArenaInfo>,
    mut map: ResMut<RoadMap>,
    space: SpatialQuery,
    surfaces: Query<&GroundSurface>,
) {
    if arena.is_changed() {
        *map = RoadMap::compile(&arena.nav, map.edition.wrapping_add(1));
        return;
    }
    if map.surveyed >= map.roads.len() {
        return;
    }
    let filter = SpatialQueryFilter::from_mask([Layer::World]);
    for _ in 0..PER_TICK {
        let index = map.surveyed;
        let Some(road) = map.roads.get(index).copied() else {
            return;
        };
        map.surveyed += 1;
        if is_special(road.kind) {
            continue;
        }
        let (a, b) = (map.node(road.from).position, map.node(road.to).position);
        // The stickiest sample counts: half a road of soda is a road through soda.
        let worst = SAMPLES
            .iter()
            .filter_map(|t| {
                let above = a.lerp(b, *t) + Vec3::Y * 4.0;
                let hit = space.cast_ray(above, Dir3::NEG_Y, 9.0, true, &filter)?;
                Some(surfaces.get(hit.entity).copied().unwrap_or_default())
            })
            .max_by(|x, y| {
                let drag = |s: &GroundSurface| s.contact(Drivetrain::Slick).drag;
                drag(x).total_cmp(&drag(y))
            });
        if let Some(surface) = worst {
            map.roads[index].surface = surface;
        }
    }
}
