//! Things that hold toys: milky storage bins with coloured lids, and the yellow toy chest.

use super::hardware::{STEEL, on_surface, strap};
use super::kit::{Build, Facing};
use super::motif::rocket;
use super::shapes::{ball, extrude, loft, raised_field, rect, rounded_rect, spline, walked};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const MILKY: Surface = Surface::new(SurfaceKind::StorageBin);
const CLIP: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [226, 226, 220]);
const YELLOW: Surface = Surface::tinted(SurfaceKind::PaintedWood, [236, 178, 62]);
const CREAM: Surface = Surface::tinted(SurfaceKind::PaintedWood, [244, 236, 214]);
const RED: Surface = Surface::tinted(SurfaceKind::PaintedWood, [206, 70, 48]);
const ROPE: Surface = Surface::tinted(SurfaceKind::Canvas, [214, 190, 148]);

const LID: f32 = 1.7;
/// The body is this much smaller than the lid on each side at the top, and at the bottom.
const UNDER_LID: f32 = 0.7;
const TAPER: f32 = 2.4;
const WALL: f32 = 0.28;
/// Size on the chest of one unit of the rocket's outlines.
const ROCKET: f32 = 9.0;

#[derive(Clone, Copy, Debug)]
pub struct BinSpec {
    /// Size with the lid on. Bins of one size stack: the lid is flat and can be driven on.
    pub size: Vec3,
    pub lid: [u8; 3],
}

impl Default for BinSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(48.0, 22.0, 60.0),
            lid: [44, 118, 190],
        }
    }
}

/// A storage bin of milky plastic with ribs, a lid and two clips.
pub fn storage_bin(spec: &BinSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xB1B1);
    let half = spec.size / 2.0;
    let plan = Vec2::new(half.x, half.z);
    let under = spec.size.y - LID;
    let ground = GroundSurface::HardPlastic;
    let mut points = Vec::new();
    for (y, by) in [(0.0, TAPER), (under + 0.1, UNDER_LID)] {
        for p in rounded_rect(plan - Vec2::splat(by), 5.0, 2) {
            points.push(Vec3::new(p.x, y, p.y));
        }
    }
    b.hull(points, ground);
    b.solid(
        Vec3::new(-half.x, under, -half.z),
        half.with_y(spec.size.y),
        ground,
    );
    if b.visuals() {
        bin_body(&mut b, plan, under);
        bin_lid(&mut b, plan, spec.size.y, spec.lid);
    }
    b.finish()
}

/// Points around the bin: straight sides with ribs that step out by `rib`, and round corners.
fn ribbed(half: Vec2, radius: f32, rib: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let corners = [
        (Vec2::new(1.0, 1.0), 0.0f32),
        (Vec2::new(-1.0, 1.0), FRAC_PI_2),
        (Vec2::new(-1.0, -1.0), PI),
        (Vec2::new(1.0, -1.0), 1.5 * PI),
    ];
    for (k, (sign, from)) in corners.into_iter().enumerate() {
        let center = sign * (half - Vec2::splat(radius));
        for i in 0..=5 {
            let angle = from + FRAC_PI_2 * i as f32 / 5.0;
            out.push(center + Vec2::from_angle(angle) * radius);
        }
        // The side that follows this corner, going around from +X toward +Y.
        let next = corners[(k + 1) % 4].0 * (half - Vec2::splat(radius));
        let normal = Vec2::from_angle(from + FRAC_PI_2);
        let ribs = 7;
        for r in 0..ribs {
            for (t, lift) in [(0.24, 0.0), (0.34, 1.0), (0.66, 1.0), (0.76, 0.0)] {
                let along = center.lerp(next, (r as f32 + t) / ribs as f32);
                out.push(along + normal * (radius + rib * lift));
            }
        }
    }
    out
}

fn bin_body(b: &mut Build, plan: Vec2, top: f32) {
    let radius = 5.5;
    // Rows from the inside bottom over the rim down the outside: inset of the wall, height, ribs.
    let outer = |y: f32| TAPER + (UNDER_LID - TAPER) * (y / top);
    let ribs =
        |y: f32| 0.55 * ((y - 2.5) / 2.0).clamp(0.0, 1.0) * ((top - 4.2 - y) / 2.0).clamp(0.0, 1.0);
    let heights = [0.9, 2.5, 4.5, top * 0.5, top - 6.2, top - 4.2, top - 2.8];
    let mut rows: Vec<(f32, f32, f32)> = Vec::new();
    for y in heights {
        // Flatter ribs inside, or they come through the wall where the ribs run out.
        rows.push((outer(y) + WALL, y, ribs(y) * 0.8));
    }
    let rim = outer(top);
    rows.extend([
        (rim + WALL, top, 0.0),
        (rim + WALL, top, 0.0),
        (rim, top, 0.0),
    ]);
    // A lip below the rim that the lid snaps over.
    rows.extend([
        (rim, top, 0.0),
        (rim, top - 2.2, 0.0),
        (rim, top - 2.2, 0.0),
    ]);
    rows.extend([(rim + 0.45, top - 2.6, 0.0), (rim + 0.45, top - 2.6, 0.0)]);
    for y in heights.iter().rev() {
        if *y < top - 2.8 {
            rows.push((outer(*y), *y, ribs(*y)));
        }
    }
    rows.extend([(TAPER + 0.1, 0.35, 0.0), (TAPER + 0.6, 0.0, 0.0)]);
    // A skin runs up on its outside.
    rows.reverse();
    let base = ribbed(plan, radius, 0.0);
    let around = walked(&base);
    let rings: Vec<Vec<Vec3>> = rows
        .iter()
        .map(|&(inset, y, rib)| {
            ribbed(plan - Vec2::splat(inset), radius, rib)
                .into_iter()
                .map(|p| Vec3::new(p.x, y, p.y))
                .collect()
        })
        .collect();
    let skin = loft(&rings, |k, p| Vec2::new(around[k], p.y));
    b.mesh("bins", MILKY, &skin, Transform::IDENTITY);
    let inside = plan - Vec2::splat(TAPER + 0.2);
    let plate = extrude(&rounded_rect(inside, radius, 5), 0.95, 0.05, 0, Vec2::ZERO);
    let flat = Transform::from_xyz(0.0, 0.48, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    b.mesh("bins", MILKY, &plate, flat);
}

fn bin_lid(b: &mut Build, plan: Vec2, top: f32, color: [u8; 3]) {
    let lid = Surface::tinted(SurfaceKind::ColorPlastic, color);
    let flat =
        |y: f32| Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let plate = extrude(&rounded_rect(plan, 6.0, 7), LID, 0.5, 0, Vec2::ZERO);
    b.mesh("lids", lid, &plate, flat(top - LID / 2.0 - 0.06));
    // A raised field and stiffening ribs, low enough to roll over without a bump.
    let field = extrude(
        &rounded_rect(plan - Vec2::splat(4.2), 3.0, 5),
        0.1,
        0.04,
        0,
        Vec2::ZERO,
    );
    b.mesh("lids", lid, &field, flat(top - 0.055));
    for k in -3..=3 {
        let z = k as f32 * (plan.y - 7.0) / 3.5;
        let rib = extrude(
            &rounded_rect(Vec2::new(plan.x - 7.0, 0.8), 0.78, 6),
            0.08,
            0.03,
            0,
            Vec2::ZERO,
        );
        let at = Transform::from_xyz(0.0, 0.0, z) * flat(top - 0.01);
        b.mesh("lids", lid, &rib, at);
    }
    // Clips on the two ends: they hinge on the rim and hook over the lid.
    let side = [
        Vec2::new(0.25, 0.1),
        Vec2::new(-1.4, 0.1),
        Vec2::new(-1.4, -0.35),
        Vec2::new(0.0, -0.35),
        Vec2::new(-0.35, -4.4),
        Vec2::new(-0.2, -5.6),
        Vec2::new(0.35, -6.1),
        Vec2::new(0.75, -5.9),
        Vec2::new(0.35, -4.6),
        Vec2::new(0.62, -0.5),
    ];
    let clip = extrude(&side, 11.0, 0.12, 1, Vec2::ZERO);
    for sign in [-1.0f32, 1.0] {
        let turn = if sign > 0.0 { 0.0 } else { PI };
        let at = Transform::from_xyz(sign * plan.x, top - 0.06, 0.0)
            .with_rotation(Quat::from_rotation_y(turn));
        b.mesh("clips", CLIP, &clip, at);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ToyChestSpec {
    pub size: Vec3,
    pub facing: Facing,
}

impl Default for ToyChestSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(62.0, 40.0, 40.0),
            facing: Facing::South,
        }
    }
}

/// A painted toy chest with a flat lid, a rocket on its front, rope handles and strap hinges.
pub fn toy_chest(spec: &ToyChestSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0x70C4_E570);
    let half = size / 2.0;
    let wood = GroundSurface::Hardwood;
    let v = Vec3::new;
    let lid = 2.6;
    b.solid(v(-half.x, 0.0, -half.z), v(half.x, size.y, half.z), wood);
    if !b.visuals() {
        return spec.facing.apply(b.finish());
    }
    let under = size.y - lid;
    b.board(
        "lid",
        RED,
        v(-half.x, under, -half.z),
        v(half.x, size.y, half.z),
        0.8,
    );
    // The box is set back behind the lid; every side is a frame around a raised panel.
    let (w, d) = (half.x - 1.4, half.z - 1.4);
    let low = 3.0;
    let tall = under - low - 0.35;
    let board = 2.0;
    for (at, turn, reach) in [
        (v(0.0, low, -d), 0.0, w),
        (v(0.0, low, d), PI, w),
        (v(w, low, 0.0), -FRAC_PI_2, d - board + 0.02),
        (v(-w, low, 0.0), FRAC_PI_2, d - board + 0.02),
    ] {
        let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        b.within(place, |b| chest_side(b, Vec2::new(reach, tall), board));
    }
    b.board(
        "chest",
        YELLOW,
        v(-w + 0.4, low + 0.3, -d + 0.4),
        v(w - 0.4, low + 1.8, d - 0.4),
        0.05,
    );
    // Plinth with a chamfer, brass corners on the lid.
    for (min, max) in [
        (v(-w - 0.9, 0.0, -d - 0.9), v(w + 0.9, low + 1.0, -d + 1.0)),
        (v(-w - 0.9, 0.0, d - 1.0), v(w + 0.9, low + 1.0, d + 0.9)),
        (v(-w - 0.88, 0.02, -d), v(-w + 1.0, low + 0.98, d)),
        (v(w - 1.0, 0.02, -d), v(w + 0.88, low + 0.98, d)),
    ] {
        b.board("lid", RED, min, max, 0.5);
    }
    b.within(
        Transform::from_xyz(0.0, low + tall / 2.0, -d - 0.02),
        rocket_badge,
    );
    for x in [-half.x * 0.6, half.x * 0.6] {
        let at = on_surface(v(x, under - 4.0, d), Vec3::Z)
            * Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2));
        strap(&mut b, "steel", STEEL, at, Vec2::new(4.2, 1.1));
    }
    for side in [-1.0f32, 1.0] {
        rope_handle(&mut b, v(side * w, low + tall * 0.66, 0.0), side);
    }
    spec.facing.apply(b.finish())
}

/// One side of the chest: stiles and rails around a raised panel. The face is at `z = 0`.
fn chest_side(b: &mut Build, size: Vec2, board: f32) {
    let frame = 6.0;
    let outline = rect(Vec2::new(-size.x, 0.0), size);
    let hole = rect(
        Vec2::new(frame - size.x, frame),
        Vec2::new(size.x - frame, size.y - frame),
    );
    let half = Vec2::new(size.x - frame, size.y / 2.0 - frame);
    let middle = Transform::from_xyz(0.0, 0.0, board / 2.0);
    b.sawn("chest", YELLOW, &outline, &[hole], board, 0.35, 0, middle);
    let panel = (
        Vec3::new(-half.x - 0.4, frame - 0.4, 0.9),
        Vec3::new(half.x + 0.4, size.y - frame + 0.4, 1.5),
    );
    b.board("chest", YELLOW, panel.0, panel.1, 0.03);
    let field = raised_field(half - Vec2::splat(1.0), 2.4, 0.75, 0, b.grain_offset());
    b.mesh(
        "chest",
        YELLOW,
        &field,
        Transform::from_xyz(0.0, size.y / 2.0, 0.92),
    );
}

/// A rocket cut from thin wood, glued on the front panel, with stars around it.
fn rocket_badge(b: &mut Build) {
    let tilt = Transform::from_rotation(Quat::from_rotation_z(0.3));
    b.within(tilt, |b| {
        for (layer, color, shape) in rocket() {
            let shape: Vec<Vec2> = shape.iter().map(|p| *p * ROCKET).collect();
            let paint = Surface::tinted(SurfaceKind::PaintedWood, color);
            let at = Transform::from_xyz(0.0, 1.2, -0.1 - 0.16 * layer as f32);
            b.sawn("badge", paint, &shape, &[], 0.5, 0.08, 1, at);
        }
    });
    for (x, y, r) in [
        (15.0, 5.0, 1.8),
        (-13.5, -5.4, 1.5),
        (18.5, -5.0, 1.2),
        (-17.5, 4.6, 1.1),
    ] {
        let star: Vec<Vec2> = (0..10)
            .map(|i| {
                let r = if i % 2 == 0 { r } else { r * 0.45 };
                Vec2::from_angle(FRAC_PI_2 + TAU * i as f32 / 10.0) * r
            })
            .collect();
        b.sawn(
            "badge",
            CREAM,
            &star,
            &[],
            0.5,
            0.1,
            0,
            Transform::from_xyz(x, y, -0.1),
        );
    }
}

/// A loop of rope through two holes, with a knot at each.
fn rope_handle(b: &mut Build, at: Vec3, side: f32) {
    let out = |x: f32, y: f32, z: f32| at + Vec3::new(side * x, y, z);
    let path = [
        out(0.9, -0.2, -6.0),
        out(1.35, -2.2, -4.6),
        out(1.7, -4.0, -2.4),
        out(1.8, -4.6, 0.0),
        out(1.7, -4.0, 2.4),
        out(1.35, -2.2, 4.6),
        out(0.9, -0.2, 6.0),
    ];
    // Three strands twisted around each other.
    let middle = spline(&path, 7);
    for strand in 0..3 {
        let twisted: Vec<Vec3> = middle
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let angle = k as f32 * 0.42 + strand as f32 * TAU / 3.0;
                *p + Vec3::new(angle.cos() * 0.27, angle.sin() * 0.27, 0.0)
            })
            .collect();
        b.wire("rope", ROPE, &twisted, 0.34, 7);
    }
    for z in [-6.0f32, 6.0] {
        let knot = ball(1.0, 14, 10);
        b.mesh(
            "rope",
            ROPE,
            &knot,
            Transform::from_translation(out(0.6, 0.0, z)),
        );
    }
}
