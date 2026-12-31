//! The top view of a car, cut into its parts, as drawings for the damage display.
//!
//! The model is looked at from straight above: a small height buffer keeps which part is on top in
//! every cell. Each part then becomes a distance field, so it can be drawn at any size with a rim.
//! Without a model the boxes of the shell table do the same job.

use super::super::ink::Tile;
use asset_gen::model::{ModelData, load_glb};
use asset_gen::surface::SurfaceKind;
use bevy::prelude::*;
use core_sim::combat::part_at;
use core_sim::prelude::*;

/// Cells of the height buffer per unit, and per texel of the drawing.
const FINE: f32 = 64.0;
const STEP: usize = 4;
/// Resolution of the drawings.
pub const TEXELS_PER_UNIT: f32 = FINE / STEP as f32;
/// Margin around every drawing, in texels.
const SPREAD: usize = 12;
/// How far parts are pulled back from each other, in texels, so that a dark line stays between them.
const GAP: f32 = 0.9;
/// Level of detail that is good enough for a view from this far away.
const LEVEL: usize = 1;

/// What a drawing shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Everything together, for the dark base below the parts.
    Whole,
    /// What cannot come off.
    Frame,
    Part(PartId),
    Glass,
    /// Turns with the gun. Drawn around its own pivot.
    Turret,
}

const NOTHING: u8 = 0;
const FRAME: u8 = 1;
const GLASS: u8 = 2;
const FIRST_PART: u8 = 3;

#[derive(Debug)]
pub struct Outline {
    pub layer: Layer,
    pub tile: Tile,
    /// Middle of the drawing in the car's own space: X to the right, Z to the back.
    pub middle: Vec2,
}

/// The car from above: the highest thing in every cell.
struct TopView {
    width: usize,
    depth: usize,
    /// Position of the first cell.
    corner: Vec2,
    height: Vec<f32>,
    owner: Vec<u8>,
}

impl TopView {
    fn new(low: Vec2, high: Vec2) -> Self {
        let size = ((high - low) * FINE).ceil().max(Vec2::ONE);
        let (width, depth) = (size.x as usize, size.y as usize);
        Self {
            width,
            depth,
            corner: low,
            height: vec![f32::NEG_INFINITY; width * depth],
            owner: vec![NOTHING; width * depth],
        }
    }

    /// Calls `cover` for all cells of a rectangle with the position of their middle.
    fn cells(&self, low: Vec2, high: Vec2) -> impl Iterator<Item = (usize, Vec2)> + use<> {
        let to_cell = |p: Vec2| ((p - self.corner) * FINE).max(Vec2::ZERO);
        let (a, b) = (to_cell(low), to_cell(high));
        let columns = a.x as usize..(b.x.ceil() as usize).min(self.width);
        let (corner, width) = (self.corner, self.width);
        (a.y as usize..(b.y.ceil() as usize).min(self.depth)).flat_map(move |row| {
            columns.clone().map(move |column| {
                let middle = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) / FINE;
                (row * width + column, corner + middle)
            })
        })
    }

    fn put(&mut self, cell: usize, height: f32, owner: u8) {
        if height > self.height[cell] {
            self.height[cell] = height;
            self.owner[cell] = owner;
        }
    }

    fn triangle(&mut self, corners: [Vec3; 3], owner: u8) {
        let [a, b, c] = corners.map(|p| p.xz());
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-9 {
            return;
        }
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        for (cell, p) in self.cells(low, high) {
            let u = (b - p).perp_dot(c - p) / area;
            let v = (c - p).perp_dot(a - p) / area;
            let w = 1.0 - u - v;
            if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                let height = u * corners[0].y + v * corners[1].y + w * corners[2].y;
                self.put(cell, height, owner);
            }
        }
    }

    /// Distance field of all cells that `wanted` picks. `None` if there are hardly any.
    fn outline(&self, layer: Layer, gap: f32, wanted: impl Fn(u8) -> bool) -> Option<Outline> {
        let mut low = (usize::MAX, usize::MAX);
        let (mut high, mut count) = ((0, 0), 0);
        for (cell, owner) in self.owner.iter().enumerate() {
            if wanted(*owner) {
                let (x, y) = (cell % self.width, cell / self.width);
                low = (low.0.min(x), low.1.min(y));
                high = (high.0.max(x), high.1.max(y));
                count += 1;
            }
        }
        // Slivers are what is left of a part that hides under another one.
        if count < 60 {
            return None;
        }
        let texels = |cells: usize| cells.div_ceil(STEP) + 2 * SPREAD;
        let (width, depth) = (texels(high.0 - low.0 + 1), texels(high.1 - low.1 + 1));
        let (columns, rows) = (width * STEP, depth * STEP);
        let margin = SPREAD * STEP;
        let inside: Vec<bool> = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                let x = (column + low.0).checked_sub(margin);
                let y = (row + low.1).checked_sub(margin);
                match (x, y) {
                    (Some(x), Some(y)) if x < self.width && y < self.depth => {
                        wanted(self.owner[y * self.width + x])
                    }
                    _ => false,
                }
            })
            .collect();
        let out = distances(&inside, columns, true);
        let deep = distances(&inside, columns, false);
        let depth_at = |p: Vec2| {
            // The middle of a texel is the corner of four cells.
            let (x, y) = (
                p.x as usize * STEP + STEP / 2,
                p.y as usize * STEP + STEP / 2,
            );
            let sum: f32 = [(x, y), (x - 1, y), (x, y - 1), (x - 1, y - 1)]
                .into_iter()
                .map(|(x, y)| deep[y * columns + x] - out[y * columns + x])
                .sum();
            sum / 4.0 / STEP as f32 - gap
        };
        let size = UVec2::new(width as u32, depth as u32);
        let first = Vec2::new(low.0 as f32, low.1 as f32) - margin as f32;
        let extent = Vec2::new(columns as f32, rows as f32);
        Some(Outline {
            layer,
            tile: Tile::draw(size, SPREAD as f32, depth_at),
            middle: self.corner + (first + extent / 2.0) / FINE,
        })
    }
}

/// Distance of every cell to the nearest cell that is (or is not) `target`, in cells.
fn distances(inside: &[bool], columns: usize, target: bool) -> Vec<f32> {
    const FAR: f64 = 1.0e9;
    let rows = inside.len() / columns;
    let mut field: Vec<f64> = inside
        .iter()
        .map(|cell| if *cell == target { 0.0 } else { FAR })
        .collect();
    let mut line = Envelope::default();
    for row in field.chunks_mut(columns) {
        line.sweep(row);
    }
    let mut column = vec![0.0; rows];
    for x in 0..columns {
        for (y, value) in column.iter_mut().enumerate() {
            *value = field[y * columns + x];
        }
        line.sweep(&mut column);
        for (y, value) in column.iter().enumerate() {
            field[y * columns + x] = *value;
        }
    }
    // From cell middle to cell edge is half a cell less.
    field
        .into_iter()
        .map(|squared| (squared.sqrt() as f32 - 0.5).max(0.0))
        .collect()
}

/// Exact squared distances along one line, after Felzenszwalb and Huttenlocher: the lower envelope
/// of one parabola per cell.
#[derive(Default)]
struct Envelope {
    roots: Vec<usize>,
    starts: Vec<f64>,
    values: Vec<f64>,
}

impl Envelope {
    fn sweep(&mut self, line: &mut [f64]) {
        self.values.clear();
        self.values.extend_from_slice(line);
        self.roots.clear();
        self.starts.clear();
        let lift = |values: &[f64], q: usize| values[q] + (q * q) as f64;
        for q in 0..line.len() {
            let mut start = f64::NEG_INFINITY;
            while let (Some(&root), Some(&from)) = (self.roots.last(), self.starts.last()) {
                start = (lift(&self.values, q) - lift(&self.values, root))
                    / (2.0 * (q as f64 - root as f64));
                if start > from {
                    break;
                }
                self.roots.pop();
                self.starts.pop();
                start = f64::NEG_INFINITY;
            }
            self.roots.push(q);
            self.starts.push(start);
        }
        let mut active = 0;
        for (q, value) in line.iter_mut().enumerate() {
            while active + 1 < self.starts.len() && self.starts[active + 1] < q as f64 {
                active += 1;
            }
            let root = self.roots[active];
            let off = q as f64 - root as f64;
            *value = off * off + self.values[root];
        }
    }
}

/// All layers of a finished view, in the order they are drawn.
fn cut(view: &TopView) -> Vec<Outline> {
    let base = view.outline(Layer::Whole, 0.0, |owner| owner != NOTHING);
    let frame = view.outline(Layer::Frame, GAP, |owner| owner == FRAME);
    let parts = PartId::ALL.into_iter().map(|part| {
        let id = FIRST_PART + part as u8;
        view.outline(Layer::Part(part), GAP, move |owner| owner == id)
    });
    let glass = view.outline(Layer::Glass, GAP, |owner| owner == GLASS);
    [base, frame]
        .into_iter()
        .chain(parts)
        .chain([glass])
        .flatten()
        .collect()
}

/// The best view there is of a body style: of its model, or else of its boxes.
pub fn of(shell: Shell) -> Vec<Outline> {
    let path = asset_gen::assets_dir()
        .join("models/vehicles")
        .join(shell.slug())
        .with_extension("glb");
    let model = path.exists().then(|| load_glb(&path));
    match model {
        Some(Ok(model)) => from_model(&model),
        Some(Err(error)) => {
            warn!("no top view of {}: {error}", shell.slug());
            from_table(shell)
        }
        None => from_table(shell),
    }
}

fn from_table(shell: Shell) -> Vec<Outline> {
    let spec = shell.spec();
    let vehicle = Vehicle {
        slot: SlotId(0),
        shell,
    };
    // The boxes may end before the bumpers do, so the regions of the parts are stretched over them.
    let bounds = spec.hull.iter().fold(Rect::EMPTY, |all, hull| {
        all.union(Rect::from_center_half_size(
            hull.center.xz(),
            hull.half.xz(),
        ))
    });
    let stretch = spec.size.xz() / bounds.size().max(Vec2::splat(0.1));
    let mut view = TopView::new(bounds.min - 0.2, bounds.max + 0.2);
    for hull in spec.hull {
        let (middle, half) = (hull.center.xz(), hull.half.xz());
        let top = hull.center.y + hull.half.y;
        for (cell, p) in view.cells(middle - half, middle + half) {
            let p = (p - bounds.center()) * stretch;
            let part = part_at(&vehicle, Vec3::new(p.x, top.max(spec.size.y * 0.5), p.y));
            view.put(cell, top, FIRST_PART + part as u8);
        }
    }
    cut(&view)
}

fn from_model(model: &ModelData) -> Vec<Outline> {
    // Which part and which place every node has, parents first.
    let mut places: Vec<(Transform, u8, bool)> = Vec::with_capacity(model.nodes.len());
    let mut pivot = None;
    for node in &model.nodes {
        let (parent, owner, turning) = node
            .parent
            .map_or((Transform::IDENTITY, FRAME, false), |parent| places[parent]);
        let own = PartId::ALL.into_iter().find(|part| {
            part.node_name()
                .is_some_and(|name| node.name.starts_with(name))
        });
        let owner = own.map_or(owner, |part| FIRST_PART + part as u8);
        let place = parent * node.transform;
        if node.name == "Turret" {
            pivot = Some(place.translation.xz());
        }
        places.push((place, owner, turning || node.name == "Turret"));
    }
    let Some((low, high)) = model.bounds() else {
        return Vec::new();
    };
    let view = |turret: bool| {
        let mut view = TopView::new(low.xz() - 0.2, high.xz() + 0.2);
        for (node, (place, owner, turning)) in model.nodes.iter().zip(&places) {
            // An antenna is a line from above and only makes noise.
            if *turning != turret || node.name.starts_with("Antenna") {
                continue;
            }
            let level = LEVEL.min(node.lods.len().saturating_sub(1));
            for primitive in node.lods.get(level).into_iter().flatten() {
                let glass = primitive.surface.kind == SurfaceKind::WindowTint;
                let owner = if glass { GLASS } else { *owner };
                let mesh = &primitive.mesh;
                let points: Vec<Vec3> = mesh
                    .positions
                    .iter()
                    .map(|p| place.transform_point(*p))
                    .collect();
                for corners in mesh.indices.as_chunks::<3>().0 {
                    view.triangle(corners.map(|index| points[index as usize]), owner);
                }
            }
        }
        view
    };
    let mut outlines = cut(&view(false));
    if let Some(pivot) = pivot {
        let turret = view(true).outline(Layer::Turret, 0.0, |owner| owner != NOTHING);
        outlines.extend(turret.map(|outline| Outline {
            middle: outline.middle - pivot,
            ..outline
        }));
    }
    outlines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Depth of a drawing at a place of the car, in units.
    fn depth(outline: &Outline, at: Vec2) -> f32 {
        let size = outline.tile.size;
        let texel = (at - outline.middle) * TEXELS_PER_UNIT + size.as_vec2() / 2.0;
        let texel = texel.as_uvec2().min(size - 1);
        let value = outline.tile.texels[(texel.y * size.x + texel.x) as usize];
        value.to_f32() / TEXELS_PER_UNIT
    }

    fn find(outlines: &[Outline], layer: Layer) -> &Outline {
        outlines
            .iter()
            .find(|o| o.layer == layer)
            .unwrap_or_else(|| panic!("no {layer:?}"))
    }

    #[test]
    fn distances_are_exact() {
        // One cell in the middle of 9 by 7.
        let mut cells = vec![false; 63];
        cells[3 * 9 + 4] = true;
        let field = distances(&cells, 9, true);
        assert_eq!(field[3 * 9 + 4], 0.0);
        assert!((field[3 * 9 + 8] - 3.5).abs() < 1e-5);
        assert!((field[0] - 4.5).abs() < 1e-5);
    }

    #[test]
    fn every_shell_has_a_top_view_with_its_parts_in_place() {
        for shell in Shell::ALL {
            let outlines = from_table(shell);
            assert_eq!(outlines[0].layer, Layer::Whole, "{shell:?}");
            let spec = shell.spec();
            let hull = spec.hull[0];
            let whole = &outlines[0];
            assert!(depth(whole, hull.center.xz()) > 0.2, "{shell:?}");
            assert!(depth(whole, Vec2::new(spec.size.x, 0.0)) < 0.0, "{shell:?}");
            // The nose is up, which is -Z.
            let front = find(&outlines, Layer::Part(PartId::FrontBumper));
            let rear = find(&outlines, Layer::Part(PartId::RearBumper));
            assert!(front.middle.y < 0.0 && rear.middle.y > 0.0, "{shell:?}");
        }
    }

    #[test]
    fn a_model_is_seen_from_above() {
        use asset_gen::model::{ModelNode, ModelPrimitive};
        use asset_gen::surface::Surface;
        // A board with a smaller part lying on it and a turret over both.
        let board = |half: Vec3| {
            vec![vec![ModelPrimitive {
                mesh: asset_gen::mesh::rounded_box(half, 0.01, 1),
                surface: Surface::new(SurfaceKind::Chrome),
            }]]
        };
        let node = |name: &str, at: Vec3, half: Vec3| ModelNode {
            name: name.into(),
            transform: Transform::from_translation(at),
            lods: board(half),
            ..default()
        };
        let model = ModelData {
            nodes: vec![
                node("Body", Vec3::Y, Vec3::new(1.0, 0.1, 2.0)),
                node(
                    "Part_Hood",
                    Vec3::new(0.0, 1.5, -1.0),
                    Vec3::new(0.5, 0.1, 0.5),
                ),
                node("Turret", Vec3::new(0.0, 3.0, 1.0), Vec3::new(0.4, 0.1, 0.4)),
            ],
            ..default()
        };
        let outlines = from_model(&model);
        let hood = find(&outlines, Layer::Part(PartId::Hood));
        assert!(depth(hood, Vec2::new(0.0, -1.0)) > 0.35);
        assert!(depth(hood, Vec2::new(0.0, 1.0)) < 0.0);
        let frame = find(&outlines, Layer::Frame);
        assert!(
            depth(frame, Vec2::new(0.0, -1.0)) < 0.0,
            "hidden by the hood"
        );
        assert!(
            depth(frame, Vec2::new(0.0, 1.0)) > 0.5,
            "the turret hides nothing"
        );
        let turret = find(&outlines, Layer::Turret);
        assert!(turret.middle.length() < 0.05, "around its own pivot");
    }
}
