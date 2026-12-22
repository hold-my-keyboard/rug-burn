//! Turns the raw data of a model file into a [`LoadedModel`], on a worker thread: fewer nodes, one
//! mesh per material and level, paint in body space, and a crumpled version of every panel.

use super::dents::DentField;
use super::model::{Levels, LoadedGroup, LoadedModel, LoadedNode, LoadedShape, is_paint};
use super::role::{Lamp, Role, skeleton, vehicle_roles, weapon_roles};
use asset_gen::mesh::MeshData;
use asset_gen::model::{ModelData, ModelNode, ModelPrimitive};
use asset_gen::surface::{Surface, SurfaceKind};
use asset_gen::weapons::WeaponModel;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::borrow::Cow;

/// Materials with fewer triangles than this in one node keep a single mesh: simpler versions would
/// cost more memory and bookkeeping than they save.
const LOD_WORTH_IT: usize = 260;

/// What a model file is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelKind {
    /// Painted meshes are stored in body space, so that stripes and stickers can be laid out on the
    /// whole car. Everything that can be hit gets a crumpled version.
    Body,
    /// A model of `assets/models/weapons` with this file stem.
    Weapon(&'static str),
}

impl ModelKind {
    fn roles(self, data: &ModelData) -> Vec<Role> {
        match self {
            Self::Weapon(slug) => weapon_roles(slug, data),
            Self::Body => vehicle_roles(data),
        }
    }
}

impl LoadedModel {
    pub fn from_data(mut data: ModelData, fallback: bool, kind: ModelKind) -> Self {
        merge_plain_nodes(&mut data, kind);
        let roles = kind.roles(&data);
        align_struts(&mut data, &roles);
        let globals: Vec<Transform> = (0..data.nodes.len()).map(|i| data.global(i)).collect();
        let field =
            |node: &ModelNode| DentField::new(&node.name, bounds_of(node).unwrap_or_default());
        let mut body: Option<DentField> = None;
        let mut turret: Option<DentField> = None;
        let nodes = data
            .nodes
            .iter()
            .zip(&globals)
            .zip(roles)
            .map(|((node, global), role)| {
                let bounds = bounds_of(node).unwrap_or_default();
                let dents = (kind == ModelKind::Body && crumples(role)).then(|| field(node));
                match role {
                    Role::Body => body.clone_from(&dents),
                    Role::Turret => turret.clone_from(&dents),
                    _ => {}
                }
                LoadedNode {
                    name: node.name.clone(),
                    parent: node.parent,
                    role,
                    rest: node.transform,
                    rest_global: *global,
                    bounds,
                    groups: groups_of(node, role, global, kind == ModelKind::Body, dents.as_ref()),
                }
            })
            .collect();
        let weapon = match kind {
            ModelKind::Weapon(slug) => Some(WeaponModel::from_data(slug, skeleton(&data))),
            ModelKind::Body => None,
        };
        Self {
            nodes,
            weapon,
            gear: None,
            fallback,
            dents: body,
            turret_dents: turret,
        }
    }
}

/// The body and what can come off it crumple. Mechanical parts do not.
fn crumples(role: Role) -> bool {
    matches!(role, Role::Body | Role::Part(_) | Role::Turret)
}

/// Nodes without a job become part of the node they hang on: fewer entities, same picture.
fn merge_plain_nodes(data: &mut ModelData, kind: ModelKind) {
    let mut roles = kind.roles(data);
    for index in (0..data.nodes.len()).rev() {
        if roles[index] != Role::Plain {
            continue;
        }
        let at = data.nodes[index].transform;
        let (target, relative) = match (data.nodes[index].parent, data.find("Body")) {
            (Some(parent), _) => (parent, at),
            // A loose node of a vehicle rides on the body.
            (None, Some(body)) => {
                let to_body = data.global(body).to_matrix().inverse();
                (body, Transform::from_matrix(to_body * at.to_matrix()))
            }
            (None, None) => continue,
        };
        // The children of a merged node hang on the new owner.
        for child in &mut data.nodes {
            if child.parent == Some(index) {
                child.parent = Some(target);
                child.transform = relative * child.transform;
            }
        }
        let lods = std::mem::take(&mut data.nodes[index].lods);
        merge_levels(&mut data.nodes[target].lods, lods, relative);
        data.nodes.remove(index);
        roles.remove(index);
        for node in &mut data.nodes {
            node.parent = node.parent.map(|p| if p > index { p - 1 } else { p });
        }
    }
    order_parents_first(data);
}

/// Turns every strut node so that its far end lies straight down in its own axes, without moving
/// anything. Then one scale factor along Y stretches it, however it was modelled.
fn align_struts(data: &mut ModelData, roles: &[Role]) {
    for index in 0..data.nodes.len() {
        if !roles[index].is_strut() {
            continue;
        }
        let end = (0..data.nodes.len())
            .find(|i| data.nodes[*i].parent == Some(index) && roles[*i] == Role::End);
        let Some(tip) = end.and_then(|i| data.nodes[i].transform.translation.try_normalize())
        else {
            continue;
        };
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, tip);
        let back = Transform::from_rotation(turn.inverse());
        data.nodes[index].transform.rotation *= turn;
        for primitive in data.nodes[index].lods.iter_mut().flatten() {
            primitive.mesh = primitive.mesh.transformed(back);
        }
        for child in &mut data.nodes {
            if child.parent == Some(index) {
                child.transform = back * child.transform;
            }
        }
    }
}

/// Adds the levels of one node to another. A node with fewer levels repeats its last one.
fn merge_levels(
    into: &mut Vec<Vec<ModelPrimitive>>,
    from: Vec<Vec<ModelPrimitive>>,
    at: Transform,
) {
    if from.is_empty() {
        return;
    }
    let count = into.len().max(from.len());
    let last = into.last().cloned().unwrap_or_default();
    into.resize(count, last);
    for (level, target) in into.iter_mut().enumerate() {
        for primitive in &from[level.min(from.len() - 1)] {
            target.push(ModelPrimitive {
                mesh: primitive.mesh.transformed(at),
                surface: primitive.surface,
            });
        }
    }
}

/// Merging can leave a child in front of its new parent. Everything else relies on the order.
fn order_parents_first(data: &mut ModelData) {
    let count = data.nodes.len();
    let mut order: Vec<usize> = Vec::with_capacity(count);
    let mut placed = vec![false; count];
    while order.len() < count {
        let before = order.len();
        for index in 0..count {
            let ready = data.nodes[index].parent.is_none_or(|p| placed[p]);
            if !placed[index] && ready {
                placed[index] = true;
                order.push(index);
            }
        }
        if order.len() == before {
            // A cycle cannot come out of a glTF tree; drop what is left rather than hang.
            break;
        }
    }
    let mut new_index = vec![0; count];
    for (new, old) in order.iter().enumerate() {
        new_index[*old] = new;
    }
    let mut old: Vec<Option<ModelNode>> = data.nodes.drain(..).map(Some).collect();
    data.nodes = order
        .iter()
        .filter_map(|i| old[*i].take())
        .map(|mut node| {
            node.parent = node.parent.map(|p| new_index[p]);
            node
        })
        .collect();
}

fn bounds_of(node: &ModelNode) -> Option<(Vec3, Vec3)> {
    node.lods
        .first()?
        .iter()
        .filter_map(|p| p.mesh.bounds())
        .reduce(|(lo, hi), (l, h)| (lo.min(l), hi.max(h)))
}

/// Triangles with the same look and the same job become one mesh.
type Look = (Surface, Option<Lamp>);

/// Tells what each lens of a body is for. One mesh with white lenses at both ends of the car is cut
/// in two, because headlights and reversing lamps go on and off on their own.
fn sort_lenses<'a>(
    primitive: &'a ModelPrimitive,
    is_body: bool,
    role: Role,
    global: &Transform,
) -> Vec<(Look, Cow<'a, MeshData>)> {
    let surface = primitive.surface;
    if !is_body {
        return vec![((surface, None), Cow::Borrowed(&primitive.mesh))];
    }
    if surface.kind != SurfaceKind::HeadlightLens {
        let lamp = Lamp::of(surface.kind, role, Vec3::ZERO);
        return vec![((surface, lamp), Cow::Borrowed(&primitive.mesh))];
    }
    [Vec3::NEG_Z, Vec3::Z]
        .into_iter()
        .map(|end| -> (Look, Cow<'a, MeshData>) {
            let mesh: MeshData = triangles_where(&primitive.mesh, |at| {
                (global.transform_point(at).z > 0.0) == (end.z > 0.0)
            });
            (
                (surface, Lamp::of(surface.kind, role, end)),
                Cow::Owned(mesh),
            )
        })
        .filter(|(_, mesh)| !mesh.is_empty())
        .collect()
}

/// The triangles of a mesh whose middle passes a test.
fn triangles_where(mesh: &MeshData, keep: impl Fn(Vec3) -> bool) -> MeshData {
    let mut part = MeshData::default();
    let mut moved: HashMap<u32, u32> = HashMap::default();
    for corners in mesh.indices.as_chunks::<3>().0 {
        let middle = corners
            .iter()
            .map(|i| mesh.positions[*i as usize])
            .sum::<Vec3>()
            / 3.0;
        if !keep(middle) {
            continue;
        }
        for old in corners {
            let i = *old as usize;
            let new = *moved
                .entry(*old)
                .or_insert_with(|| part.vertex(mesh.positions[i], mesh.normals[i], mesh.uvs[i]));
            part.indices.push(new);
        }
    }
    part
}

/// One group per material, with one mesh per level of detail. A material that a coarser level has
/// dropped keeps the mesh of the level before it.
fn groups_of(
    node: &ModelNode,
    role: Role,
    global: &Transform,
    is_body: bool,
    dents: Option<&DentField>,
) -> Vec<LoadedGroup> {
    let sorted: Vec<Vec<(Look, Cow<MeshData>)>> = node
        .lods
        .iter()
        .map(|level| {
            let sort = |p| sort_lenses(p, is_body, role, global);
            level.iter().flat_map(sort).collect()
        })
        .collect();
    let mut looks: Vec<Look> = Vec::new();
    for (look, _) in sorted.iter().flatten() {
        if !looks.contains(look) {
            looks.push(*look);
        }
    }
    let mut groups = Vec::new();
    for look in looks {
        let (surface, lamp) = look;
        let mut levels: Vec<MeshData> = Vec::new();
        for level in &sorted {
            let mut merged = MeshData::default();
            for (_, mesh) in level.iter().filter(|(l, _)| *l == look) {
                merged.append(mesh, Transform::IDENTITY);
            }
            match levels.last() {
                _ if !merged.is_empty() => levels.push(merged),
                Some(previous) => levels.push(previous.clone()),
                None => {}
            }
        }
        let Some((lo, hi)) = levels.first().and_then(MeshData::bounds) else {
            continue;
        };
        let in_body_space = is_body && is_paint(surface.kind);
        let place = |mesh: &MeshData| {
            if in_body_space {
                mesh.transformed(*global)
            } else {
                mesh.clone()
            }
        };
        let dented = match dents {
            Some(field) => levels
                .iter()
                .enumerate()
                .map(|(level, mesh)| {
                    // A lamp moves with its panel, but keeps its triangles: each one is a light for the
                    // rays.
                    let coarse = surface.kind.is_emissive();
                    place(&field.apply(mesh, if coarse { usize::MAX } else { level }))
                })
                .collect(),
            None => Vec::new(),
        };
        let whole: Vec<MeshData> = levels.iter().map(place).collect();
        let shapes = [whole, dented]
            .iter()
            .filter(|levels| !levels.is_empty())
            .map(|levels| LoadedShape {
                key: None,
                levels: levels_of(levels, surface.kind),
            })
            .collect();
        groups.push(LoadedGroup {
            surface,
            lamp,
            radius: ((hi - lo).length() / 2.0).max(0.05),
            local: if in_body_space {
                Transform::from_matrix(global.to_matrix().inverse())
            } else {
                Transform::IDENTITY
            },
            shapes,
        });
    }
    groups
}

/// The meshes of the levels of one shape.
pub fn levels_of(levels: &[MeshData], kind: SurfaceKind) -> Levels {
    let same = |a: &MeshData, b: &MeshData| a.indices == b.indices && a.positions == b.positions;
    let simple = levels
        .first()
        .is_none_or(|m| m.triangle_count() < LOD_WORTH_IT);
    levels
        .iter()
        .take(if simple { 1 } else { levels.len() })
        .enumerate()
        .map(|(i, m)| (i == 0 || !same(m, &levels[i - 1])).then(|| m.mesh(kind)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_gen::mesh::rounded_box;

    fn block(half: f32, surface: Surface) -> ModelPrimitive {
        ModelPrimitive {
            mesh: rounded_box(Vec3::splat(half), half * 0.2, 6),
            surface,
        }
    }

    fn node(name: &str, parent: Option<usize>, at: Vec3, lods: Vec<ModelPrimitive>) -> ModelNode {
        ModelNode {
            name: name.into(),
            parent,
            transform: Transform::from_translation(at),
            lods: if lods.is_empty() { vec![] } else { vec![lods] },
        }
    }

    #[test]
    fn plain_nodes_melt_into_their_parent() {
        let chrome = Surface::new(SurfaceKind::Chrome);
        let mut data = ModelData {
            nodes: vec![
                node("Mirror", None, Vec3::X * 2.0, vec![block(0.1, chrome)]),
                node("Body", None, Vec3::ZERO, vec![block(1.0, chrome)]),
                node("Holder", Some(1), Vec3::Y, vec![]),
                node("Spin_Y_Fan", Some(2), Vec3::Y, vec![block(0.2, chrome)]),
            ],
            ..default()
        };
        merge_plain_nodes(&mut data, ModelKind::Body);
        let names: Vec<_> = data.nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Body", "Spin_Y_Fan"]);
        assert_eq!(
            data.nodes[0].lods[0].len(),
            2,
            "the mirror is part of the body"
        );
        let mirror = data.nodes[0].lods[0][1].mesh.bounds().unwrap();
        assert!((mirror.0.x - 1.9).abs() < 1e-3);
        assert_eq!(data.nodes[1].parent, Some(0));
        assert_eq!(data.global(1).translation, Vec3::Y * 2.0);
    }

    #[test]
    fn white_lenses_at_both_ends_become_headlights_and_reversing_lamps() {
        let lens = Surface::new(SurfaceKind::HeadlightLens);
        let mut both =
            rounded_box(Vec3::splat(0.1), 0.02, 2).transformed(Transform::from_xyz(0.0, 0.0, -3.0));
        both.append(
            &rounded_box(Vec3::splat(0.1), 0.02, 2),
            Transform::from_xyz(0.0, 0.0, 3.0),
        );
        let whole = both.triangle_count();
        let primitive = ModelPrimitive {
            mesh: both,
            surface: lens,
        };
        let sorted = sort_lenses(&primitive, true, Role::Body, &Transform::IDENTITY);
        let lamps: Vec<_> = sorted.iter().map(|((_, lamp), _)| *lamp).collect();
        assert_eq!(lamps, [Some(Lamp::Head), Some(Lamp::Reverse)]);
        for (_, mesh) in &sorted {
            assert_eq!(mesh.triangle_count(), whole / 2);
        }
        let front = sorted[0].1.bounds().unwrap();
        assert!(front.1.z < -2.8, "only the front one is in it: {front:?}");
    }

    #[test]
    fn slanted_struts_point_down_their_own_axis_and_stay_where_they_were() {
        let chrome = Surface::new(SurfaceKind::Chrome);
        let slant = Vec3::new(0.8, -1.2, 0.1);
        let mut data = ModelData {
            nodes: vec![
                node("Shock_FL", None, Vec3::Y * 2.0, vec![block(0.2, chrome)]),
                node("Shock_FL_End", Some(0), slant, vec![]),
            ],
            ..default()
        };
        let roles = vehicle_roles(&data);
        align_struts(&mut data, &roles);
        let tip = data.nodes[1].transform.translation;
        assert!(
            (tip - Vec3::NEG_Y * slant.length()).length() < 1e-4,
            "{tip}"
        );
        let end = data.global(1).translation;
        assert!((end - (Vec3::Y * 2.0 + slant)).length() < 1e-4, "{end}");
        // The block itself has not moved either.
        let at = data.global(0);
        let mesh = &data.nodes[0].lods[0][0].mesh;
        let points = mesh.positions.iter().map(|p| at.transform_point(*p));
        let corner = points.fold(Vec3::MIN, Vec3::max);
        assert!(
            (corner - Vec3::new(0.2, 2.2, 0.2)).length() < 1e-3,
            "{corner}"
        );
    }

    #[test]
    fn painted_meshes_are_stored_in_body_space() {
        let paint = Surface::new(SurfaceKind::BodyPaint);
        let chrome = Surface::new(SurfaceKind::Chrome);
        let hood_at = Vec3::new(0.0, 1.5, -2.0);
        let data = ModelData {
            nodes: vec![node(
                "Part_Hood",
                None,
                hood_at,
                vec![block(0.5, paint), block(0.2, chrome)],
            )],
            ..default()
        };
        let mut meshes = Assets::<Mesh>::default();
        let model = LoadedModel::from_data(data, false, ModelKind::Body)
            .finish(&mut meshes, &mut default());
        let [painted, plain] = &model.nodes[0].groups[..] else {
            panic!("two materials, two groups");
        };
        assert_eq!(plain.local, Transform::IDENTITY);
        // Drawn below the node, a painted vertex ends up exactly where it was modelled.
        assert!((painted.local.translation + hood_at).length() < 1e-5);
        let top = |handle: &Handle<Mesh>| {
            let mesh = meshes.get(handle).unwrap();
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            p.iter().map(|p| p[1]).fold(f32::MIN, f32::max)
        };
        assert!((top(&painted.shapes[0][0]) - 2.0).abs() < 1e-3);
        assert!((top(&plain.shapes[0][0]) - 0.2).abs() < 1e-3);
        assert_eq!(painted.shapes.len(), 2, "whole and crumpled");
    }

    #[test]
    fn a_lamp_sinks_in_with_its_panel_and_gets_no_new_triangles() {
        let lens = block(1.0, Surface::new(SurfaceKind::HeadlightLens));
        let body = node("Body", None, Vec3::ZERO, vec![lens]);
        let field = DentField::new("Body", bounds_of(&body).unwrap());
        let groups = groups_of(&body, Role::Body, &Transform::IDENTITY, true, Some(&field));
        assert!(!groups.is_empty());
        for group in &groups {
            let points = |shape: usize| {
                let mesh = group.shapes[shape].levels[0].as_ref().unwrap();
                match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
                    Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) => p.clone(),
                    _ => panic!("positions"),
                }
            };
            let (whole, dented) = (points(0), points(1));
            assert_eq!(whole.len(), dented.len());
            assert!(whole != dented, "the lamp hangs in the air");
        }
    }

    #[test]
    fn levels_of_one_material_are_merged_and_missing_ones_carried_on() {
        let paint = Surface::new(SurfaceKind::BodyPaint);
        let chrome = Surface::new(SurfaceKind::Chrome);
        let body = ModelNode {
            name: "Body".into(),
            lods: vec![
                vec![block(1.0, paint), block(0.5, paint), block(3.0, chrome)],
                vec![block(1.0, paint)],
            ],
            ..default()
        };
        let groups = groups_of(&body, Role::Body, &Transform::IDENTITY, false, None);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].surface, paint);
        let levels = |group: usize| &groups[group].shapes[0].levels;
        assert!(levels(0).iter().all(Option::is_some));
        assert_eq!(levels(1).len(), 2);
        assert!(levels(1)[1].is_none(), "chrome shares its only mesh");
    }
}
