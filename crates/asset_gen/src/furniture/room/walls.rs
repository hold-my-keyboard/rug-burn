//! The four walls and the ceiling. Each wall is one closed mesh with real holes, and all of them
//! overlap at the corners, so no light gets through a seam.

use super::{OVERLAP, Opening, RoomSpec, WALL_THICK};
use crate::furniture::kit::{Build, Facing};
use crate::furniture::shapes::{extrude_with_holes, rect};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const PAINT: Surface = Surface::new(SurfaceKind::WallPaint);
const PAPER: Surface = Surface::new(SurfaceKind::Wallpaper);
const PLASTER: Surface = Surface::new(SurfaceKind::CeilingPlaster);

const GROUND: GroundSurface = GroundSurface::Hardwood;

pub fn build(b: &mut Build, spec: &RoomSpec) {
    let (lo, hi) = (spec.min, spec.max);
    let window = [spec.window];
    let south = [spec.door, spec.closet];
    wall(b, spec, Facing::South, PAPER, &window);
    wall(b, spec, Facing::North, PAINT, &south);
    wall(b, spec, Facing::East, PAINT, &[]);
    wall(b, spec, Facing::West, PAINT, &[]);
    let reach = Vec3::new(WALL_THICK, 0.0, WALL_THICK);
    b.block(
        "ceiling",
        PLASTER,
        Vec3::new(lo.x, hi.y, lo.z) - reach,
        Vec3::new(hi.x, hi.y + 10.0, hi.z) + reach,
        0.0,
        GROUND,
    );
}

/// The wall that looks along `facing` into the room, with holes in world `x` and `y` (only the north
/// and south walls have any).
fn wall(b: &mut Build, spec: &RoomSpec, facing: Facing, paint: Surface, holes: &[Opening]) {
    let (lo, hi) = (spec.min, spec.max);
    let along_x = matches!(facing, Facing::North | Facing::South);
    let half = if along_x { hi.x - lo.x } else { hi.z - lo.z } / 2.0 + WALL_THICK;
    // The local frame: x to the right when you look at the wall, y up, z into the room. The middle of
    // the room is at x = 0.
    let (place, sign) = match facing {
        Facing::South => (Vec3::new(0.0, 0.0, lo.z), 1.0),
        Facing::North => (Vec3::new(0.0, 0.0, hi.z), -1.0),
        Facing::East => (Vec3::new(lo.x, 0.0, 0.0), 1.0),
        Facing::West => (Vec3::new(hi.x, 0.0, 0.0), 1.0),
    };
    let turn = Quat::from_rotation_y(facing.yaw() + std::f32::consts::PI);
    let at = Transform::from_translation(place).with_rotation(turn)
        * Transform::from_xyz(0.0, 0.0, -WALL_THICK / 2.0);
    let (bottom, top) = (-OVERLAP, hi.y + OVERLAP);

    let mut spans: Vec<(f32, f32, f32, f32)> = holes
        .iter()
        .map(|h| {
            let (a, c) = (h.min.x * sign, h.max.x * sign);
            (a.min(c), a.max(c), h.min.y, h.max.y)
        })
        .collect();
    spans.sort_by(|a, c| a.0.total_cmp(&c.0));

    if b.visuals() {
        // Holes down to the floor are bites out of the outline, the others are real holes.
        let mut outline = vec![Vec2::new(-half, bottom)];
        let mut inside = Vec::new();
        for &(x0, x1, y0, y1) in &spans {
            if y0 <= 0.0 {
                outline.push(Vec2::new(x0, bottom));
                outline.push(Vec2::new(x0, y1));
                outline.push(Vec2::new(x1, y1));
                outline.push(Vec2::new(x1, bottom));
            } else {
                inside.push(rect(Vec2::new(x0, y0), Vec2::new(x1, y1)));
            }
        }
        outline.push(Vec2::new(half, bottom));
        outline.push(Vec2::new(half, top));
        outline.push(Vec2::new(-half, top));
        let mut mesh = extrude_with_holes(&outline, &inside, WALL_THICK, 0.0, 1, Vec2::ZERO);
        // Prints read from left to right and from top to bottom.
        for uv in &mut mesh.uvs {
            uv.y = -uv.y;
        }
        b.mesh("walls", paint, &mesh, at);
    }

    let mut x = -half;
    b.within(at, |b| {
        let depth = WALL_THICK / 2.0;
        let mut piece = |x0: f32, x1: f32, y0: f32, y1: f32| {
            if x1 - x0 > 0.01 && y1 - y0 > 0.01 {
                b.solid(Vec3::new(x0, y0, -depth), Vec3::new(x1, y1, depth), GROUND);
            }
        };
        for &(x0, x1, y0, y1) in &spans {
            piece(x, x0, bottom, top);
            piece(x0, x1, bottom, y0);
            piece(x0, x1, y1, top);
            x = x1;
        }
        piece(x, half, bottom, top);
    });
}
