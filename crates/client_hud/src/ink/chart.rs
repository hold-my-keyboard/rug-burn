//! The map for the radar: every floor of the arena that a car fits on, for every spot of the room.
//!
//! It is read once from the collision shapes. Each texel holds a stack of floors, the highest
//! first, so the shader can cut the room open at any height: from the rug you look below the desk,
//! from the desk you look down on the rug.

use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Texels per unit. The shader has the same number.
const FINE: f32 = 2.0;
/// Floors a texel can hold. The shader has the same number.
pub const FLOORS: usize = 8;
/// A floor needs this much air above it, or no car gets there.
const CLEARANCE: f32 = 3.0;
/// Cosine of the steepest slope that is still a floor.
const STEEPEST: f32 = 0.4;
/// Heights are stored in 12 bits: sixteenths of a unit from one unit below the boards.
const STEPS: f32 = 16.0;
const BASEMENT: f32 = 1.0;
const TOP: f32 = 4095.0;
/// Nobody drives this high: these are the ceiling and the tops of the walls.
const CEILING: f32 = 200.0;
/// Biggest side of the map in texels, for arenas bigger than any room.
const LARGEST: f32 = 2048.0;

/// All floors of an arena.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    /// X and Z of the first texel's corner.
    pub corner: Vec2,
    pub size: UVec2,
    /// [`FLOORS`] layers. 12 bits of height, then 4 bits of [`GroundSurface`]; 0 = no floor.
    pub texels: Vec<u16>,
}

/// One solid of the arena.
pub struct Solid {
    pub collider: Collider,
    pub place: Transform,
    pub ground: GroundSurface,
}

/// A list of numbers for every texel, all in one piece of memory.
struct Columns {
    heads: Vec<u32>,
    /// Number, and where the next one of the same texel is.
    links: Vec<(u32, u32)>,
}

const END: u32 = u32::MAX;

impl Columns {
    fn new(cells: usize) -> Self {
        Self {
            heads: vec![END; cells],
            links: Vec::new(),
        }
    }

    fn push(&mut self, cell: usize, value: u32) {
        let index = self.links.len() as u32;
        self.links.push((value, self.heads[cell]));
        self.heads[cell] = index;
    }

    /// All numbers of a texel, the highest first.
    fn read(&self, cell: usize, column: &mut Vec<u32>) {
        column.clear();
        let mut next = self.heads[cell];
        while let Some((value, following)) = self.links.get(next as usize) {
            column.push(*value);
            next = *following;
        }
        column.sort_unstable_by(|a, b| b.cmp(a));
        column.dedup();
    }
}

/// Where a vertical line meets a triangle. Sorts by height.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Underside = 0,
    Slope = 1,
    Floor = 2,
}

/// A stretch of solid matter in a column: 12 bits top, a bit for "can be driven on", 12 bits
/// bottom, 4 bits ground. Sorts by its top.
fn matter(top: u32, bottom: u32, floor: bool, ground: GroundSurface) -> u32 {
    (top << 20) | (u32::from(floor) << 16) | (bottom << 4) | (ground as u32 & 15)
}

impl Chart {
    pub fn new(low: Vec2, high: Vec2, solids: &[Solid]) -> Self {
        let size = ((high - low) * FINE).ceil();
        let size = size.clamp(Vec2::ONE, Vec2::splat(LARGEST)).as_uvec2();
        let cells = (size.x * size.y) as usize;
        let mut room = Columns::new(cells);
        for solid in solids {
            fill(&mut room, low, size, solid);
        }
        let mut texels = vec![0u16; cells * FLOORS];
        let mut column = Vec::new();
        // In a room with a ceiling everything without one above it is outside.
        let mut has_ceiling = |cell: usize| {
            room.read(cell, &mut column);
            column
                .first()
                .is_some_and(|matter| matter >> 20 > level(CEILING))
        };
        let covered: Vec<bool> = (0..cells).map(&mut has_ceiling).collect();
        let indoors = covered.iter().filter(|covered| **covered).count() > cells / 2;
        for cell in 0..cells {
            if indoors && !covered[cell] {
                continue;
            }
            room.read(cell, &mut column);
            for (layer, floor) in floors(&column).enumerate() {
                texels[layer * cells + cell] = floor;
            }
        }
        Self {
            corner: low,
            size,
            texels,
        }
    }
}

/// A height as it is stored.
fn level(height: f32) -> u32 {
    ((height + BASEMENT) * STEPS).round().clamp(1.0, TOP) as u32
}

/// The floors of one column of matter, the highest first.
fn floors(column: &[u32]) -> impl Iterator<Item = u16> {
    // The lowest underside of everything that reaches higher than the floor in question. If that is
    // below the floor, the floor is inside of something.
    let mut ceiling = u32::MAX;
    let clearance = (CLEARANCE * STEPS) as u32;
    column
        .iter()
        .filter_map(move |matter| {
            let top = matter >> 20;
            let fits = ceiling >= top + clearance;
            ceiling = ceiling.min(matter >> 4 & 0xfff);
            let floor = matter >> 16 & 1 == 1 && top < level(CEILING);
            (fits && floor).then_some((top << 4 | matter & 15) as u16)
        })
        .take(FLOORS)
}

/// Adds the matter of one solid to all columns it stands in.
fn fill(room: &mut Columns, low: Vec2, size: UVec2, solid: &Solid) {
    let Ok(mesh) = solid.collider.trimesh_builder().build() else {
        return;
    };
    // The scale is already part of the shape.
    let place = |p: &Vec3| solid.place.rotation * *p + solid.place.translation;
    let points: Vec<Vec3> = mesh.vertices.iter().map(place).collect();
    let texel = |p: Vec2| (p - low) * FINE;
    let reach = points
        .iter()
        .fold(Rect::EMPTY, |all, p| all.union_point(texel(p.xz())));
    let reach = reach.intersect(Rect::from_corners(Vec2::ZERO, size.as_vec2()));
    if reach.is_empty() {
        return;
    }
    let first = reach.min.as_uvec2();
    let own = reach.max.ceil().as_uvec2() - first;
    let mut lines = Columns::new((own.x * own.y) as usize);
    for corners in &mesh.indices {
        let corners = corners.map(|index| points[index as usize]);
        let flat = corners.map(|p| texel(p.xz()) - first.as_vec2());
        raster(&mut lines, own, corners, flat);
    }
    let mut column = Vec::new();
    for cell in 0..own.x * own.y {
        lines.read(cell as usize, &mut column);
        let at = first + UVec2::new(cell % own.x, cell / own.x);
        let cell = (at.y * size.x + at.x) as usize;
        let mut top: Option<(u32, bool)> = None;
        for line in &column {
            let (height, side) = (line >> 2, line & 3);
            if side == Side::Underside as u32 {
                // Without a top it is a single sheet that faces down.
                let (top, floor) = top.take().unwrap_or((height, false));
                room.push(cell, matter(top, height, floor, solid.ground));
                continue;
            }
            // Two tops in a row: the upper one is a sheet without an underside, like cloth.
            if let Some((sheet, floor)) = top.replace((height, side == Side::Floor as u32)) {
                room.push(cell, matter(sheet, sheet, floor, solid.ground));
            }
        }
        if let Some((sheet, floor)) = top {
            room.push(cell, matter(sheet, sheet, floor, solid.ground));
        }
    }
}

/// Notes the height of a triangle in every texel whose middle it covers.
fn raster(lines: &mut Columns, size: UVec2, corners: [Vec3; 3], flat: [Vec2; 3]) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let side = if normal.y <= 0.0 {
        Side::Underside
    } else if normal.y > STEEPEST * normal.length() {
        Side::Floor
    } else {
        Side::Slope
    };
    let [a, b, c] = flat.map(|p| p - 0.5);
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-6 {
        return;
    }
    let first = a.min(b).min(c).ceil().max(Vec2::ZERO);
    let last = a.max(b).max(c).floor().min(size.as_vec2() - 1.0);
    for y in first.y as i32..=last.y as i32 {
        for x in first.x as i32..=last.x as i32 {
            let p = Vec2::new(x as f32, y as f32);
            let u = (b - p).perp_dot(c - p) / area;
            let v = (c - p).perp_dot(a - p) / area;
            let w = 1.0 - u - v;
            if u < 0.0 || v < 0.0 || w < 0.0 {
                continue;
            }
            let height = u * corners[0].y + v * corners[1].y + w * corners[2].y;
            let cell = y as usize * size.x as usize + x as usize;
            lines.push(cell, (level(height) << 2) | side as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(low: Vec3, high: Vec3, ground: GroundSurface) -> Solid {
        let size = high - low;
        Solid {
            collider: Collider::cuboid(size.x, size.y, size.z),
            place: Transform::from_translation((low + high) / 2.0),
            ground,
        }
    }

    /// Heights of all floors at a place.
    fn stack(chart: &Chart, at: Vec2) -> Vec<f32> {
        let texel = ((at - chart.corner) * FINE).as_uvec2();
        let cells = (chart.size.x * chart.size.y) as usize;
        let cell = (texel.y * chart.size.x + texel.x) as usize;
        (0..FLOORS)
            .map(|layer| chart.texels[layer * cells + cell])
            .take_while(|texel| *texel != 0)
            .map(|texel| f32::from(texel >> 4) / STEPS - BASEMENT)
            .collect()
    }

    #[test]
    fn a_table_gives_two_floors_and_a_book_only_its_top() {
        let wood = GroundSurface::Hardwood;
        let solids = [
            block(
                Vec3::new(-50.0, -0.9, -50.0),
                Vec3::new(50.0, 0.0, 50.0),
                wood,
            ),
            block(Vec3::new(0.0, 70.0, 0.0), Vec3::new(30.0, 75.0, 30.0), wood),
            // Sunk into the boards a little, as real furniture is.
            block(
                Vec3::new(-30.0, -0.4, -30.0),
                Vec3::new(-10.0, 6.0, -10.0),
                wood,
            ),
            // Too low to drive under.
            block(
                Vec3::new(-30.0, 2.0, 10.0),
                Vec3::new(-10.0, 3.0, 30.0),
                wood,
            ),
        ];
        let chart = Chart::new(Vec2::splat(-60.0), Vec2::splat(60.0), &solids);
        assert_eq!(stack(&chart, Vec2::splat(15.0)), [75.0, 0.0]);
        assert_eq!(stack(&chart, Vec2::splat(-20.0)), [6.0]);
        assert_eq!(stack(&chart, Vec2::new(-20.0, 20.0)), [3.0]);
        assert_eq!(stack(&chart, Vec2::new(40.0, -40.0)), [0.0]);
        assert!(
            stack(&chart, Vec2::splat(-55.0)).is_empty(),
            "outside the room"
        );
    }

    #[test]
    fn the_ceiling_is_no_floor_and_nothing_outside_the_walls_is_shown() {
        let wood = GroundSurface::Hardwood;
        let solids = [
            block(
                Vec3::new(-60.0, -0.9, -60.0),
                Vec3::new(60.0, 0.0, 60.0),
                wood,
            ),
            block(
                Vec3::new(-50.0, 245.0, -50.0),
                Vec3::new(50.0, 250.0, 50.0),
                wood,
            ),
            block(
                Vec3::new(0.0, 30.0, -10.0),
                Vec3::new(10.0, 33.0, 10.0),
                wood,
            ),
        ];
        let chart = Chart::new(Vec2::splat(-60.0), Vec2::splat(60.0), &solids);
        assert_eq!(stack(&chart, Vec2::splat(-20.0)), [0.0]);
        assert_eq!(stack(&chart, Vec2::splat(5.0)), [33.0, 0.0]);
        assert!(stack(&chart, Vec2::splat(55.0)).is_empty());
    }

    #[test]
    fn cloth_without_an_underside_does_not_bury_the_floor_below() {
        let sheet = Solid {
            collider: Collider::trimesh(
                vec![
                    Vec3::new(-10.0, 20.0, -10.0),
                    Vec3::new(-10.0, 20.0, 10.0),
                    Vec3::new(10.0, 24.0, 10.0),
                    Vec3::new(10.0, 24.0, -10.0),
                ],
                vec![[0, 1, 2], [0, 2, 3]],
            ),
            place: Transform::IDENTITY,
            ground: GroundSurface::Fabric,
        };
        let floor = block(
            Vec3::new(-20.0, -0.9, -20.0),
            Vec3::new(20.0, 0.0, 20.0),
            GroundSurface::Hardwood,
        );
        let chart = Chart::new(Vec2::splat(-20.0), Vec2::splat(20.0), &[sheet, floor]);
        let stack = stack(&chart, Vec2::new(0.25, 0.25));
        assert_eq!(stack.len(), 2);
        assert!(
            (stack[0] - 22.05).abs() < 0.1 && stack[1] == 0.0,
            "{stack:?}"
        );
    }

    #[test]
    fn a_ramp_rises_and_a_wall_is_no_floor() {
        let board = |angle: f32, z: f32, ground| Solid {
            collider: Collider::cuboid(40.0, 1.0, 10.0),
            place: Transform::from_xyz(0.0, 20.0, z).with_rotation(Quat::from_rotation_z(angle)),
            ground,
        };
        let solids = [
            board(0.4, 0.0, GroundSurface::PlasticTrack),
            board(1.4, 20.0, GroundSurface::Hardwood),
        ];
        let chart = Chart::new(Vec2::splat(-30.0), Vec2::splat(30.0), &solids);
        let height = |x: f32| stack(&chart, Vec2::new(x, 0.0))[0];
        let rise = (height(10.0) - height(0.0)) / 10.0;
        assert!((rise - 0.4f32.tan()).abs() < 0.02, "{rise}");
        assert!(stack(&chart, Vec2::new(1.0, 20.0)).is_empty());
    }
}
