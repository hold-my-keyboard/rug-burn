//! The study desk: an oak top with a banded edge, a block of three drawers on one side, legs on the
//! other, a modesty panel at the back and a cable hole with its cap.

use super::hardware::{BRASS, STEEL, knob, on_surface, out_of_front, plug, screw};
use super::kit::{Build, Facing};
use super::shapes::{arc, ball, circle, cylinder, raised_field, rect, slab, washer};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const OAK: Surface = Surface::new(SurfaceKind::OakVarnish);
const OAK_DARK: Surface = Surface::tinted(SurfaceKind::OakVarnish, [206, 190, 176]);
const PINE: Surface = Surface::tinted(SurfaceKind::PineRaw, [240, 228, 210]);
const CAP: Surface = Surface::new(SurfaceKind::BlackPlastic);

const TOP: f32 = 3.2;
/// Width of the solid oak band around the veneered top.
const BAND: f32 = 2.2;
const LEG: f32 = 5.0;
/// Set back of legs and drawer block behind the edge of the top.
const SETBACK: f32 = 2.0;
/// Outer width of the drawer block, and the space under it.
const BLOCK: f32 = 42.0;
const BLOCK_CLEAR: f32 = 9.0;
const BOARD: f32 = 1.8;
/// How far the panels on the sides of the drawer block stand out.
const PANEL_RISE: f32 = 0.35;

#[derive(Clone, Copy, Debug)]
pub struct DeskSpec {
    pub size: Vec3,
    /// The side somebody sits at.
    pub facing: Facing,
    /// Whether the drawers are on the left as seen from the chair's side.
    pub drawers_left: bool,
    /// How far the middle drawer was left open.
    pub drawer_open: f32,
}

impl Default for DeskSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(140.0, 75.0, 62.0),
            facing: Facing::South,
            drawers_left: false,
            drawer_open: 4.0,
        }
    }
}

/// The space under the desk between the legs and the drawer block stays open to drive through.
pub fn desk(spec: &DeskSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0xDE5C);
    let half = size / 2.0;
    top(&mut b, size);
    let under = size.y - TOP;
    let side = if spec.drawers_left { 1.0f32 } else { -1.0 };
    let ground = GroundSurface::Hardwood;

    // Two tapered legs on the free side, joined by rails under the top.
    let x = -side * (half.x - SETBACK - LEG / 2.0);
    for z in [-half.z + SETBACK + LEG / 2.0, half.z - SETBACK - LEG / 2.0] {
        leg(&mut b, Vec3::new(x, 0.0, z), under);
    }
    let block_edge = side * (half.x - SETBACK - BLOCK);
    for z in [-half.z + SETBACK + 1.6, half.z - SETBACK - 1.6] {
        let (a, c) = (x + side * (LEG / 2.0 - 0.3), block_edge + side * 0.2);
        b.block(
            "oak_frame",
            OAK,
            Vec3::new(a.min(c), under - 8.0, z - 1.0),
            Vec3::new(a.max(c), under + 0.1, z + 1.0),
            0.25,
            ground,
        );
    }
    let reach = half.z - SETBACK - LEG + 0.3;
    b.block(
        "oak_frame",
        OAK,
        Vec3::new(x - 1.0, under - 8.0, -reach),
        Vec3::new(x + 1.0, under + 0.1, reach),
        0.25,
        ground,
    );
    let (a, c) = (x + side * (LEG / 2.0 - 0.3), block_edge + side * 0.2);
    let rear = half.z - SETBACK - 1.6;
    modesty_panel(&mut b, a.min(c), a.max(c), under - 7.5, rear);
    if b.visuals() {
        let inside = |v: f32| v - 1.0;
        underside(
            &mut b,
            under,
            Vec2::new((x + side).min(block_edge), -inside(rear)),
            Vec2::new((x + side).max(block_edge), inside(rear)),
        );
    }
    let middle = side * (half.x - SETBACK - BLOCK / 2.0);
    let depth = half.z - SETBACK;
    b.within(Transform::from_xyz(middle, 0.0, 0.0), |b| {
        drawer_block(b, under, depth, spec.drawer_open);
    });
    spec.facing.apply(b.finish())
}

/// Boards with round edges side by side, hanging from the rear rail with a gap over the floor.
fn modesty_panel(b: &mut Build, left: f32, right: f32, top: f32, z: f32) {
    const LOW: f32 = 30.0;
    b.solid(
        Vec3::new(left, LOW, z - 0.6),
        Vec3::new(right, top, z + 0.6),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return;
    }
    let count = ((right - left) / 7.0).round().max(1.0);
    let wide = (right - left) / count;
    for k in 0..count as u32 {
        let x = left + k as f32 * wide;
        let (min, max) = (
            Vec3::new(x + 0.03, LOW, z - 0.6),
            Vec3::new(x + wide - 0.03, top, z + 0.6),
        );
        b.board_with("oak_frame", OAK, min, max, 0.3, 1, 0);
    }
    // A strip covers the lower ends.
    let (min, max) = (
        Vec3::new(left, LOW - 1.2, z - 0.85),
        Vec3::new(right, LOW + 1.0, z + 0.85),
    );
    b.board("oak_frame", OAK, min, max, 0.25);
}

/// What only somebody very small sees: battens and corner blocks with their screws, and what a child
/// has left there. The rectangle in plan is the space between the rails.
fn underside(b: &mut Build, under: f32, min: Vec2, max: Vec2) {
    let v = Vec3::new;
    let deep = 1.7;
    for share in [0.3, 0.7] {
        let x = min.x + (max.x - min.x) * share;
        let (low, high) = (
            v(x - 2.4, under - deep, min.y + 0.4),
            v(x + 2.4, under + 0.05, max.y - 0.4),
        );
        b.board("oak_battens", OAK_DARK, low, high, 0.3);
        for along in [0.08, 0.36, 0.64, 0.92] {
            let z = min.y + (max.y - min.y) * along;
            let at = on_surface(v(x, under - deep, z), Vec3::NEG_Y);
            screw(b, "steel", STEEL, at, 0.6);
        }
    }
    // Corner blocks hold rails and top together.
    let reach = 5.5;
    let tall = 5.0;
    let lying = Transform::from_xyz(0.0, under - tall / 2.0 + 0.05, 0.0)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    for (corner, sx, sz) in [
        (Vec2::new(min.x, min.y), -1.0, -1.0),
        (Vec2::new(max.x, min.y), 1.0, -1.0),
        (Vec2::new(min.x, max.y), -1.0, 1.0),
        (Vec2::new(max.x, max.y), 1.0, 1.0f32),
    ] {
        // Outline (x, y) lies on the floor plan as (x, -z).
        let mut outline = [
            Vec2::new(corner.x, -corner.y),
            Vec2::new(corner.x - sx * reach, -corner.y),
            Vec2::new(corner.x, -corner.y + sz * reach),
        ];
        if sx * sz > 0.0 {
            outline.reverse();
        }
        b.sawn("oak_battens", OAK_DARK, &outline, &[], tall, 0.2, 0, lying);
        let face = corner - Vec2::new(sx, sz) * reach / 2.0;
        for y in [-1.3, -3.7] {
            let at = on_surface(v(face.x, under + y, face.y), v(-sx, 0.0, -sz).normalize());
            screw(b, "steel", STEEL, at, 0.5);
        }
    }
    // Chewing gum. Nobody will ever find out.
    for (x, z, size, color) in [
        (0.44, 0.2, v(1.3, 0.6, 1.0), [236, 122, 160]),
        (0.5, 0.26, v(0.9, 0.7, 1.1), [236, 122, 160]),
        (0.56, 0.17, v(1.1, 0.5, 0.9), [142, 212, 184]),
    ] {
        let at = v(
            min.x + (max.x - min.x) * x,
            under,
            min.y + (max.y - min.y) * z,
        );
        let gum = Surface::tinted(SurfaceKind::ColorPlastic, color);
        let place = Transform::from_translation(at).with_scale(size);
        b.mesh("gum", gum, &ball(1.0, 18, 12), place);
    }
}

/// The top: a veneered field in a frame of solid oak with mitred corners and a round front edge.
fn top(b: &mut Build, size: Vec3) {
    let half = size / 2.0;
    let (low, high) = (size.y - TOP, size.y);
    b.solid(
        Vec3::new(-half.x, low, -half.z),
        Vec3::new(half.x, high, half.z),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return;
    }
    // The band: its profile runs around the top with the outside on the right.
    let r = 0.9;
    let mut band = vec![
        Vec2::new(BAND, high),
        Vec2::new(BAND, low),
        Vec2::new(0.3, low),
    ];
    band.push(Vec2::new(0.0, low + 0.3));
    band.extend(arc(
        Vec2::new(r, high - r),
        r,
        std::f32::consts::PI,
        std::f32::consts::FRAC_PI_2,
        5,
    ));
    let corners = [
        Vec3::new(half.x, 0.0, half.z),
        Vec3::new(half.x, 0.0, -half.z),
        Vec3::new(-half.x, 0.0, -half.z),
        Vec3::new(-half.x, 0.0, half.z),
    ];
    b.trim("oak_band", OAK_DARK, &band, &corners, Vec3::Y, true);
    // The field in between, with the cable hole near the rear corner.
    let inner = Vec2::new(half.x - BAND + 0.03, half.z - BAND + 0.03);
    let hole = Vec2::new(half.x - 24.0, half.z - 10.0);
    let field = rect(-inner, inner);
    // Outline (x, y) lies on the floor plan as (x, -z).
    let flat = Transform::from_xyz(0.0, high - 0.012 - TOP / 2.0, 0.0)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    let around = circle(Vec2::new(hole.x, -hole.y), 3.1, 32);
    b.sawn("oak_field", OAK, &field, &[around], TOP, 0.04, 0, flat);
    let at = Transform::from_xyz(hole.x, 0.0, hole.y);
    let ring = washer(3.7, 2.75, 0.7, 0.2, 36);
    b.mesh(
        "plastic",
        CAP,
        &ring,
        at * Transform::from_xyz(0.0, high - 0.35, 0.0),
    );
    let lid = cylinder(2.85, 0.4, 0.1, 32);
    b.mesh(
        "plastic",
        CAP,
        &lid,
        at * Transform::from_xyz(0.0, high - 0.35, 0.0),
    );
    let tube = washer(3.2, 2.7, TOP + 0.6, 0.1, 32);
    b.mesh(
        "plastic",
        CAP,
        &tube,
        at * Transform::from_xyz(0.0, low - 0.5, 0.0),
    );
}

/// A square leg that gets slimmer toward the floor on its inner sides, on a brass glide.
fn leg(b: &mut Build, at: Vec3, height: f32) {
    let half = LEG / 2.0;
    b.solid(
        at + Vec3::new(-half, 0.0, -half),
        at + Vec3::new(half, height, half),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return;
    }
    let block = 10.0;
    b.board(
        "oak_frame",
        OAK,
        at + Vec3::new(-half, height - block, -half),
        at + Vec3::new(half, height + 0.1, half),
        0.3,
    );
    // The tapered part: the slab, squeezed toward its lower end.
    let length = height - block - 0.35;
    let mut mesh = slab(Vec3::new(half, length / 2.0, half), 0.3, 1, Vec2::ZERO, 0);
    for p in &mut mesh.positions {
        let t = 0.5 - p.y / length;
        let slim = 1.0 - 0.36 * t.clamp(0.0, 1.0);
        p.x *= slim;
        p.z *= slim;
    }
    let middle = at + Vec3::Y * (0.4 + length / 2.0);
    b.wood("oak_frame", OAK, &mesh, Transform::from_translation(middle));
    let glide = cylinder(1.1, 0.5, 0.18, 20);
    b.mesh("brass", BRASS, &glide, Transform::from_translation(at));
}

/// The block: two sides, bottom, back, and three drawers with wooden knobs. `x = 0` is its middle.
fn drawer_block(b: &mut Build, height: f32, depth: f32, open: f32) {
    let half = BLOCK / 2.0;
    let v = Vec3::new;
    let ground = GroundSurface::Hardwood;
    for side in [-1.0f32, 1.0] {
        let (a, c) = (side * half, side * (half - BOARD));
        b.board_with(
            "oak_frame",
            OAK,
            v(a.min(c), BLOCK_CLEAR, -depth),
            v(a.max(c), height + 0.1, depth),
            0.25,
            1,
            0,
        );
        // A raised panel on the outside.
        let (low, high) = (BLOCK_CLEAR + 5.0, height - 5.0);
        if b.visuals() {
            let size = Vec2::new(depth - 6.0, (high - low) / 2.0);
            let field = raised_field(size, 1.6, PANEL_RISE, 1, b.grain_offset());
            let at = Transform::from_xyz(side * half, (low + high) / 2.0, 0.0)
                .with_rotation(Quat::from_rotation_y(-side * std::f32::consts::FRAC_PI_2));
            b.mesh("oak_frame", OAK, &field, at);
        }
        for z in [-depth + 2.6, depth - 2.6] {
            leg_short(b, v(side * (half - 2.6), 0.0, z));
        }
        for y in [BLOCK_CLEAR + 1.0, height - 2.0] {
            let at = on_surface(v(side * half, y, -depth + 4.0), Vec3::X * side);
            plug(b, "oak_plugs", OAK_DARK, at, 0.5);
        }
    }
    let inner = half - BOARD;
    b.board(
        "oak_frame",
        OAK,
        v(-inner - 0.2, BLOCK_CLEAR + 0.1, -depth + 0.1),
        v(inner + 0.2, BLOCK_CLEAR + BOARD, depth),
        0.15,
    );
    b.board_with(
        "oak_frame",
        OAK,
        v(-inner - 0.2, BLOCK_CLEAR + 0.3, depth - 1.4),
        v(inner + 0.2, height, depth - 0.2),
        0.1,
        1,
        0,
    );
    b.solid(
        v(-half - PANEL_RISE / 2.0, BLOCK_CLEAR, -depth),
        v(half + PANEL_RISE / 2.0, height, depth),
        ground,
    );
    // Drawer fronts: two shallow ones over a deep one, each lying on the frame.
    let reveal = 0.25;
    let clear = height - BLOCK_CLEAR - BOARD;
    let shares = [0.44, 0.28, 0.28];
    let mut y = BLOCK_CLEAR + BOARD;
    for (row, share) in shares.into_iter().enumerate() {
        let tall = clear * share;
        let pull = if row == 1 { open.max(0.0) } else { 0.0 };
        let z = -depth + 0.15 - pull;
        let (min, max) = (
            v(-inner + reveal, y + reveal, z),
            v(inner - reveal, y + tall - reveal, z + 1.9),
        );
        b.board("oak_fronts", OAK_DARK, min, max, 0.4);
        if b.visuals() {
            let size = (max - min).xy() / 2.0 - Vec2::splat(1.6);
            let field = raised_field(size, 1.0, 0.3, 0, b.grain_offset());
            let middle = ((min + max) / 2.0).with_z(z);
            b.mesh(
                "oak_fronts",
                OAK_DARK,
                &field,
                Transform::from_translation(middle),
            );
        }
        if pull > 0.0 {
            b.solid(min, max, ground);
            for side in [-1.0f32, 1.0] {
                let (a, c) = (side * (inner - 1.0), side * (inner - 2.0));
                b.board(
                    "pine_boxes",
                    PINE,
                    v(a.min(c), y + 1.0, z + 1.8),
                    v(a.max(c), y + tall - 2.0, depth - 4.0),
                    0.1,
                );
            }
            b.board(
                "pine_boxes",
                PINE,
                v(-inner + 1.2, y + 1.2, z + 1.8),
                v(inner - 1.2, y + 1.8, depth - 4.0),
                0.05,
            );
        }
        let at = Transform::from_xyz(0.0, y + tall / 2.0, z - 0.28);
        knob(b, "oak_knobs", OAK, at, 1.7);
        y += tall;
        if row < 2 {
            b.board(
                "oak_frame",
                OAK,
                v(-inner - 0.1, y - 0.12, -depth + 0.4),
                v(inner + 0.1, y + 0.12, -depth + 6.0),
                0.05,
            );
        }
    }
    let lock = on_surface(v(0.0, height - 3.2, -depth + 0.15), Vec3::NEG_Z);
    if b.visuals() {
        b.mesh(
            "brass",
            BRASS,
            &washer(0.9, 0.3, 0.16, 0.05, 20),
            lock * out_of_front(),
        );
        screw(
            b,
            "steel",
            STEEL,
            lock * Transform::from_xyz(0.0, 0.0, 0.1),
            0.3,
        );
    }
}

fn leg_short(b: &mut Build, at: Vec3) {
    let half = Vec3::new(2.2, 0.0, 2.2);
    b.board(
        "oak_frame",
        OAK,
        at - half + Vec3::Y * 0.35,
        at + half + Vec3::Y * (BLOCK_CLEAR + 0.4),
        0.3,
    );
    b.solid(
        at - half,
        at + half + Vec3::Y * BLOCK_CLEAR,
        GroundSurface::Hardwood,
    );
    if b.visuals() {
        b.mesh(
            "brass",
            BRASS,
            &cylinder(1.1, 0.5, 0.18, 20),
            Transform::from_translation(at),
        );
    }
}
