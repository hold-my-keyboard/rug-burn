//! What is left of a broken prop: chunks from the toy factory that fly apart as bodies. Cutting them
//! takes longer than a frame, so a few ways to break are prepared for every kind of prop in the
//! background after the start. Their materials are asked for when something breaks: most are in the
//! room anyway, and the others must not take up memory for nothing.

use super::debris::{Debris, Loose, release};
use super::kit::Fx;
use asset_gen::prelude::{SolidShape, Surface};
use asset_gen::toys::shatter::{self, Chunk};
use avian3d::prelude::Collider;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use core_sim::prelude::{Destructible, FxCue, PropKind};
use render_rt::prelude::Surfaces;
use std::f32::consts::TAU;

/// How many ways each kind of prop can break.
const WAYS: u32 = 2;
/// A broken prop is looked for within this distance of the place where it was hit.
const REACH: f32 = 20.0;

const KINDS: [PropKind; 9] = [
    PropKind::LetterBlock,
    PropKind::Brick,
    PropKind::Marble,
    PropKind::Pencil,
    PropKind::Book,
    PropKind::SodaCan,
    PropKind::Domino,
    PropKind::Cardboard,
    PropKind::Ball,
];

/// A piece of a prop. `M` is a mesh, or the handle of one that the renderer has.
struct Shard<M> {
    meshes: Vec<(M, Surface, Transform)>,
    shape: Collider,
    /// Rough radius.
    size: f32,
    /// Place in the whole prop.
    at: Vec3,
}

#[derive(Resource)]
struct Cutting(Task<Vec<(PropKind, Vec<Shard<Mesh>>)>>);

/// The ways in which every kind of prop can break. Missing until they are cut.
#[derive(Resource)]
pub struct Remains(HashMap<PropKind, Vec<Vec<Shard<Handle<Mesh>>>>>);

/// Nothing for a chunk that is too flat to be a body.
fn cut(chunk: Chunk) -> Option<Shard<Mesh>> {
    let hull = chunk
        .piece
        .solids
        .iter()
        .find_map(|solid| match &solid.shape {
            SolidShape::Hull { points } => Some(points),
            _ => None,
        })?;
    let parts = chunk.piece.parts.iter();
    Some(Shard {
        meshes: parts
            .map(|part| {
                let mesh = part.mesh.mesh(part.surface.kind);
                (mesh, part.surface, part.transform)
            })
            .collect(),
        shape: Collider::convex_hull(hull)?,
        size: hull.iter().map(|p| p.length()).fold(0.0, f32::max),
        at: chunk.at,
    })
}

fn start_cutting(mut commands: Commands) {
    let work = AsyncComputeTaskPool::get().spawn(async {
        let mut all = Vec::new();
        for kind in KINDS {
            for way in 0..WAYS {
                let chunks = shatter::remains(kind, way * 11 + 5);
                let shards: Vec<Shard<Mesh>> = chunks.into_iter().filter_map(cut).collect();
                all.push((kind, shards));
            }
        }
        all
    });
    commands.insert_resource(Cutting(work));
}

fn finish_cutting(
    mut commands: Commands,
    cutting: Option<ResMut<Cutting>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut cutting) = cutting else { return };
    let Some(all) = block_on(future::poll_once(&mut cutting.0)) else {
        return;
    };
    commands.remove_resource::<Cutting>();
    let mut remains = Remains(HashMap::default());
    for (kind, shards) in all {
        let mut ready = Vec::with_capacity(shards.len());
        for shard in shards {
            let mut skins = Vec::with_capacity(shard.meshes.len());
            for (mesh, surface, at) in shard.meshes {
                skins.push((meshes.add(mesh), surface, at));
            }
            ready.push(Shard {
                meshes: skins,
                shape: shard.shape,
                size: shard.size,
                at: shard.at,
            });
        }
        remains.0.entry(kind).or_default().push(ready);
    }
    commands.insert_resource(remains);
}

/// Where a prop was when it broke. It may be put away already, but not in the last picture.
fn place_of(
    props: &Query<(&PropKind, &Destructible, &GlobalTransform)>,
    kind: PropKind,
    point: Vec3,
) -> Option<Transform> {
    let distance = |at: &Transform| at.translation.distance_squared(point);
    props
        .iter()
        .filter(|(other, prop, _)| **other == kind && prop.hit_points <= 0.0)
        .map(|(_, _, at)| at.compute_transform())
        .filter(|at| distance(at) < REACH * REACH)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// Throws the chunks of every prop that has just broken.
pub fn fall_apart(
    mut commands: Commands,
    mut cues: MessageReader<FxCue>,
    remains: Option<Res<Remains>>,
    props: Query<(&PropKind, &Destructible, &GlobalTransform)>,
    lying: Query<(Entity, &Debris)>,
    mut surfaces: Surfaces,
    mut fx: Fx,
) {
    let Some(remains) = remains else { return };
    let mut loose = Vec::new();
    for cue in cues.read() {
        let FxCue::PropBroken {
            kind,
            point,
            direction,
        } = *cue
        else {
            continue;
        };
        let Some(ways) = remains.0.get(&kind).filter(|ways| !ways.is_empty()) else {
            continue;
        };
        let way = (fx.dice.unit() * ways.len() as f32) as usize % ways.len();
        let floor = fx.spot(point).floor;
        let place = place_of(&props, kind, point).unwrap_or_else(|| {
            let turn = Quat::from_rotation_y(fx.dice.range(0.0, TAU));
            Transform::from_translation(point).with_rotation(turn)
        });
        for shard in &ways[way] {
            // The place may be a guess, and what starts below the floor never comes back.
            let at = place.transform_point(shard.at);
            let at = at.with_y(at.y.max(floor + shard.size * 0.4));
            // Away from the hit, and along with whatever broke it.
            let velocity = (at - point).normalize_or(Vec3::Y) * fx.dice.range(8.0, 30.0)
                + direction.normalize_or_zero() * fx.dice.range(6.0, 26.0)
                + Vec3::Y * fx.dice.range(6.0, 24.0);
            let skins = shard.meshes.iter();
            loose.push(Loose {
                name: format!("chunk of a {kind:?}"),
                place: Transform::from_translation(at).with_rotation(place.rotation),
                shape: shard.shape.clone(),
                size: shard.size,
                velocity,
                spin: fx.dice.ball() * 14.0,
                meshes: skins
                    .map(|(mesh, surface, at)| (mesh.clone(), surfaces.get(*surface), *at))
                    .collect(),
                rolls: false,
                smokes: 0.0,
            });
        }
    }
    release(&mut commands, &lying, &mut fx, loose);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, start_cutting)
        .add_systems(Update, finish_cutting);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_domino_leaves_bodies_with_meshes() {
        let chunks = shatter::remains(PropKind::Domino, 5);
        let shards: Vec<Shard<Mesh>> = chunks.into_iter().filter_map(cut).collect();
        assert!(shards.len() > 2, "{} pieces", shards.len());
        for shard in &shards {
            assert!(!shard.meshes.is_empty());
            assert!(shard.size > 0.05 && shard.size < 20.0, "{}", shard.size);
        }
    }
}
