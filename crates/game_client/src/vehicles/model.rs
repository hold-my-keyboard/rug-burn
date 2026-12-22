//! A vehicle, weapon or wheel model as the game uses it: nodes that know their job, and meshes that
//! are ready for the graphics card.
//!
//! Loading is split in two so that it can run off the main thread: [`LoadedModel`] is plain CPU data
//! (made on a worker by [`LoadedModel::from_data`]), [`ModelAsset`] is the same with `Handle<Mesh>`s
//! (made on the main thread by [`LoadedModel::finish`], which only moves the finished meshes).

pub use super::role::{Lamp, Role, Station};

use super::dents::DentField;
use asset_gen::surface::{Surface, SurfaceKind};
use asset_gen::weapons::WeaponModel;
use asset_gen::wheels::RunningGear;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// All the triangles of one node that share a material, at every level of detail.
#[derive(Clone, Debug)]
pub struct MeshGroup {
    pub surface: Surface,
    /// The forms it can take, each with its levels of detail, finest first. The first is how it was
    /// built. For panels the second is the crumpled one, for belts each is moved on a little.
    pub shapes: Vec<Vec<Handle<Mesh>>>,
    /// Half the size of the mesh: how fast it may lose detail with distance.
    pub radius: f32,
    /// For lenses and hot metal: when it glows.
    pub lamp: Option<Lamp>,
    /// Where the vertices are relative to the node. Painted meshes are stored in body space, so that
    /// stripes and stickers can be laid out on the whole car.
    pub local: Transform,
}

#[derive(Clone, Debug)]
pub struct NodeAsset {
    pub name: String,
    pub parent: Option<usize>,
    pub role: Role,
    /// Relative to the parent.
    pub rest: Transform,
    /// Relative to the model origin.
    pub rest_global: Transform,
    /// Box around the finest meshes, in node space. Empty nodes have a zero box.
    pub bounds: (Vec3, Vec3),
    pub groups: Vec<MeshGroup>,
}

#[derive(Clone, Debug, Default)]
pub struct ModelAsset {
    pub nodes: Vec<NodeAsset>,
    /// Knows how the nodes of a weapon move. `None` for bodies and wheels.
    pub weapon: Option<WeaponModel>,
    /// Knows how wheels and tracks move. Its shapes are empty here, the meshes are in the nodes.
    pub gear: Option<RunningGear>,
    /// Made from boxes because the file was missing or broken.
    pub fallback: bool,
    /// How the body crumples.
    pub dents: Option<DentField>,
    /// How the turret of a tank crumples, in its own axes.
    pub turret_dents: Option<DentField>,
    pub triangles: usize,
}

impl ModelAsset {
    pub fn with_role(&self, role: Role) -> Option<usize> {
        self.nodes.iter().position(|n| n.role == role)
    }

    /// How far this place on the car moves when the body crumples. What stands there moves along.
    pub fn sink(&self, at: Vec3) -> Vec3 {
        self.dents.as_ref().map_or(Vec3::ZERO, |d| d.sink(at))
    }

    /// The same for a place on the turret of a tank, relative to its pivot.
    pub fn sink_on_turret(&self, at: Vec3) -> Vec3 {
        let dents = self.turret_dents.as_ref();
        dents.map_or(Vec3::ZERO, |d| d.sink(at))
    }

    /// Whether node `index` is `above` or hangs somewhere below it.
    pub fn is_under(&self, mut index: usize, above: usize) -> bool {
        loop {
            if index == above {
                return true;
            }
            match self.nodes[index].parent {
                Some(parent) => index = parent,
                None => return false,
            }
        }
    }

    /// Whether node `index` shows on a wheel whose tyre is popped or whole.
    pub fn gear_shows(&self, index: usize, popped: bool) -> bool {
        let (Role::Gear(part), Some(gear)) = (self.nodes[index].role, &self.gear) else {
            return true;
        };
        gear.parts
            .get(usize::from(part))
            .is_none_or(|p| p.shows(popped))
    }
}

/// [`ModelAsset`] before the meshes are in the asset store. Everything in it is plain data, so it
/// can be built on any thread.
#[derive(Debug, Default)]
pub struct LoadedModel {
    pub nodes: Vec<LoadedNode>,
    pub weapon: Option<WeaponModel>,
    pub gear: Option<RunningGear>,
    pub fallback: bool,
    /// How the body crumples.
    pub dents: Option<DentField>,
    /// How the turret of a tank crumples, in its own axes.
    pub turret_dents: Option<DentField>,
}

#[derive(Debug)]
pub struct LoadedNode {
    pub name: String,
    pub parent: Option<usize>,
    pub role: Role,
    pub rest: Transform,
    pub rest_global: Transform,
    pub bounds: (Vec3, Vec3),
    pub groups: Vec<LoadedGroup>,
}

/// One mesh per level, finest first. `None` is a level identical to the one before it, which then
/// shares its asset.
pub type Levels = Vec<Option<Mesh>>;

#[derive(Debug)]
pub struct LoadedGroup {
    pub surface: Surface,
    pub shapes: Vec<LoadedShape>,
    pub lamp: Option<Lamp>,
    pub radius: f32,
    pub local: Transform,
}

#[derive(Debug)]
pub struct LoadedShape {
    /// Shapes with the same key are the same everywhere, on every wheel and every car.
    pub key: Option<String>,
    pub levels: Levels,
}

/// Meshes that several models use, by the key of their shape.
pub type SharedShapes = HashMap<String, Vec<Handle<Mesh>>>;

impl LoadedModel {
    /// Triangles of the finest level of everything.
    pub fn triangles(&self) -> usize {
        self.nodes
            .iter()
            .flat_map(|n| &n.groups)
            .filter_map(|g| g.shapes.first()?.levels.first()?.as_ref())
            .map(|m| m.indices().map_or(0, |i| i.len() / 3))
            .sum()
    }

    /// Moves the meshes into the asset store. Cheap: no copying of triangles.
    pub fn finish(self, meshes: &mut Assets<Mesh>, shared: &mut SharedShapes) -> ModelAsset {
        let triangles = self.triangles();
        let mut store = |shape: LoadedShape| {
            if let Some(known) = shape.key.as_ref().and_then(|key| shared.get(key)) {
                return known.clone();
            }
            let mut handles: Vec<Handle<Mesh>> = Vec::with_capacity(shape.levels.len());
            for level in shape.levels {
                match (level, handles.last()) {
                    (Some(mesh), _) => handles.push(meshes.add(mesh)),
                    (None, Some(last)) => handles.push(last.clone()),
                    (None, None) => {}
                }
            }
            if let Some(key) = shape.key {
                shared.insert(key, handles.clone());
            }
            handles
        };
        let nodes = self
            .nodes
            .into_iter()
            .map(|n| NodeAsset {
                name: n.name,
                parent: n.parent,
                role: n.role,
                rest: n.rest,
                rest_global: n.rest_global,
                bounds: n.bounds,
                groups: n
                    .groups
                    .into_iter()
                    .map(|g| MeshGroup {
                        surface: g.surface,
                        shapes: g.shapes.into_iter().map(&mut store).collect(),
                        lamp: g.lamp,
                        radius: g.radius,
                        local: g.local,
                    })
                    .collect(),
            })
            .collect();
        ModelAsset {
            nodes,
            weapon: self.weapon,
            gear: self.gear,
            fallback: self.fallback,
            dents: self.dents,
            turret_dents: self.turret_dents,
            triangles,
        }
    }
}

pub fn is_paint(kind: SurfaceKind) -> bool {
    matches!(kind, SurfaceKind::BodyPaint | SurfaceKind::TrimPaint)
}
