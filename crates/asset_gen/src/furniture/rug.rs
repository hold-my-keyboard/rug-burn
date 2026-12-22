//! The shag rug: a thick mat with a round edge, coloured borders, tufts along the sides and tassels at
//! the short ends. The pile itself is grown by the renderer; this mesh is the ground below the tyres.

use super::kit::Build;
use super::shapes::{ball, loft, rounded_rect, spline, tube};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

const TEAL: Surface = Surface::tinted(SurfaceKind::ShagRug, [92, 142, 158]);
const CREAM: Surface = Surface::tinted(SurfaceKind::ShagRug, [255, 250, 240]);
const MUSTARD: Surface = Surface::tinted(SurfaceKind::ShagRug, [240, 176, 84]);
const YARN: Surface = Surface::tinted(SurfaceKind::Canvas, [240, 226, 198]);
/// The teal of the mat, which has wool of its own colour below the tint.
const HEM: Surface = Surface::tinted(SurfaceKind::Plush, [74, 107, 103]);

/// How far the edge slopes, so wheels roll up instead of hitting a step.
const SLOPE: f32 = 1.7;
const CORNER: f32 = 5.0;

/// Borders from the outside in: distance from the edge where each colour ends.
const BANDS: [(Surface, f32); 4] = [
    (TEAL, 9.0),
    (CREAM, 11.5),
    (MUSTARD, 15.0),
    (CREAM, f32::INFINITY),
];

/// A rug of this size, along the world axes. The tassels hang over at the ends in X.
pub fn rug(size: Vec3, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x4A6);
    let half = Vec2::new(size.x, size.z) / 2.0;
    let mut points = Vec::new();
    for (y, inset) in [(0.0, 0.0), (size.y, SLOPE)] {
        for p in rounded_rect(half - Vec2::splat(inset), CORNER, 2) {
            points.push(Vec3::new(p.x, y, p.y));
        }
    }
    b.hull(points, GroundSurface::Carpet);
    if b.visuals() {
        mat(&mut b, half, size.y);
        tassels(&mut b, half, size.y);
    }
    b.finish()
}

/// Width of the strips on both sides of a border that are cut finely enough to follow every yarn.
const FRINGE: f32 = 0.8;
/// The coarse mesh between two borders reaches this far below those strips, and lies this much lower.
/// Where they meet, each dives below the other, so there is no slit between them: the strip gently,
/// the coarse mesh steeply, because two skins must not lie in one plane.
const LAP: f32 = 0.3;
const LOWER: f32 = 0.015;

/// Points once around the rug. Rings at different distances from the edge have the same number of
/// points, so any two of them make a strip.
struct Outline {
    half: Vec2,
    top: f32,
    /// Points on a finely cut ring. A coarse one takes every `SKIP`th of them.
    count: usize,
}

const SKIP: usize = 14;

impl Outline {
    fn new(half: Vec2, top: f32) -> Self {
        let around = (half.x + half.y) * 4.0;
        // Two points for each yarn, which are about half a centimetre thick.
        let count = (around / 0.28 / SKIP as f32).round() as usize * SKIP;
        Self { half, top, count }
    }

    /// The point `k` of the ring at this distance from the edge and at this height.
    fn point(&self, k: usize, inset: f32, y: f32) -> Vec3 {
        // Rounded rectangles that shrink to a line in the middle.
        let inner = (self.half - Vec2::splat(inset)).max(Vec2::splat(0.02));
        let radius = (CORNER - inset * 0.3).clamp(0.01, inner.min_element());
        // Sides and corners get their shares of the points by what they measure on the outer edge.
        let sides = [self.half.y, self.half.x].map(|h| (h - CORNER) * 2.0);
        let arc = CORNER * FRAC_PI_2;
        let mut s = k as f32 / self.count as f32 * 2.0 * (sides[0] + sides[1] + 2.0 * arc);
        let flat = inner - Vec2::splat(radius);
        let mut p = Vec2::ZERO;
        for (quarter, out) in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .into_iter()
            .enumerate()
        {
            let along = out.perp();
            let side = sides[quarter % 2];
            let (reach, width) = (flat.dot(out.abs()), flat.dot(along.abs()));
            if s <= side {
                p = out * (reach + radius) + along * width * (s / side * 2.0 - 1.0);
                break;
            }
            s -= side;
            if s <= arc {
                let turn = Vec2::from_angle(s / arc * FRAC_PI_2).rotate(out);
                p = out * reach + along * width + turn * radius;
                break;
            }
            s -= arc;
        }
        // The mat was rolled up for years: long low waves, only where it is flat.
        let flat = ((inset - 3.0) / 6.0).clamp(0.0, 1.0);
        let wave = (p.x * 0.11).sin() * (p.y * 0.07 + 1.0).cos() * 0.05;
        Vec3::new(p.x, y + wave * flat, p.y)
    }

    fn coarse(&self, inset: f32, y: f32) -> Vec<Vec3> {
        let step = (0..self.count).step_by(SKIP);
        step.map(|k| self.point(k, inset, y)).collect()
    }

    fn fine(&self, inset: f32) -> Vec<Vec3> {
        (0..self.count)
            .map(|k| self.point(k, inset, self.top - LOWER * 2.0))
            .collect()
    }

    /// Where two colours meet. Every yarn has one colour, so the border runs around yarns: some reach
    /// over it, others end before.
    fn border(&self, inset: f32) -> Vec<Vec3> {
        let dice = |n: usize| {
            let mut h = (n as u32).wrapping_mul(0x9E37_79B9) ^ inset.to_bits();
            h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
            h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
            (h >> 16) as f32 / 32_768.0 - 1.0
        };
        (0..self.count)
            .map(|k| {
                // Yarn by yarn, and a slower wander of the whole row.
                let yarn = dice(k / 2) * 0.42 + dice(k + 77_777) * 0.10;
                let (row, t) = (k / 32, (k % 32) as f32 / 32.0);
                let row = dice(row + 5_000) * (1.0 - t) + dice(row + 5_001) * t;
                self.point(k, inset + yarn + row * 0.16, self.top)
            })
            .collect()
    }
}

fn mat(b: &mut Build, half: Vec2, top: f32) {
    let least = half.min_element() - 0.05;
    let outline = Outline::new(half, top);
    let edge = |k: u32| {
        // A quarter of an ellipse: steep at the floor, level on top.
        let (sin, cos) = (k as f32 / 7.0 * FRAC_PI_2).sin_cos();
        outline.coarse(SLOPE * (1.0 - cos), top * sin)
    };
    let mut from = 0.0f32;
    for (index, (surface, to)) in BANDS.into_iter().enumerate() {
        let (first, last) = (index == 0, index + 1 == BANDS.len());
        let to = to.min(least);
        // The renderer lifts every point along its normal to the tips of the pile. From the ring
        // `level` on they go straight up, or the colours would part like a book where they meet.
        let mut skin = |rings: &[Vec<Vec3>], level: usize| {
            let mut mesh = loft(rings, |_, p| Vec2::new(p.x, p.z));
            let slope = level * (rings[0].len() + 1);
            mesh.normals[slope..].fill(Vec3::Y);
            b.mesh("rug", surface, &mesh, Transform::IDENTITY);
        };
        let mut rings: Vec<Vec<Vec3>> = Vec::new();
        let (mut near, mut far) = (from + FRINGE - LAP, to - FRINGE + LAP);
        if first {
            rings.push(outline.coarse(1.0, 0.02));
            rings.extend((0..=7).map(edge));
            near = SLOPE;
        } else {
            skin(&[outline.border(from), outline.fine(from + FRINGE)], 0);
        }
        if last {
            far = to;
        } else {
            skin(&[outline.fine(to - FRINGE), outline.border(to)], 0);
        }
        let level = rings.len();
        let steps = ((far - near) / 4.0).ceil().max(2.0) as u32;
        for k in u32::from(first)..=steps {
            let inset = near + (far - near) * k as f32 / steps as f32;
            let flat = |inset: f32| outline.coarse(inset, top - LOWER);
            let dive = outline.coarse(inset, top - LOWER * 4.0);
            if k == 0 {
                rings.extend([dive, flat(inset + LAP * 0.6)]);
            } else if k == steps && !last {
                rings.extend([flat(inset - LAP * 0.6), dive]);
            } else {
                rings.push(flat(inset));
            }
        }
        skin(&rings, level);
        from = to;
    }
    // Yarns that hang over the long sides down to the floor. The pile of the mat would be far too
    // deep for things as thin as these, so they are of plain wool.
    let count = (half.x * 2.0 / 0.62) as usize;
    for side in [-1.0f32, 1.0] {
        for k in 0..count {
            let x =
                -half.x + 2.0 + (k as f32 + b.dice.unit()) * (half.x * 2.0 - 4.0) / count as f32;
            let sway = b.dice.around_zero(0.7);
            let reach = b.dice.range(0.5, 1.25);
            let at = |out: f32, y: f32, along: f32| {
                Vec3::new(x + sway * along, y, side * (half.y + out))
            };
            let path = [
                at(-0.95, 0.55, 0.0),
                at(-0.15, b.dice.range(0.55, 0.85), 0.2),
                at(reach * 0.6, b.dice.range(0.24, 0.42), 0.6),
                at(reach, 0.13, 1.0),
            ];
            let thick = b.dice.range(0.17, 0.24);
            let radii = [thick, thick * 1.05, thick, thick * 0.55];
            let yarn = tube(&path, &radii, 6, true);
            b.mesh("tufts", HEM, &yarn, Transform::IDENTITY);
        }
    }
}

/// Bundles of yarn with a knot, lying on the floor as they fell.
fn tassels(b: &mut Build, half: Vec2, top: f32) {
    let pitch = 4.2;
    let count = ((half.y - CORNER) * 2.0 / pitch) as i32;
    for side in [-1.0f32, 1.0] {
        for k in 0..=count {
            let z = (k as f32 - count as f32 / 2.0) * pitch;
            let root = Vec3::new(side * (half.x - 0.8), top * 0.62, z);
            let knot = Vec3::new(side * (half.x + 0.7), 0.42, z + b.dice.around_zero(0.25));
            b.mesh(
                "tassels",
                YARN,
                &tube(&[root, knot], &[0.26], 7, true),
                Transform::IDENTITY,
            );
            b.mesh(
                "tassels",
                YARN,
                &ball(0.44, 10, 7),
                Transform::from_translation(knot),
            );
            let swing = b.dice.around_zero(0.4);
            for strand in 0..6 {
                let fan = (strand as f32 - 2.5) * 0.13 + swing + b.dice.around_zero(0.1);
                let length = b.dice.range(3.2, 4.3);
                let to = |t: f32, y: f32, bend: f32| {
                    let angle = fan + bend;
                    knot.with_y(y) + Vec3::new(side * angle.cos(), 0.0, angle.sin()) * length * t
                };
                let bend = b.dice.around_zero(0.3);
                let path = [
                    knot,
                    to(0.3, 0.3, 0.0),
                    to(0.65, 0.13, bend * 0.4),
                    to(1.0, 0.11, bend),
                ];
                let yarn = tube(
                    &spline(&path, 2),
                    &[0.12, 0.12, 0.12, 0.12, 0.13, 0.14, 0.17],
                    5,
                    true,
                );
                b.mesh("tassels", YARN, &yarn, Transform::IDENTITY);
            }
        }
    }
}
