//! The bench top, the cutting mat, the nook round it, and the turntable.

use super::Kit;
use super::light::WINDOW;
use super::shapes::{Dice, block, cylinder, lettering, splat, turned};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::Piece;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::loadout::{Decal, PaintJob, StripePattern};

/// Inside of the room the bench stands in: lowest and highest corner.
pub const NOOK: (Vec3, Vec3) = (
    Vec3::new(-112.0, -78.0, -60.0),
    Vec3::new(74.0, 135.0, 140.0),
);
/// Thickness of the walls.
pub(super) const WALL: f32 = 6.0;

/// The mat the turntable stands on: size and middle.
const MAT: Vec2 = Vec2::new(49.0, 33.0);
const MAT_CENTER: Vec3 = Vec3::new(0.0, 0.0, 1.5);
/// Top of the mat over the bench.
pub const MAT_TOP: f32 = 0.3;

const TOP_FRONT: f32 = 56.0;
const TOP_BACK: f32 = -60.0;

pub(super) fn tinted(kind: SurfaceKind, r: u8, g: u8, b: u8) -> Surface {
    Surface::tinted(kind, [r, g, b])
}

pub(super) fn add(kit: &mut Kit) {
    top(kit);
    mat(kit);
    nook(kit);
    pegboard(kit);
}

/// Shifts the texture, so that no two boards show the same grain.
fn shifted(mut mesh: MeshData, dice: &mut Dice) -> MeshData {
    let by = Vec2::new(dice.between(0.0, 64.0), dice.between(0.0, 64.0));
    for uv in &mut mesh.uvs {
        *uv += by;
    }
    mesh
}

fn top(kit: &mut Kit) {
    let mut dice = Dice::new(11);
    const BOARDS: usize = 7;
    let depth = (TOP_FRONT - TOP_BACK) / BOARDS as f32;
    let (left, right) = (NOOK.0.x - 1.0, NOOK.1.x + 1.0);
    for i in 0..BOARDS {
        let shade = dice.between(0.86, 1.0);
        let tone = |v: f32| (v * shade) as u8;
        let board = rounded_box(
            Vec3::new((right - left) / 2.0, 2.2, depth / 2.0 - 0.04),
            0.22,
            3,
        );
        let z = TOP_BACK + depth * (i as f32 + 0.5);
        kit.add(
            &shifted(board, &mut dice),
            tinted(
                SurfaceKind::OakVarnish,
                tone(255.0),
                tone(244.0),
                tone(230.0),
            ),
            Transform::from_xyz((left + right) / 2.0, -2.2, z),
        );
    }
    // Years of paint that missed.
    let colors = [
        [214, 38, 30],
        [250, 190, 40],
        [40, 110, 200],
        [240, 238, 230],
        [30, 150, 120],
        [255, 122, 26],
        [35, 34, 40],
    ];
    let mut spots = 0;
    while spots < 90 {
        // Most of it landed near the mat.
        let far = dice.roll().powi(2) * 60.0;
        let angle = dice.between(0.0, std::f32::consts::TAU);
        let p = Vec2::new(angle.cos() * (24.0 + far), angle.sin() * (17.0 + far * 0.5));
        let on_top = p.x.abs() < 70.0 && (TOP_BACK + 2.0..TOP_FRONT - 2.0).contains(&p.y);
        let on_mat = (p.x - MAT_CENTER.x).abs() < MAT.x / 2.0 + 0.6
            && (p.y - MAT_CENTER.z).abs() < MAT.y / 2.0 + 0.6;
        if !on_top || on_mat {
            continue;
        }
        spots += 1;
        let color = colors[(dice.roll() * colors.len() as f32) as usize % colors.len()];
        let radius = 0.07 + 0.55 * dice.roll().powi(3);
        let drop = splat(radius, 0.012 + radius * 0.035, &mut dice);
        let at = Transform::from_xyz(p.x, 0.0, p.y)
            .with_rotation(Quat::from_rotation_y(angle * 7.0))
            .with_scale(Vec3::new(1.0 + dice.roll() * 0.5, 1.0, 1.0));
        kit.add(&drop, Surface::tinted(SurfaceKind::ColorPlastic, color), at);
    }
}

/// A self-healing cutting mat with a printed grid. The print is real, a tenth of a millimetre high.
fn mat(kit: &mut Kit) {
    let green = tinted(SurfaceKind::ColorPlastic, 20, 74, 66);
    let print = tinted(SurfaceKind::PaintedWood, 196, 214, 178);
    let base = rounded_box(Vec3::new(MAT.x / 2.0, MAT_TOP / 2.0, MAT.y / 2.0), 0.1, 3);
    let on_mat = Transform::from_translation(MAT_CENTER + Vec3::Y * MAT_TOP);
    kit.add(
        &base,
        green,
        Transform::from_translation(MAT_CENTER + Vec3::Y * MAT_TOP / 2.0),
    );
    const RAISED: f32 = 0.012;
    let (half_x, half_z) = (20.0, 13.5);
    let mut line = |center: Vec2, half: Vec2| {
        let bar = rounded_box(Vec3::new(half.x, RAISED / 2.0, half.y), 0.0, 1);
        let at = on_mat * Transform::from_xyz(center.x, RAISED / 2.0, center.y);
        kit.add(&bar, print, at);
    };
    let width = |i: i32| if i % 5 == 0 { 0.055 } else { 0.018 };
    for x in -20..=20 {
        line(Vec2::new(x as f32, 0.0), Vec2::new(width(x), half_z));
    }
    // The grid lines along X sit half a centimetre off, so that both ends are whole.
    for i in 0..=27 {
        let z = i as f32 - half_z;
        line(Vec2::new(0.0, z), Vec2::new(half_x, width(i)));
    }
    // A short scale outside the grid.
    for i in 0..=80 {
        let long = if i % 10 == 0 {
            0.5
        } else if i % 2 == 0 {
            0.3
        } else {
            0.18
        };
        let x = i as f32 * 0.5 - half_x;
        line(
            Vec2::new(x, half_z + 0.25 + long / 2.0),
            Vec2::new(0.02, long / 2.0),
        );
        line(
            Vec2::new(x, -half_z - 0.25 - long / 2.0),
            Vec2::new(0.02, long / 2.0),
        );
    }
    for i in 0..=8 {
        let text = lettering(&(i * 5).to_string(), 0.55, 0.075, RAISED);
        let x = i as f32 * 5.0 - half_x + 0.1;
        kit.add(
            &text,
            print,
            on_mat * Transform::from_xyz(x, 0.0, half_z + 1.55),
        );
        kit.add(
            &text,
            print,
            on_mat * Transform::from_xyz(x, 0.0, -half_z - 0.95),
        );
    }
}

/// A box between two corners.
pub(super) fn slab(kit: &mut Kit, low: Vec3, high: Vec3, surface: impl Into<Surface>) {
    let half = (high - low) / 2.0;
    kit.add(
        &rounded_box(half, 0.15, 2),
        surface,
        Transform::from_translation((low + high) / 2.0),
    );
}

/// Walls that let light in through the window and nowhere else. They are dark, and so is the wooden
/// ceiling: glossy paint shows what stands round it, and only against the dark is red really red.
fn nook(kit: &mut Kit) {
    let (low, high) = NOOK;
    let paint = tinted(SurfaceKind::WallPaint, 40, 66, 78);
    // Every wall runs past the corners.
    let past = WALL;
    let v = Vec3::new;
    slab(
        kit,
        v(low.x - past, low.y - past, low.z - WALL),
        v(high.x + past, high.y + past, low.z),
        paint,
    );
    slab(
        kit,
        v(low.x - past, low.y - past, high.z),
        v(high.x + past, high.y + past, high.z + WALL),
        paint,
    );
    slab(
        kit,
        v(low.x - WALL, low.y - past, low.z - past),
        v(low.x, high.y + past, high.z + past),
        paint,
    );
    slab(
        kit,
        v(low.x - past, high.y, low.z - past),
        v(high.x + past, high.y + WALL, high.z + past),
        tinted(SurfaceKind::WalnutDark, 190, 170, 160),
    );
    slab(
        kit,
        v(low.x - past, low.y - WALL, low.z - past),
        v(high.x + past, low.y, high.z + past),
        tinted(SurfaceKind::WalnutDark, 255, 255, 255),
    );
    // The wall with the window, in four pieces.
    let (c, h) = (WINDOW.center, WINDOW.half);
    let (x0, x1) = (high.x, high.x + WALL);
    let (z0, z1) = (c.z - h.x, c.z + h.x);
    let (y0, y1) = (c.y - h.y, c.y + h.y);
    slab(
        kit,
        v(x0, low.y - past, low.z - past),
        v(x1, y0, high.z + past),
        paint,
    );
    slab(
        kit,
        v(x0, y1, low.z - past),
        v(x1, high.y + past, high.z + past),
        paint,
    );
    slab(
        kit,
        v(x0, y0 - 3.0, low.z - past),
        v(x1, y1 + 3.0, z0),
        paint,
    );
    slab(
        kit,
        v(x0, y0 - 3.0, z1),
        v(x1, y1 + 3.0, high.z + past),
        paint,
    );
}

fn pegboard(kit: &mut Kit) {
    let (low, high) = (Vec2::new(-78.0, 5.0), Vec2::new(46.0, 86.0));
    let z = NOOK.0.z;
    let board = tinted(SurfaceKind::PaintedWood, 206, 176, 132);
    slab(
        kit,
        Vec3::new(low.x, low.y, z),
        Vec3::new(high.x, high.y, z + 0.9),
        board,
    );
    let rail = tinted(SurfaceKind::OakVarnish, 210, 196, 180);
    for y in [low.y - 1.2, high.y + 1.2] {
        slab(
            kit,
            Vec3::new(low.x - 2.0, y - 1.4, z),
            Vec3::new(high.x + 2.0, y + 1.4, z + 1.8),
            rail,
        );
    }
    // Holes: dark discs are cheaper than cutting a thousand of them.
    let hole = disc(0.3, 10);
    let black = Surface::from(SurfaceKind::BlackPlastic);
    let upright = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut x = low.x + 1.8;
    while x < high.x - 1.0 {
        let mut y = low.y + 1.8;
        while y < high.y - 1.0 {
            kit.add(
                &hole,
                black,
                Transform::from_xyz(x, y, z + 0.912).with_rotation(upright),
            );
            y += 2.54;
        }
        x += 2.54;
    }
}

/// A flat disc facing up.
fn disc(radius: f32, segments: u32) -> MeshData {
    let mut out = MeshData::default();
    let middle = out.vertex(Vec3::ZERO, Vec3::Y, Vec2::ZERO);
    for s in 0..=segments {
        let (sin, cos) = (s as f32 / segments as f32 * std::f32::consts::TAU).sin_cos();
        let p = Vec3::new(cos * radius, 0.0, -sin * radius);
        out.vertex(p, Vec3::Y, Vec2::new(p.x, p.z));
    }
    for s in 0..segments {
        out.triangle(middle, middle + 1 + s, middle + 2 + s);
    }
    out
}

/// Piano black for the platter: no flakes, a full clear coat.
pub fn lacquer() -> PaintJob {
    PaintJob {
        base: [9, 9, 12],
        accent: [9, 9, 12],
        flake: 0,
        roughness: 70,
        clearcoat: 255,
        weathering: 0,
        stripes: StripePattern::None,
        number: 0,
        decals: [Decal::default(); 4],
    }
}

/// Radius and height of the turntable. Cars stand on `y = `[`TABLE_HEIGHT`].
pub const TABLE_RADIUS: f32 = 9.0;
pub const TABLE_HEIGHT: f32 = 1.5;

/// The platter the car stands on: turns round `+Y`. Stands on the mat. Its middle is `BodyPaint`, to be
/// painted in [`lacquer`].
pub fn turntable() -> Piece {
    let mut kit = Kit::default();
    let steel = Surface::from(SurfaceKind::BrushedSteel);
    let (r, h) = (TABLE_RADIUS, TABLE_HEIGHT);
    let base = turned(
        &[
            (0.0, MAT_TOP),
            (r - 1.3, MAT_TOP),
            (r - 1.2, MAT_TOP + 0.1),
            (r - 1.2, MAT_TOP + 0.45),
            (0.0, MAT_TOP + 0.45),
        ],
        96,
    );
    kit.add(
        &base,
        Surface::from(SurfaceKind::BlackPlastic),
        Transform::IDENTITY,
    );
    let foot = MAT_TOP + 0.42;
    let platter = turned(
        &[
            (r - 1.6, foot),
            (r - 0.22, foot),
            (r - 0.06, foot + 0.06),
            (r, foot + 0.2),
            (r, h - 0.16),
            (r - 0.05, h - 0.04),
            (r - 0.16, h),
            (r - 1.05, h),
            (r - 1.1, h - 0.05),
            (r - 1.1, h - 0.14),
        ],
        160,
    );
    kit.add(&platter, steel, Transform::IDENTITY);
    // The middle is black lacquer: the car sees itself in it.
    let inlay = turned(
        &[(r - 1.1, h - 0.06), (r - 1.16, h - 0.02), (0.0, h - 0.02)],
        128,
    );
    kit.add(
        &inlay,
        Surface::from(SurfaceKind::BodyPaint),
        Transform::IDENTITY,
    );
    let ring = turned(
        &[
            (r + 0.02, foot + 0.24),
            (r + 0.09, foot + 0.28),
            (r + 0.09, h - 0.28),
            (r + 0.02, h - 0.24),
        ],
        160,
    );
    kit.add(
        &ring,
        Surface::tinted(SurfaceKind::EnamelMetal, [255, 122, 26]),
        Transform::IDENTITY,
    );
    // A scale round the rim, like on a theodolite.
    let ink = Surface::from(SurfaceKind::BlackPlastic);
    for i in 0..72 {
        let long = if i % 6 == 0 {
            0.62
        } else if i % 2 == 0 {
            0.36
        } else {
            0.22
        };
        let tick = rounded_box(Vec3::new(long / 2.0, 0.006, 0.02), 0.0, 1);
        let turn = Quat::from_rotation_y(i as f32 / 72.0 * std::f32::consts::TAU);
        let at = turn * Vec3::new(r - 0.2 - long / 2.0, h + 0.004, 0.0);
        kit.add(
            &tick,
            ink,
            Transform::from_translation(at).with_rotation(turn),
        );
    }
    // Knurled edge under the ring to turn it by hand.
    let rib = rounded_box(Vec3::new(0.05, 0.1, 0.06), 0.03, 1);
    for i in 0..180 {
        let turn = Quat::from_rotation_y(i as f32 / 180.0 * std::f32::consts::TAU);
        let at = turn * Vec3::new(r - 0.02, foot + 0.12, 0.0);
        kit.add(
            &rib,
            steel,
            Transform::from_translation(at).with_rotation(turn),
        );
    }
    kit.into_piece("Turntable")
}

/// A round pad of black rubber with a steel edge: the chosen motor stands on it.
pub(super) fn pad(kit: &mut Kit, at: Vec3, radius: f32) {
    let at = Transform::from_translation(at);
    kit.add(
        &cylinder(radius, 0.34, 0.08, 64),
        Surface::from(SurfaceKind::BrushedSteel),
        at,
    );
    kit.add(
        &cylinder(radius - 0.28, 0.4, 0.04, 64),
        Surface::tinted(SurfaceKind::SneakerRubber, [52, 54, 60]),
        at,
    );
}

/// A shallow wooden tray with round corners, open at the top. `size` is the outside.
pub(super) fn tray(kit: &mut Kit, size: Vec3, surface: Surface, at: Transform) {
    let wall = 0.45;
    let mut add = |size: Vec3, x: f32, z: f32| {
        kit.add(
            &block(size, 0.1),
            surface,
            at * Transform::from_xyz(x, 0.0, z),
        );
    };
    add(Vec3::new(size.x, 0.35, size.z), 0.0, 0.0);
    let (dx, dz) = ((size.x - wall) / 2.0, (size.z - wall) / 2.0);
    for side in [-1.0, 1.0] {
        add(Vec3::new(size.x, size.y, wall), 0.0, side * dz);
        add(Vec3::new(wall, size.y, size.z - wall * 1.5), side * dx, 0.0);
    }
}
