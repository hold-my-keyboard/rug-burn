//! The bookshelf: an open walnut frame. Four corner posts with rows of holes for the shelf pins, boards,
//! rails under the ends of the boards, and a back panel. Cars drive in on one end and out on the
//! other.

use super::hardware::{BRASS, on_surface, out_of_front, plug, screw};
use super::kit::{Build, Facing};
use super::shapes::{arc, cylinder, moulding};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

const WALNUT: Surface = Surface::new(SurfaceKind::WalnutDark);
const PALE: Surface = Surface::tinted(SurfaceKind::WalnutDark, [255, 232, 206]);
const PLUG: Surface = Surface::tinted(SurfaceKind::WalnutDark, [186, 170, 160]);
const DARK: Surface = Surface::new(SurfaceKind::InteriorDark);

const POST: f32 = 3.4;
const BOARD: f32 = 2.2;
const BACK: f32 = 0.9;
/// Height of the rails under the short edges of each board.
const RAIL: f32 = 3.4;
/// Distance of the holes for the shelf pins.
const HOLE_PITCH: f32 = 3.2;

#[derive(Clone, Debug)]
pub struct BookshelfSpec {
    pub size: Vec3,
    pub facing: Facing,
    /// Top faces of the shelf boards, lowest first. The top board is one more.
    pub shelves: Vec<f32>,
}

impl Default for BookshelfSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(96.0, 190.0, 30.0),
            facing: Facing::South,
            shelves: vec![8.0, 41.0, 75.0, 146.0],
        }
    }
}

pub fn bookshelf(spec: &BookshelfSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0x0B00_C5E1);
    let v = Vec3::new;
    let half = size / 2.0;
    let wood = GroundSurface::Hardwood;
    let top = size.y - BOARD;
    for x in [-half.x, half.x - POST] {
        for z in [-half.z, half.z - POST] {
            let (min, max) = (v(x, 0.0, z), v(x + POST, top + 0.05, z + POST));
            b.board("posts", WALNUT, min, max, 0.32);
            b.solid(min, max, wood);
            if b.visuals() {
                let foot = cylinder(1.2, 0.35, 0.1, 18);
                let at = v(x + POST / 2.0, -0.2, z + POST / 2.0);
                b.mesh(
                    "pins",
                    BRASS,
                    &foot,
                    Transform::from_translation(at + Vec3::Y * 0.2),
                );
            }
        }
    }
    // The top lies on the posts and stands out a little all around, with a bead below its edge.
    b.block(
        "boards",
        WALNUT,
        v(-half.x, top, -half.z),
        v(half.x, size.y, half.z),
        0.7,
        wood,
    );
    let rear = half.z - BACK;
    let panel = (
        v(-half.x + 0.6, 4.0, rear - 0.2),
        v(half.x - 0.6, top + 0.1, half.z - 0.3),
    );
    b.board("back", PALE, panel.0, panel.1, 0.05);
    b.solid(panel.0, panel.1, wood);

    let low = -half.z + 0.5;
    for (index, &y) in spec.shelves.iter().enumerate() {
        shelf(&mut b, half, y, low, rear - 0.1);
        end_rails(&mut b, half, y - BOARD, index == 0);
    }
    end_rails(&mut b, half, top, true);
    if b.visuals() {
        front_rail(&mut b, half, top);
        pin_holes(&mut b, spec, half);
        for x in [-half.x + 8.0, 0.0, half.x - 8.0] {
            for &y in &spec.shelves {
                let at = on_surface(v(x, y - BOARD / 2.0, panel.0.z), Vec3::NEG_Z);
                screw(
                    &mut b,
                    "pins",
                    BRASS,
                    at * Transform::from_xyz(0.0, BOARD, 0.0),
                    0.28,
                );
            }
        }
    }
    spec.facing.apply(b.finish())
}

/// A board between the posts. Its corners are cut out around them, so it reaches the full width and a
/// car rolls straight onto it from the side.
fn shelf(b: &mut Build, half: Vec3, y: f32, front: f32, rear: f32) {
    let wood = GroundSurface::Hardwood;
    b.solid(
        Vec3::new(-half.x + 0.1, y - BOARD, front),
        Vec3::new(half.x - 0.1, y, rear),
        wood,
    );
    if !b.visuals() {
        return;
    }
    // In plan: x to the right, y toward the front.
    let (w, cut) = (half.x - 0.1, half.x - POST - 0.06);
    let (f, r) = (-front, -rear);
    let (fc, rc) = (half.z - POST - 0.06, -half.z + POST + 0.06);
    let outline = [
        Vec2::new(-cut, r),
        Vec2::new(cut, r),
        Vec2::new(cut, rc),
        Vec2::new(w, rc),
        Vec2::new(w, fc),
        Vec2::new(cut, fc),
        Vec2::new(cut, f),
        Vec2::new(-cut, f),
        Vec2::new(-cut, fc),
        Vec2::new(-w, fc),
        Vec2::new(-w, rc),
        Vec2::new(-cut, rc),
    ];
    let flat = Transform::from_xyz(0.0, y - BOARD / 2.0, 0.0)
        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let shade = b.shade(WALNUT);
    b.sawn("boards", shade, &outline, &[], BOARD, 0.25, 0, flat);
}

/// Rails between front and rear posts under the short edges of a board, plugged at the posts.
fn end_rails(b: &mut Build, half: Vec3, under: f32, solid: bool) {
    for side in [-1.0f32, 1.0] {
        let (a, c) = (side * (half.x - 0.5), side * (half.x - 2.3));
        let reach = half.z - POST + 0.3;
        let min = Vec3::new(a.min(c), under - RAIL, -reach);
        let max = Vec3::new(a.max(c), under + 0.05, reach);
        b.board("posts", WALNUT, min, max, 0.25);
        // Loose boards lie on pins; their rails are too high up to matter to a car below.
        if solid || under - RAIL > 6.0 {
            b.solid(min, max, GroundSurface::Hardwood);
        }
        for z in [-half.z + POST / 2.0, half.z - POST / 2.0] {
            for dy in [-0.8, 0.8] {
                let at = Vec3::new(side * half.x, under - RAIL / 2.0 + dy, z);
                plug(b, "plugs", PLUG, on_surface(at, Vec3::X * side), 0.42);
            }
        }
    }
}

/// A shallow arched rail under the front of the top, and a bead above it.
fn front_rail(b: &mut Build, half: Vec3, top: f32) {
    let w = half.x - POST + 0.2;
    let (rise, ends) = (3.0, 7.0);
    let radius = ((w - 5.0) * (w - 5.0) + rise * rise) / (2.0 * rise);
    let sweep = ((w - 5.0) / radius).asin();
    let mut outline = vec![
        Vec2::new(-w, 0.05),
        Vec2::new(-w, -ends),
        Vec2::new(-w + 5.0, -ends),
    ];
    let mut curve = arc(
        Vec2::new(0.0, -ends + rise - radius),
        radius,
        FRAC_PI_2 + sweep,
        FRAC_PI_2 - sweep,
        18,
    );
    outline.append(&mut curve);
    outline.extend([
        Vec2::new(w - 5.0, -ends),
        Vec2::new(w, -ends),
        Vec2::new(w, 0.05),
    ]);
    let at = Transform::from_xyz(0.0, top, -half.z + 1.6);
    b.sawn("posts", WALNUT, &outline, &[], 1.7, 0.2, 0, at);
    let bead: Vec<Vec2> = arc(Vec2::ZERO, 0.5, 0.0, 2.0 * PI - 0.01, 12);
    let y = top - 0.35;
    let path = [
        Vec3::new(half.x, y, half.z - 0.4),
        Vec3::new(half.x, y, -half.z),
        Vec3::new(-half.x, y, -half.z),
        Vec3::new(-half.x, y, half.z - 0.4),
    ];
    let inset = |p: &Vec3| Vec3::new(p.x * 0.995, p.y, p.z * 0.985);
    let path: Vec<Vec3> = path.iter().map(inset).collect();
    b.wood(
        "posts",
        WALNUT,
        &moulding(&bead, &path, Vec3::Y, false, Vec2::ZERO),
        Transform::IDENTITY,
    );
}

/// Holes in the inner faces of the posts, and the brass pins the boards lie on.
fn pin_holes(b: &mut Build, spec: &BookshelfSpec, half: Vec3) {
    let disc = cylinder(0.32, 0.02, 0.0, 10);
    let pin = cylinder(0.28, 1.2, 0.08, 10);
    let count = ((half.y * 2.0 - 26.0) / HOLE_PITCH) as usize;
    for side in [-1.0f32, 1.0] {
        let x = side * (half.x - POST);
        for z in [-half.z + POST / 2.0, half.z - POST / 2.0] {
            for k in 0..count {
                let hole = on_surface(
                    Vec3::new(x, 14.0 + k as f32 * HOLE_PITCH, z),
                    Vec3::X * -side,
                );
                b.mesh("pin_holes", DARK, &disc, hole * out_of_front());
            }
            for y in spec.shelves.iter().skip(1) {
                let at = on_surface(Vec3::new(x, y - BOARD - 0.28, z), Vec3::X * -side);
                b.mesh("pins", BRASS, &pin, at * out_of_front());
            }
        }
    }
}
