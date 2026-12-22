//! The models of all projectiles, loaded once on worker threads.

use asset_gen::prelude::*;
use asset_gen::simplify;
use asset_gen::weapons::WeaponModel;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::futures_lite::future;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};
use core_sim::prelude::ProjectileKind;
use render_rt::prelude::*;

/// Levels of detail per mesh.
const LEVELS: usize = 4;

const KINDS: [ProjectileKind; 6] = [
    ProjectileKind::Shell,
    ProjectileKind::Saw,
    ProjectileKind::Missile,
    ProjectileKind::Mine,
    ProjectileKind::GlueGlob,
    ProjectileKind::OilGlob,
];

/// Everything of one material in one node.
pub struct ShotMesh {
    pub surface: Surface,
    lods: Vec<Handle<Mesh>>,
    radius: f32,
}

impl ShotMesh {
    pub fn visual(&self, surface: &SurfaceHandle) -> impl Bundle + use<> {
        visual_lods(self.lods.clone(), self.radius, surface)
    }
}

pub struct ShotModel {
    /// Node tree and what the nodes do. Its meshes are in `parts`.
    pub nodes: WeaponModel,
    /// The meshes of every node.
    pub parts: Vec<Vec<ShotMesh>>,
}

/// Mesh of one material as the worker leaves it. `None` is a level equal to the one before it.
struct Prepared {
    surface: Surface,
    levels: Vec<Option<Mesh>>,
    radius: f32,
}

type PreparedModel = (WeaponModel, Vec<Vec<Prepared>>);

#[derive(Resource, Default)]
pub struct ShotModels {
    ready: HashMap<ProjectileKind, ShotModel>,
    loading: Vec<(ProjectileKind, Task<PreparedModel>)>,
}

impl ShotModels {
    /// `None` while it is loading.
    pub fn get(&self, kind: ProjectileKind) -> Option<&ShotModel> {
        self.ready.get(&kind)
    }

    pub fn all(&self) -> impl Iterator<Item = &ShotModel> {
        KINDS.iter().filter_map(|kind| self.ready.get(kind))
    }

    /// Models that are loaded, and how many there are. For the loading screen.
    pub fn progress(&self) -> (usize, usize) {
        (self.ready.len(), KINDS.len())
    }
}

pub fn request(mut models: ResMut<ShotModels>) {
    let pool = AsyncComputeTaskPool::get();
    models.loading = KINDS
        .into_iter()
        .map(|kind| (kind, pool.spawn(async move { prepare(kind) })))
        .collect();
}

pub fn collect(mut models: ResMut<ShotModels>, mut meshes: ResMut<Assets<Mesh>>) {
    if models.loading.is_empty() {
        return;
    }
    for (kind, mut task) in std::mem::take(&mut models.loading) {
        match block_on(future::poll_once(&mut task)) {
            Some((nodes, prepared)) => {
                let parts = prepared
                    .into_iter()
                    .map(|node| node.into_iter().map(|p| upload(p, &mut meshes)).collect())
                    .collect();
                models.ready.insert(kind, ShotModel { nodes, parts });
            }
            None => models.loading.push((kind, task)),
        }
    }
}

fn prepare(kind: ProjectileKind) -> PreparedModel {
    let mut model = WeaponModel::projectile(kind).unwrap_or_else(|error| {
        error!("{error}: drawing a plain ball instead");
        WeaponModel::from_data("ball", ball())
    });
    simplify::complete_model(&mut model.data, LEVELS);
    let parts = model
        .data
        .nodes
        .iter_mut()
        .map(|node| by_material(&std::mem::take(&mut node.lods)))
        .collect();
    (model, parts)
}

/// Stands in for a model that is missing or broken.
fn ball() -> ModelData {
    let mesh = rounded_box(Vec3::splat(0.45), 0.44, 5);
    let surface = Surface::tinted(SurfaceKind::ColorPlastic, [230, 60, 30]);
    ModelData {
        nodes: vec![ModelNode {
            name: "Body".into(),
            lods: vec![vec![ModelPrimitive { mesh, surface }]],
            ..default()
        }],
        ..default()
    }
}

/// One entry per material, each with all levels. A material that is gone at a coarse level keeps the
/// mesh of the level before.
fn by_material(levels: &[Vec<ModelPrimitive>]) -> Vec<Prepared> {
    let mut surfaces: Vec<Surface> = Vec::new();
    for part in levels.iter().flatten() {
        if !surfaces.contains(&part.surface) {
            surfaces.push(part.surface);
        }
    }
    surfaces
        .into_iter()
        .map(|surface| {
            let mut radius = 0.0f32;
            let meshes = levels
                .iter()
                .map(|level| {
                    let mut whole = MeshData::default();
                    for part in level.iter().filter(|p| p.surface == surface) {
                        whole.append(&part.mesh, Transform::IDENTITY);
                    }
                    let reach = whole.positions.iter().map(|p| p.length());
                    radius = reach.fold(radius, f32::max);
                    (!whole.is_empty()).then(|| whole.mesh(surface.kind))
                })
                .collect();
            Prepared {
                surface,
                levels: meshes,
                radius,
            }
        })
        .collect()
}

fn upload(prepared: Prepared, meshes: &mut Assets<Mesh>) -> ShotMesh {
    let mut lods: Vec<Handle<Mesh>> = Vec::with_capacity(prepared.levels.len());
    for level in prepared.levels {
        match (level, lods.last()) {
            (Some(mesh), _) => lods.push(meshes.add(mesh)),
            (None, Some(last)) => lods.push(last.clone()),
            (None, None) => {}
        }
    }
    ShotMesh {
        surface: prepared.surface,
        lods,
        radius: prepared.radius,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_something_to_draw() {
        let mut meshes = Assets::<Mesh>::default();
        for kind in KINDS {
            let (nodes, parts) = prepare(kind);
            assert_eq!(nodes.data.nodes.len(), parts.len());
            let drawn: Vec<_> = parts
                .into_iter()
                .flatten()
                .map(|p| upload(p, &mut meshes))
                .collect();
            assert!(!drawn.is_empty(), "{kind:?}");
            for mesh in drawn {
                assert!(
                    !mesh.lods.is_empty() && mesh.lods.len() <= LEVELS,
                    "{kind:?}"
                );
                assert!(mesh.radius > 0.0 && mesh.radius < 3.0, "{kind:?}");
            }
        }
    }

    #[test]
    fn a_material_missing_far_away_keeps_its_last_mesh() {
        let part = |kind: SurfaceKind| ModelPrimitive {
            mesh: rounded_box(Vec3::ONE, 0.1, 1),
            surface: kind.into(),
        };
        let levels = [
            vec![part(SurfaceKind::Brass), part(SurfaceKind::Chrome)],
            vec![part(SurfaceKind::Brass)],
        ];
        let mut meshes = Assets::<Mesh>::default();
        let drawn: Vec<_> = by_material(&levels)
            .into_iter()
            .map(|p| upload(p, &mut meshes))
            .collect();
        assert_eq!(drawn.len(), 2);
        assert_ne!(drawn[0].lods[0], drawn[0].lods[1]);
        assert_eq!(drawn[1].surface.kind, SurfaceKind::Chrome);
        assert_eq!(drawn[1].lods[0], drawn[1].lods[1]);
    }
}
