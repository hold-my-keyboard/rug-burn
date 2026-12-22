//! Loads the `.glb` models built by the Blender scripts in `tools/blender`.
//!
//! Only geometry, names and the node tree are read. Material slots are matched to [`SurfaceKind`]
//! by name; see `docs/ART.md` for the naming rules.

use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::path::Path;

/// A flat face decides how it is lit where it makes up this share of what meets at a vertex.
const FLAT_SHARE: f32 = 0.8;
/// Triangles that lean this little against each other are one face, and a normal that leans this little
/// is right already. The cosine of one degree.
const SAME_WAY: f32 = 0.99985;
/// A normal that leans more than this, 45 degrees, means something else. A cosine as well.
const TOO_FAR: f32 = 0.707;

/// A model as a flat list of nodes, parents always before their children.
#[derive(Clone, Debug, Default)]
pub struct ModelData {
    pub nodes: Vec<ModelNode>,
    /// Collision shapes, relative to the model origin. Made from nodes called `Solid_<ground>` (convex
    /// hull) or `SolidMesh_<ground>` (exact triangles), for example `Solid_Rubber` or
    /// `SolidMesh_Fabric_top`. They are never drawn.
    pub solids: Vec<Solid>,
}

#[derive(Clone, Debug, Default)]
pub struct ModelNode {
    /// Name without the `_LODn` ending.
    pub name: String,
    pub parent: Option<usize>,
    /// Relative to the parent.
    pub transform: Transform,
    /// Level 0 is the most detailed. Empty for sockets (muzzles, mounts).
    pub lods: Vec<Vec<ModelPrimitive>>,
}

#[derive(Clone, Debug)]
pub struct ModelPrimitive {
    pub mesh: MeshData,
    pub surface: Surface,
}

impl ModelData {
    /// The model as an arena piece: every visible node plus the collision shapes.
    pub fn piece(&self, detail: Detail) -> Piece {
        let mut piece = Piece {
            solids: self.solids.clone(),
            ..default()
        };
        if detail.visuals() {
            for (index, node) in self.nodes.iter().enumerate() {
                for primitive in node.lods.first().into_iter().flatten() {
                    piece.add_part(
                        "model",
                        primitive.mesh.clone(),
                        primitive.surface,
                        self.global(index),
                    );
                }
            }
        }
        piece
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    /// Transform of a node relative to the model origin.
    pub fn global(&self, index: usize) -> Transform {
        let node = &self.nodes[index];
        node.parent
            .map_or(node.transform, |p| self.global(p) * node.transform)
    }

    /// Bounds of the most detailed level of the whole model.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut all: Option<(Vec3, Vec3)> = None;
        for (index, node) in self.nodes.iter().enumerate() {
            let global = self.global(index);
            for primitive in node.lods.first().into_iter().flatten() {
                for p in &primitive.mesh.positions {
                    let p = global.transform_point(*p);
                    let (lo, hi) = all.unwrap_or((p, p));
                    all = Some((lo.min(p), hi.max(p)));
                }
            }
        }
        all
    }

    pub fn triangle_count(&self, lod: usize) -> usize {
        self.nodes
            .iter()
            .filter_map(|n| n.lods.get(lod.min(n.lods.len().saturating_sub(1))))
            .flatten()
            .map(|p| p.mesh.triangle_count())
            .sum()
    }
}

/// `ColorPlastic#ff8800.001` -> orange plastic.
pub fn surface_from_slot(name: &str) -> Option<Surface> {
    let stem = name.split('.').next().unwrap_or(name);
    let (kind, color) = stem
        .split_once('#')
        .map_or((stem, None), |(k, c)| (k, Some(c)));
    let kind = SurfaceKind::from_slot_name(kind)?;
    let color = color
        .and_then(|c| u32::from_str_radix(c, 16).ok())
        .map(|c| {
            let [_, r, g, b] = c.to_be_bytes();
            [r, g, b]
        });
    Some(color.map_or(Surface::new(kind), |c| Surface::tinted(kind, c)))
}

/// Splits `Body_LOD2` into `Body` and 2.
fn split_lod(name: &str) -> (&str, usize) {
    match name.rsplit_once("_LOD") {
        Some((stem, digits)) => match digits.split('.').next().unwrap_or("").parse() {
            Ok(level) => (stem, level),
            Err(_) => (name, 0),
        },
        None => (name, 0),
    }
}

/// `SolidMesh_Fabric_top` -> exact triangles, fabric. `None` for nodes that are not solids.
fn solid_name(name: &str) -> Option<(bool, GroundSurface)> {
    let (exact, rest) = match name.strip_prefix("SolidMesh") {
        Some(rest) => (true, rest),
        None => (false, name.strip_prefix("Solid")?),
    };
    if !(rest.is_empty() || rest.starts_with(['_', '.'])) {
        return None;
    }
    let ground = rest
        .split(['_', '.'])
        .find_map(GroundSurface::from_name)
        .unwrap_or_default();
    Some((exact, ground))
}

pub fn load_glb(path: impl AsRef<Path>) -> Result<ModelData, String> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_glb(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn parse_glb(bytes: &[u8]) -> Result<ModelData, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = gltf
        .blob
        .as_deref()
        .ok_or("the file has no embedded buffer")?;
    let mut model = ModelData::default();
    let scene = gltf
        .default_scene()
        .or_else(|| gltf.scenes().next())
        .ok_or("no scene")?;
    for node in scene.nodes() {
        read_node(&node, None, blob, &mut model)?;
    }
    Ok(model)
}

fn read_node(
    node: &gltf::Node,
    parent: Option<usize>,
    blob: &[u8],
    model: &mut ModelData,
) -> Result<(), String> {
    let full_name = node.name().unwrap_or("Unnamed");
    let (name, level) = split_lod(full_name);
    let (translation, rotation, scale) = node.transform().decomposed();
    let transform = Transform {
        translation: translation.into(),
        rotation: Quat::from_array(rotation),
        scale: scale.into(),
    };

    if let Some((exact, ground)) = solid_name(full_name) {
        let to_model = parent.map_or(transform, |p| model.global(p) * transform);
        for primitive in node.mesh().iter().flat_map(|m| m.primitives()) {
            let reader = primitive.reader(|_| Some(blob));
            let positions: Vec<Vec3> = reader
                .read_positions()
                .ok_or_else(|| format!("`{full_name}` has no positions"))?
                .map(|p| to_model.transform_point(p.into()))
                .collect();
            let shape = if exact {
                let indices: Vec<u32> = reader.read_indices().map_or_else(
                    || (0..positions.len() as u32).collect(),
                    |i| i.into_u32().collect(),
                );
                let triangles = indices.as_chunks::<3>().0.to_vec();
                SolidShape::Mesh {
                    positions,
                    triangles,
                }
            } else {
                SolidShape::Hull { points: positions }
            };
            model.solids.push(Solid {
                shape,
                transform: Transform::IDENTITY,
                ground,
            });
        }
        return Ok(());
    }

    // Levels of one part are siblings called `Part_LOD0`, `Part_LOD1`, ...
    let existing = model
        .nodes
        .iter()
        .position(|n| n.name == name && n.parent == parent && full_name != name);
    let index = existing.unwrap_or_else(|| {
        model.nodes.push(ModelNode {
            name: name.to_owned(),
            parent,
            transform,
            lods: Vec::new(),
        });
        model.nodes.len() - 1
    });

    if let Some(mesh) = node.mesh() {
        let mut primitives = Vec::new();
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|_| Some(blob));
            let slot = primitive.material().name().unwrap_or("");
            let surface = surface_from_slot(slot)
                .ok_or_else(|| format!("`{full_name}`: unknown material slot `{slot}`"))?;
            let positions: Vec<Vec3> = reader
                .read_positions()
                .ok_or_else(|| format!("`{full_name}` has no positions"))?
                .map(Vec3::from)
                .collect();
            let normals: Vec<Vec3> = reader
                .read_normals()
                .ok_or_else(|| format!("`{full_name}` has no normals"))?
                .map(Vec3::from)
                .collect();
            let uvs = reader
                .read_tex_coords(0)
                .map(|uv| uv.into_f32().map(Vec2::from).collect())
                .unwrap_or_else(|| vec![Vec2::ZERO; positions.len()]);
            let indices = reader.read_indices().map_or_else(
                || (0..positions.len() as u32).collect(),
                |i| i.into_u32().collect(),
            );
            primitives.push(ModelPrimitive {
                mesh: MeshData {
                    positions,
                    normals,
                    uvs,
                    indices,
                },
                surface,
            });
        }
        flatten(&mut primitives);
        let lods = &mut model.nodes[index].lods;
        if lods.len() <= level {
            lods.resize(level + 1, Vec::new());
        }
        lods[level] = primitives;
    }
    for child in node.children() {
        read_node(&child, Some(index), blob, model)?;
    }
    Ok(())
}

/// What meets at one place with one normal.
#[derive(Clone, Copy, Default)]
struct Fan {
    /// Size and direction of the largest triangle.
    largest: f32,
    direction: Vec3,
    /// Size of all triangles, and of the face the largest one belongs to.
    total: f32,
    face: Vec3,
}

/// Lights flat faces flat. Smooth normals lean towards the bevels around a face. Then the long thin
/// triangles of a door shade like a washboard, and paint wears off between them as if on edges.
fn flatten(primitives: &mut [ModelPrimitive]) {
    let mut fans: Vec<Fan> = Vec::new();
    let mut known: HashMap<(IVec3, IVec3), usize> = HashMap::default();
    // The same place and normal is the same fan, on both sides of a seam between two materials too.
    let mut ids: Vec<Vec<usize>> = Vec::new();
    for ModelPrimitive { mesh, .. } in primitives.iter() {
        let vertices = mesh.positions.iter().zip(&mesh.normals);
        let fan = vertices.map(|(at, normal)| {
            let key = (
                (*at * 2.0e4).round().as_ivec3(),
                (*normal * 250.0).round().as_ivec3(),
            );
            *known.entry(key).or_insert_with(|| {
                fans.push(Fan::default());
                fans.len() - 1
            })
        });
        ids.push(fan.collect());
    }
    // Calls back with every corner of every triangle: its fan, and direction and size of the triangle.
    let corners = |visit: &mut dyn FnMut(usize, Vec3)| {
        for (ModelPrimitive { mesh, .. }, ids) in primitives.iter().zip(&ids) {
            for corner in mesh.indices.as_chunks::<3>().0 {
                let known = corner.map(|i| ids.get(i as usize).copied());
                let [Some(first), Some(second), Some(third)] = known else {
                    continue;
                };
                let [a, b, c] = corner.map(|i| mesh.positions[i as usize]);
                let area = (b - a).cross(c - a);
                for fan in [first, second, third] {
                    visit(fan, area);
                }
            }
        }
    };
    corners(&mut |fan: usize, area: Vec3| {
        let (fan, size) = (&mut fans[fan], area.length());
        fan.total += size;
        if size > fan.largest {
            (fan.largest, fan.direction) = (size, area / size);
        }
    });
    corners(&mut |fan: usize, area: Vec3| {
        let fan = &mut fans[fan];
        if area.dot(fan.direction) > SAME_WAY * area.length() {
            fan.face += area;
        }
    });
    for (primitive, ids) in primitives.iter_mut().zip(&ids) {
        for (normal, fan) in primitive.mesh.normals.iter_mut().zip(ids) {
            let fan = &fans[*fan];
            let face = fan.face.normalize_or_zero();
            let lean = face.dot(*normal);
            if fan.face.length() > FLAT_SHARE * fan.total && lean > TOO_FAR && lean < SAME_WAY {
                *normal = face;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip one unit long with this profile, `x` to the right and `y` up, smooth across it.
    fn strip(profile: &[Vec2]) -> ModelPrimitive {
        let mut mesh = MeshData::default();
        let up: Vec<Vec2> = profile
            .windows(2)
            .map(|w| (w[1] - w[0]).normalize().perp())
            .collect();
        for (i, p) in profile.iter().enumerate() {
            let sides = [i.checked_sub(1), Some(i)].into_iter().flatten();
            let normal: Vec2 = sides.filter_map(|s| up.get(s)).sum();
            for z in [0.0, 1.0] {
                mesh.vertex(p.extend(z), normal.normalize().extend(0.0), Vec2::ZERO);
            }
        }
        for a in (0..up.len() as u32).map(|i| i * 2) {
            mesh.triangle(a, a + 1, a + 3);
            mesh.triangle(a, a + 3, a + 2);
        }
        ModelPrimitive {
            mesh,
            surface: SurfaceKind::BodyPaint.into(),
        }
    }

    #[test]
    fn a_flat_face_is_lit_flat_and_a_round_one_stays_round() {
        let bevelled = [[-0.55, -0.05], [-0.5, 0.0], [0.5, 0.0], [0.55, -0.05]];
        let mut panel = [strip(&bevelled.map(Vec2::from_array))];
        let before = panel[0].mesh.normals.clone();
        assert!(before[2].x < -0.3, "smooth normals lean towards the bevel");
        flatten(&mut panel);
        let after = &panel[0].mesh.normals;
        assert!(after[2..6].iter().all(|n| n.distance(Vec3::Y) < 1e-5));
        assert_eq!((after[0], after[7]), (before[0], before[7]));

        let half_pipe: Vec<Vec2> = (0..=8)
            .map(|i| Vec2::from_angle(std::f32::consts::PI * (1.0 - i as f32 / 8.0)))
            .collect();
        let mut round = [strip(&half_pipe)];
        let before = round[0].mesh.normals.clone();
        flatten(&mut round);
        assert_eq!(round[0].mesh.normals, before);
    }

    #[test]
    fn slot_and_level_names() {
        assert_eq!(split_lod("Body_LOD2"), ("Body", 2));
        assert_eq!(split_lod("Body_LOD1.001"), ("Body", 1));
        assert_eq!(split_lod("Muzzle"), ("Muzzle", 0));
        let orange = surface_from_slot("ColorPlastic#ff8800.002").unwrap();
        assert_eq!(
            orange,
            Surface::tinted(SurfaceKind::ColorPlastic, [255, 136, 0])
        );
        assert!(surface_from_slot("Material.001").is_none());
        assert_eq!(
            solid_name("SolidMesh_Fabric_top"),
            Some((true, GroundSurface::Fabric))
        );
        assert_eq!(
            solid_name("Solid_Rubber.003"),
            Some((false, GroundSurface::Rubber))
        );
        assert_eq!(solid_name("SolidState"), None);
    }
}
