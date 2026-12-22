//! The desk chair: painted wood with turned, splayed legs, stretchers, a saddle seat of bare oak and a
//! spindle back.

use super::hardware::{on_surface, plug};
use super::kit::{Build, Facing};
use super::shapes::{loft, sheet, squircle};
use super::turnery::{spindle, stretcher, turned_leg};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const PAINT: Surface = Surface::tinted(SurfaceKind::PaintedWood, [62, 126, 122]);
const SEAT: Surface = Surface::tinted(SurfaceKind::OakVarnish, [244, 232, 214]);
const PLUG: Surface = Surface::tinted(SurfaceKind::WalnutDark, [230, 214, 200]);

const SEAT_THICK: f32 = 3.6;
/// Depth of the hollow somebody sits in.
const HOLLOW: f32 = 1.1;
const LEG: f32 = 2.2;
const SPINDLES: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct ChairSpec {
    pub size: Vec3,
    /// Height of the rim of the seat.
    pub seat: f32,
    /// The way somebody on the chair looks.
    pub facing: Facing,
}

impl Default for ChairSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(44.0, 88.0, 44.0),
            seat: 45.0,
            facing: Facing::West,
        }
    }
}

pub fn chair(spec: &ChairSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0x0C4A_1700);
    let half = size / 2.0;
    seat(&mut b, spec.seat, Vec2::new(half.x - 0.6, half.z - 1.4));
    legs(&mut b, spec.seat, half);
    back(&mut b, spec.seat, size);
    spec.facing.apply(b.finish())
}

/// Height of the seat's top under its rim: a hollow for each leg and one behind them.
fn hollow(x: f32, z: f32) -> f32 {
    // `x` and `z` run from -1 to 1 over the seat, the front is at -1.
    let r = (x * x * 1.05 + z * z).min(1.0);
    let bowl = (1.0 - r).powf(0.8);
    let ridge = (-(x * 5.0).powi(2)).exp() * (0.45 - z * 0.55).clamp(0.0, 1.0) * 0.55;
    HOLLOW * (bowl - ridge).max(0.0)
}

fn seat(b: &mut Build, top: f32, half: Vec2) {
    let depth = |p: Vec2| hollow(p.x / half.x, p.y / half.y);
    let ring = |count: usize, inset: f32, scale: f32, y: &dyn Fn(Vec2) -> f32| -> Vec<Vec3> {
        squircle(half - Vec2::splat(inset), 4.2, count)
            .into_iter()
            .map(|p| {
                // Slightly narrower toward the back.
                let slim = 1.0 - 0.05 * (p.y / half.y + 1.0);
                let p = Vec2::new(p.x * slim, p.y) * scale;
                Vec3::new(p.x, y(p), p.y)
            })
            .collect()
    };
    // The top, from the rim (0) to the middle (1).
    let saddle = |count: usize, share: f32| {
        ring(count, 1.3, 1.0 - share, &|p| {
            top - depth(p) * (share * 4.0).min(1.0)
        })
    };
    let low = top - SEAT_THICK;
    if b.visuals() {
        let mut rings = Vec::new();
        for scale in [0.0, 0.5, 1.0, 1.0] {
            rings.push(ring(56, 3.4, scale, &|_| low));
        }
        // The lower edge is planed away at an angle, which makes the seat look thin.
        rings.push(ring(56, 0.6, 1.0, &|_| top - 1.5));
        rings.push(ring(56, 0.6, 1.0, &|_| top - 1.5));
        for k in 0..=5 {
            let (sin, cos) = (k as f32 / 5.0 * std::f32::consts::FRAC_PI_2).sin_cos();
            rings.push(ring(56, 0.6 + 0.7 * (1.0 - cos), 1.0, &|_| {
                top - 0.7 + 0.7 * sin
            }));
        }
        rings.extend((1..=14).map(|k| saddle(56, k as f32 / 14.0)));
        let mesh = loft(&rings, |_, p| Vec2::new(p.x + p.y * 0.4, p.z));
        b.wood("seat", SEAT, &mesh, Transform::IDENTITY);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
            let at = Vec2::new(x * half.x * 0.7, z * half.y * 0.7);
            let face = Vec3::new(at.x, top - depth(at) - 0.02, at.y);
            plug(b, "plugs", PLUG, on_surface(face, Vec3::Y), 1.1);
        }
    }
    // The solid: exact triangles for the hollow, a hull under them for the sides.
    const AROUND: usize = 28;
    const INWARD: usize = 10;
    let wood = GroundSurface::Hardwood;
    let mut positions = ring(AROUND, 0.7, 1.0, &|_| top - 0.3);
    for k in 0..=INWARD {
        positions.extend(saddle(AROUND, k as f32 / INWARD as f32));
    }
    let mut triangles = Vec::new();
    for j in 0..=INWARD {
        for i in 0..AROUND {
            let [a, c] = [i, (i + 1) % AROUND].map(|i| (j * AROUND + i) as u32);
            let inner = AROUND as u32;
            triangles.push([a, a + inner, c]);
            triangles.push([c, a + inner, c + inner]);
        }
    }
    b.solid_mesh(positions, triangles, wood);
    let mut slab = ring(16, 0.7, 1.0, &|_| top - HOLLOW - 0.05);
    slab.extend(ring(16, 3.4, 1.0, &|_| low));
    b.hull(slab, wood);
}

/// Four splayed legs with an H of stretchers between them, and one across the front.
fn legs(b: &mut Build, seat: f32, half: Vec3) {
    let top = seat - SEAT_THICK + 1.0;
    let foot = Vec2::new(half.x - LEG * 0.6, half.z - LEG * 0.6);
    let head = Vec2::new(half.x * 0.7, half.z * 0.7);
    let point = |sx: f32, sz: f32, y: f32| {
        let at = foot.lerp(head, y / top);
        Vec3::new(sx * at.x, y, sz * at.y)
    };
    let between = |a: Vec3, c: Vec3| {
        Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(
            Vec3::Y,
            (c - a).normalize_or(Vec3::Y),
        ))
    };
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
        let (a, c) = (point(sx, sz, 0.05), point(sx, sz, top));
        let length = a.distance(c);
        b.turned("frame", PAINT, &turned_leg(length, LEG), 22, between(a, c));
        let middle = between((a + c) / 2.0, c);
        b.solid_rod(LEG * 0.85, length, middle, GroundSurface::Hardwood);
    }
    let bar = |b: &mut Build, a: Vec3, c: Vec3, radius: f32| {
        let length = a.distance(c);
        b.turned(
            "frame",
            PAINT,
            &stretcher(length, radius),
            16,
            between(a, c),
        );
        let middle = between((a + c) / 2.0, c);
        b.solid_rod(radius * 0.8, length, middle, GroundSurface::Hardwood);
    };
    let (low, high) = (14.0, 21.0);
    for sx in [-1.0f32, 1.0] {
        bar(b, point(sx, -1.0, low), point(sx, 1.0, low), 1.35);
    }
    let across = |sx: f32| (point(sx, -1.0, low) + point(sx, 1.0, low)) / 2.0;
    bar(b, across(-1.0), across(1.0), 1.35);
    bar(b, point(-1.0, -1.0, high), point(1.0, -1.0, high), 1.35);
}

/// Two posts and spindles that lean back into a curved crest rail.
fn back(b: &mut Build, seat: f32, size: Vec3) {
    let half = size / 2.0;
    let crest = 8.0;
    let (low, high) = (seat - 1.6, size.y - crest + 0.7);
    let (z_low, z_high) = (half.z - 6.0, half.z - 1.9);
    // The crest rail bends around the sitter; everything below follows it.
    let bow = |x: f32| -2.6 * (x / half.x).powi(2);
    let line = |x: f32| {
        let a = Vec3::new(x * 0.9, low, z_low + bow(x) * 0.8);
        let c = Vec3::new(x, high, z_high + bow(x));
        (a, c)
    };
    let rod = |a: Vec3, c: Vec3| {
        Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(
            Vec3::Y,
            (c - a).normalize_or(Vec3::Y),
        ))
    };
    for k in 0..SPINDLES + 2 {
        let t = k as f32 / (SPINDLES + 1) as f32 * 2.0 - 1.0;
        let (a, c) = line(t * (half.x - 4.4));
        let post = k == 0 || k == SPINDLES + 1;
        let profile = spindle(a.distance(c), if post { 1.75 } else { 1.05 });
        b.turned(
            "frame",
            PAINT,
            &profile,
            if post { 20 } else { 14 },
            rod(a, c),
        );
    }
    if b.visuals() {
        let wide = 2.0 * half.x - 2.0;
        let y = size.y - crest;
        // Up is the first direction and along the rail the second, so the grain follows the rail.
        let mesh = sheet(6, 28, 1.9, Vec2::new(crest, wide), |u, v| {
            let x = (v - 0.5) * wide;
            // Rounded ears and a low arch along the top.
            let arch = 1.0 - (x / (wide / 2.0)).powi(4);
            let tall = crest * (0.72 + 0.28 * arch.max(0.0));
            // The rail is centred on the ends of the spindles.
            Vec3::new(x, y + u * tall, z_high + bow(x) + u * 0.7)
        });
        b.wood("frame", PAINT, &mesh, Transform::IDENTITY);
    }
    // One leaning board stands for the whole back: at the seat as narrow as the row of spindles.
    let outer = |high: bool| {
        let (a, c) = line(half.x - 4.4);
        if high { c.x + 2.4 } else { a.x + 1.2 }
    };
    let mut points = Vec::new();
    for (x, y, z) in [
        (outer(false), seat - 0.5, z_low - 1.6),
        (outer(true), size.y - 0.4, z_high - 0.6),
    ] {
        for (side, deep) in [(-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2), (1.0, 1.2f32)] {
            points.push(Vec3::new(side * x, y, z + deep));
        }
    }
    b.hull(points, GroundSurface::Hardwood);
}
