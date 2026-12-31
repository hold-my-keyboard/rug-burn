//! Loads the item models on worker threads and hands out their parts.

use asset_gen::prelude::*;
use asset_gen::simplify;
use asset_gen::weapons::WeaponModel;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::futures_lite::future;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};
use render_rt::prelude::*;
use std::sync::Arc;

/// Levels of detail per part.
const LEVELS: usize = 4;

/// Everything this module draws, by its path below `assets/models`.
const FILES: [&str; 9] = [
    "pickups/pad",
    "pickups/repair",
    "pickups/ammo",
    "pickups/boost",
    "pickups/overcharge",
    "pickups/shield",
    "pickups/super_gun",
    "pickups/super_item",
    "weapons/sentry_trailer",
];

/// One mesh of one material.
pub struct ItemPart {
    lods: Vec<Handle<Mesh>>,
    radius: f32,
    /// Lowest and highest corner in the frame of its node.
    pub bounds: (Vec3, Vec3),
    pub surface: Surface,
}

impl ItemPart {
    /// The components that show this part in the given material.
    pub fn visual(&self, surface: &SurfaceHandle) -> impl Bundle + use<> {
        visual_lods(self.lods.clone(), self.radius, surface)
    }

    /// The finest mesh, for something that lies about on its own.
    pub fn mesh(&self) -> Option<Handle<Mesh>> {
        self.lods.first().cloned()
    }
}

/// A loaded model, ready to be spawned any number of times.
pub struct ItemModel {
    /// Node tree and the jobs of the nodes. Its meshes are gone, they are in `parts`.
    pub model: WeaponModel,
    /// For every node its meshes.
    pub parts: Vec<Vec<ItemPart>>,
}

impl ItemModel {
    /// Spawns one entity per node below `root`, in the order of the nodes. Nodes that `wanted` turns
    /// down stay empty, but still carry their children.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        surfaces: &mut Surfaces,
        root: Entity,
        wanted: impl Fn(&str) -> bool,
    ) -> Vec<Entity> {
        let mut entities: Vec<Entity> = Vec::with_capacity(self.parts.len());
        for (node, parts) in self.model.data.nodes.iter().zip(&self.parts) {
            let parent = node.parent.map_or(root, |p| entities[p]);
            let entity = commands
                .spawn((
                    Name::new(node.name.clone()),
                    ChildOf(parent),
                    node.transform,
                    Visibility::default(),
                ))
                .id();
            for part in parts.iter().filter(|_| wanted(&node.name)) {
                let surface = surfaces.get(part.surface);
                commands.spawn((ChildOf(entity), part.visual(&surface), Transform::default()));
            }
            entities.push(entity);
        }
        entities
    }
}

/// A part as the worker thread leaves it: levels that came out the same are only there once, `order`
/// says which mesh each level uses.
struct PreparedPart {
    meshes: Vec<Mesh>,
    order: Vec<usize>,
    radius: f32,
    bounds: (Vec3, Vec3),
    surface: Surface,
}

type Prepared = (WeaponModel, Vec<Vec<PreparedPart>>);

/// The models of this module. Empty at first, filled by worker threads.
#[derive(Resource, Default)]
pub struct ItemModels {
    ready: HashMap<&'static str, Arc<ItemModel>>,
    waiting: Vec<(&'static str, Task<Result<Prepared, String>>)>,
    failed: usize,
}

impl ItemModels {
    /// `None` while it is loading, or if it could not be loaded.
    pub fn get(&self, file: &str) -> Option<Arc<ItemModel>> {
        self.ready.get(file).cloned()
    }
}

/// How many models are done, out of how many. For the loading screen.
pub fn progress(world: &World) -> (u32, u32) {
    let Some(models) = world.get_resource::<ItemModels>() else {
        return (0, 0);
    };
    let done = models.ready.len() + models.failed;
    (done as u32, (done + models.waiting.len()) as u32)
}

pub fn request(mut models: ResMut<ItemModels>) {
    let pool = AsyncComputeTaskPool::get();
    for file in FILES {
        let task = pool.spawn(async move { prepare(file) });
        models.waiting.push((file, task));
    }
}

fn prepare(file: &str) -> Result<Prepared, String> {
    let mut data = load_glb(asset_gen::assets_dir().join(format!("models/{file}.glb")))?;
    let parts = data
        .nodes
        .iter_mut()
        .map(|node| {
            std::mem::take(&mut node.lods)
                .into_iter()
                .next()
                .into_iter()
                .flatten()
                .map(|primitive| prepare_part(&primitive.mesh, primitive.surface))
                .collect()
        })
        .collect();
    let slug = file.rsplit('/').next().unwrap_or(file);
    Ok((WeaponModel::from_data(slug, data), parts))
}

fn prepare_part(mesh: &MeshData, surface: Surface) -> PreparedPart {
    let radius = mesh
        .positions
        .iter()
        .map(|p| p.length())
        .fold(0.0, f32::max);
    let bounds = mesh
        .positions
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
    let (mut meshes, mut order) = (Vec::new(), Vec::new());
    let mut last: Option<MeshData> = None;
    for level in simplify::levels(mesh, LEVELS) {
        let same = last
            .as_ref()
            .is_some_and(|l| l.indices == level.indices && l.positions == level.positions);
        if !same {
            meshes.push(level.mesh(surface.kind));
        }
        order.push(meshes.len() - 1);
        last = Some(level);
    }
    PreparedPart {
        meshes,
        order,
        radius,
        bounds,
        surface,
    }
}

/// Takes over what the worker threads have finished.
pub fn collect(mut models: ResMut<ItemModels>, mut meshes: ResMut<Assets<Mesh>>) {
    if models.waiting.is_empty() {
        return;
    }
    for (file, mut task) in std::mem::take(&mut models.waiting) {
        let Some(result) = block_on(future::poll_once(&mut task)) else {
            models.waiting.push((file, task));
            continue;
        };
        match result {
            Ok(prepared) => {
                let model = finish(prepared, &mut meshes);
                models.ready.insert(file, Arc::new(model));
            }
            Err(error) => {
                error!("item model {file}: {error}");
                models.failed += 1;
            }
        }
    }
}

fn finish((model, parts): Prepared, meshes: &mut Assets<Mesh>) -> ItemModel {
    let parts = parts
        .into_iter()
        .map(|node| node.into_iter().map(|p| upload(p, meshes)).collect())
        .collect();
    ItemModel { model, parts }
}

/// The real model for tests that need no graphics card.
#[cfg(test)]
pub fn for_tests(file: &str) -> ItemModel {
    let prepared = prepare(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    finish(prepared, &mut Assets::default())
}

fn upload(part: PreparedPart, meshes: &mut Assets<Mesh>) -> ItemPart {
    let handles: Vec<_> = part.meshes.into_iter().map(|m| meshes.add(m)).collect();
    ItemPart {
        lods: part.order.iter().map(|i| handles[*i].clone()).collect(),
        radius: part.radius,
        bounds: part.bounds,
        surface: part.surface,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_models_have_the_nodes_this_module_looks_for() {
        for file in FILES {
            let (model, parts) = prepare(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert_eq!(model.data.nodes.len(), parts.len());
            let count = |name: &str| parts[model.data.find(name).unwrap()].len();
            match file {
                "pickups/pad" => {
                    for n in 0..super::super::pickups::SEGMENTS {
                        assert_eq!(count(&format!("Ring_{n}")), 1, "segment {n}");
                    }
                }
                "weapons/sentry_trailer" => {
                    assert_eq!(count("Glow_0"), 1);
                    assert!(model.data.find("Ground").is_some());
                }
                _ => assert!(count("Body") > 1, "{file}"),
            }
            for part in parts.iter().flatten() {
                assert_eq!(part.order.len(), LEVELS);
                assert!(part.radius > 0.0 && part.radius < 6.0);
            }
        }
    }
}
