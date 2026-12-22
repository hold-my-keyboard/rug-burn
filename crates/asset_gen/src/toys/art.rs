//! What a child makes of its room: crayon drawings, stickers on the furniture, a mug full of pencils.

use super::geom::carve::stamped;
use super::geom::glyph::fit;
use super::geom::poly::{circle, rounded_rect};
use super::geom::sweep::{Frame, sweep};
use super::geom::{Profile, Rng, Shape2, cap, revolve, rounded_corners};
use super::pictures::Picture;
use super::stationery::{pencil, ruler};
use super::toy::Toy;
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Thickness of a sheet of drawing paper. Wheels stand on the ground below it and go through whatever is higher,
/// so paper and crayon together stay below 0.018.
const SHEET: f32 = 0.006;
/// Each crayon stroke lies this much above the one before, so that none share a plane.
const LAYER: f32 = 0.00018;
/// For whoever wants to push a sheet around: a solid as thin as the paper would fall through the floor.
const SHEET_SOLID: f32 = 0.06;

const RED: usize = 0;
const BLUE: usize = 1;
const GREEN: usize = 2;
const YELLOW: usize = 3;
const BROWN: usize = 4;
const BLACK: usize = 5;
const ORANGE: usize = 6;
const PURPLE: usize = 7;
const WAX: [[u8; 3]; 8] = [
    [214, 44, 48],
    [44, 104, 196],
    [56, 156, 72],
    [246, 196, 40],
    [134, 84, 46],
    [44, 42, 48],
    [240, 124, 36],
    [140, 76, 168],
];

/// Collects crayon strokes, a mesh for each colour.
struct Crayons {
    marks: [MeshData; WAX.len()],
    rng: Rng,
    height: f32,
}

impl Crayons {
    /// A hand-drawn line: it trembles, and its width follows the pressure of the hand.
    fn line(&mut self, color: usize, points: &[Vec2], width: f32) {
        const STEP: f32 = 0.32;
        let mut path: Vec<Vec2> = Vec::new();
        for pair in points.windows(2) {
            let steps = (pair[0].distance(pair[1]) / STEP).ceil().max(1.0) as u32;
            path.extend((0..steps).map(|k| pair[0].lerp(pair[1], k as f32 / steps as f32)));
        }
        path.extend(points.last());
        if path.len() < 2 {
            return;
        }
        let (a, b, c) = (
            self.rng.range(0.0, TAU),
            self.rng.range(0.0, TAU),
            self.rng.range(1.1, 1.9),
        );
        let shake = |i: usize| {
            let t = i as f32 * STEP;
            v((t * c + a).sin(), (t * c * 0.83 + b).sin()) * 0.055
        };
        let wobbly: Vec<Vec2> = path
            .iter()
            .enumerate()
            .map(|(i, p)| *p + shake(i))
            .collect();
        self.height += LAYER;
        let z = SHEET + 0.001 + self.height;
        let out = &mut self.marks[color];
        let last = wobbly.len() - 1;
        for i in 0..last {
            // Pieces that overlap a little, instead of a strip: that would fold over in sharp corners.
            let way = (wobbly[i + 1] - wobbly[i]).normalize_or(Vec2::X);
            let press = |i: usize| {
                let t = i as f32;
                0.82 + 0.22 * (t * 0.7 + a).sin() + 0.12 * (t * 1.9 + b).sin()
            };
            let lap = way * width * 0.12;
            let mut quad = [Vec2::ZERO; 4];
            for (k, (at, i)) in [(wobbly[i] - lap, i), (wobbly[i + 1] + lap, i + 1)]
                .into_iter()
                .enumerate()
            {
                let side = v(-way.y, way.x) * width * 0.5 * press(i);
                quad[k * 3] = at + side;
                quad[1 + k] = at - side;
            }
            out.quad(quad.map(|p| p.extend(z)), quad);
        }
    }

    fn closed(&mut self, color: usize, points: &[Vec2], width: f32) {
        let mut ring = points.to_vec();
        ring.push(points[0]);
        // Children do not stop exactly where they began.
        ring.push(points[0].lerp(points[1 % points.len()], 0.25));
        self.line(color, &ring, width);
    }

    fn oval(&mut self, color: usize, center: Vec2, radii: Vec2, width: f32) {
        let from = self.rng.range(0.0, TAU);
        let ring: Vec<Vec2> = (0..=22)
            .map(|k| center + Vec2::from_angle(from + k as f32 / 20.0 * TAU) * radii)
            .collect();
        self.line(color, &ring, width);
    }

    /// Fills a shape with one zigzag. `reach` gives the shape's left and right end at a height.
    fn fill(&mut self, color: usize, from: f32, to: f32, reach: impl Fn(f32) -> (f32, f32)) {
        const PITCH: f32 = 0.34;
        let rows = ((to - from) / PITCH) as u32;
        let points: Vec<Vec2> = (0..=rows)
            .map(|k| {
                let y = from + k as f32 * PITCH;
                let (left, right) = reach(y);
                let miss = self.rng.range(-0.16, 0.16);
                v(if k % 2 == 0 { left } else { right } + miss, y)
            })
            .collect();
        self.line(color, &points, 0.30);
    }

    fn filled_oval(&mut self, color: usize, center: Vec2, radii: Vec2) {
        let reach = |y: f32| {
            let h = ((y - center.y) / radii.y).clamp(-1.0, 1.0);
            let half = radii.x * (1.0 - h * h).sqrt() * 0.94;
            (center.x - half, center.x + half)
        };
        self.fill(
            color,
            center.y - radii.y * 0.92,
            center.y + radii.y * 0.92,
            reach,
        );
        self.oval(color, center, radii, 0.26);
    }

    fn sun(&mut self, at: Vec2, size: f32) {
        self.filled_oval(YELLOW, at, Vec2::splat(size));
        for k in 0..11 {
            let d = Vec2::from_angle(k as f32 / 11.0 * TAU + 0.2);
            let long = self.rng.range(1.7, 2.3);
            self.line(ORANGE, &[at + d * size * 1.3, at + d * size * long], 0.24);
        }
    }

    fn grass(&mut self, half: f32, y: f32) {
        let mut x = -half;
        let mut points = Vec::new();
        while x < half {
            points.push(v(x, y + self.rng.range(-0.25, 0.1)));
            points.push(v(x + 0.22, y + self.rng.range(0.6, 1.2)));
            x += self.rng.range(0.4, 0.62);
        }
        self.line(GREEN, &points, 0.24);
    }

    fn cloud(&mut self, at: Vec2, size: f32) {
        let ring: Vec<Vec2> = (0..=40)
            .map(|k| {
                let a = k as f32 / 40.0 * TAU;
                let puff = 1.0 + 0.16 * (a * 6.0).sin().abs();
                at + Vec2::from_angle(a) * v(size * 1.7, size * 0.8) * puff
            })
            .collect();
        self.line(BLUE, &ring, 0.24);
    }

    fn tree(&mut self, foot: Vec2, tall: f32) {
        for x in [-0.32, 0.0, 0.32] {
            self.line(
                BROWN,
                &[foot + v(x, 0.0), foot + v(x * 0.7, tall * 0.55)],
                0.32,
            );
        }
        let crown = foot + v(0.0, tall * 0.76);
        self.filled_oval(GREEN, crown, v(tall * 0.27, tall * 0.29));
        for _ in 0..4 {
            let at = crown + v(self.rng.range(-0.8, 0.8), self.rng.range(-0.9, 0.9)) * tall * 0.17;
            self.oval(RED, at, Vec2::splat(0.16), 0.26);
        }
    }

    fn person(&mut self, foot: Vec2, tall: f32, shirt: usize) {
        let (hip, neck) = (foot + v(0.0, tall * 0.34), foot + v(0.0, tall * 0.72));
        for x in [-1.0, 1.0] {
            self.line(
                BLACK,
                &[
                    hip,
                    foot + v(x * tall * 0.14, 0.0),
                    foot + v(x * tall * 0.24, 0.0),
                ],
                0.24,
            );
            self.line(
                BLACK,
                &[
                    neck - v(0.0, tall * 0.08),
                    neck + v(x * tall * 0.27, tall * 0.06),
                ],
                0.24,
            );
        }
        let wide = tall * 0.13;
        let reach = |y: f32| {
            let w = wide * (1.25 - 0.5 * (y - hip.y) / (neck.y - hip.y));
            (foot.x - w, foot.x + w)
        };
        self.fill(shirt, hip.y, neck.y, reach);
        let head = neck + v(0.0, tall * 0.15);
        self.oval(BLACK, head, Vec2::splat(tall * 0.14), 0.22);
        for x in [-1.0, 1.0] {
            let eye = head + v(x * tall * 0.05, tall * 0.03);
            self.line(BLACK, &[eye, eye + v(0.04, 0.12)], 0.22);
        }
        let smile: Vec<Vec2> = (0..=8)
            .map(|k| head + Vec2::from_angle(PI + 0.4 + k as f32 / 8.0 * (PI - 0.8)) * tall * 0.075)
            .collect();
        self.line(RED, &smile, 0.18);
    }

    fn house(&mut self, at: Vec2, half: f32, tall: f32) {
        let (l, r) = (at.x - half, at.x + half);
        self.fill(RED, at.y + tall + 0.25, at.y + tall * 1.62, |y| {
            let t = (y - at.y - tall) / (tall * 0.72);
            (l - 0.7 + (half + 0.7) * t, r + 0.7 - (half + 0.7) * t)
        });
        self.closed(
            BLACK,
            &[v(l, at.y), v(r, at.y), v(r, at.y + tall), v(l, at.y + tall)],
            0.28,
        );
        let top = at + v(0.0, tall * 1.72);
        self.closed(
            BLACK,
            &[v(l - 0.8, at.y + tall), v(r + 0.8, at.y + tall), top],
            0.28,
        );
        let door = tall * 0.52;
        self.fill(BROWN, at.y + 0.1, at.y + door, |_| {
            (at.x - half * 0.2, at.x + half * 0.2)
        });
        for x in [-0.62, 0.62] {
            let c = at + v(half * x, tall * 0.60);
            let s = half * 0.20;
            self.closed(
                BLUE,
                &[c + v(-s, -s), c + v(s, -s), c + v(s, s), c + v(-s, s)],
                0.24,
            );
            self.line(BLUE, &[c + v(-s, 0.0), c + v(s, 0.0)], 0.2);
            self.line(BLUE, &[c + v(0.0, -s), c + v(0.0, s)], 0.2);
        }
        // Smoke curls out of the chimney.
        let pot = at + v(half * 0.55, tall * 1.50);
        self.closed(
            BLACK,
            &[pot, pot + v(0.7, 0.0), pot + v(0.7, 1.1), pot + v(0.0, 1.1)],
            0.22,
        );
        let curl: Vec<Vec2> = (0..=34)
            .map(|k| {
                let t = k as f32 / 34.0;
                pot + v(0.4 + t * 1.6, 1.4 + t * 2.0) + Vec2::from_angle(t * 14.0) * 0.45
            })
            .collect();
        self.line(PURPLE, &curl, 0.2);
    }

    /// A racing car with a cannon on its roof, going left or right.
    fn car(&mut self, at: Vec2, way: f32, size: f32, color: usize) {
        let p = |x: f32, y: f32| at + v(x * way, y) * size;
        let low = |y: f32| {
            let t = ((y - at.y) / size).clamp(0.0, 3.0);
            let (l, r) = if t < 1.25 { (-2.9, 3.0) } else { (-1.4, 1.0) };
            let (l, r) = (at.x + l * way * size, at.x + r * way * size);
            (l.min(r), l.max(r))
        };
        self.fill(color, at.y + 0.45 * size, at.y + 2.1 * size, low);
        self.closed(
            BLACK,
            &[
                p(-3.0, 0.4),
                p(3.1, 0.4),
                p(3.0, 1.2),
                p(1.4, 1.35),
                p(0.8, 2.2),
                p(-1.3, 2.2),
                p(-1.8, 1.4),
                p(-3.0, 1.3),
            ],
            0.26,
        );
        for x in [-1.7, 1.8] {
            self.filled_oval(BLACK, p(x, 0.4), Vec2::splat(0.62 * size));
        }
        self.line(
            BLACK,
            &[p(-0.4, 2.3), p(-0.3, 2.7), p(2.1, 2.9)],
            0.42 * size,
        );
        // Bang.
        for k in 0..7 {
            let d = Vec2::from_angle((k as f32 - 3.0) * 0.36) * v(way, 1.0);
            let from = p(2.6, 2.95);
            let long = self.rng.range(1.1, 1.7) * size;
            self.line(ORANGE, &[from + d * 0.5 * size, from + d * long], 0.22);
        }
        for k in 0..3 {
            let y = 0.6 + k as f32 * 0.5;
            self.line(BLUE, &[p(-3.5, y), p(-4.8, y + 0.05)], 0.2);
        }
    }

    fn rocket(&mut self, at: Vec2, size: f32) {
        let body = |y: f32| {
            let t = ((y - at.y) / (6.4 * size)).clamp(0.0, 1.0);
            let half = 1.35 * size * (1.0 - t * t).sqrt();
            (at.x - half, at.x + half)
        };
        self.fill(BLUE, at.y + 0.2, at.y + 6.0 * size, body);
        let side = |s: f32| (0..=12).map(move |k| (s, k as f32 / 12.0));
        let outline: Vec<Vec2> = side(-1.0)
            .chain(side(1.0).rev())
            .map(|(s, t)| at + v(s * 1.42 * (1.0 - t * t).sqrt(), 6.4 * t) * size)
            .collect();
        self.closed(BLACK, &outline, 0.28);
        for s in [-1.0, 1.0] {
            let fin =
                [v(1.35, 1.8), v(2.7, -0.6), v(1.3, 0.0)].map(|p| at + v(p.x * s, p.y) * size);
            self.closed(RED, &fin, 0.42);
        }
        self.filled_oval(YELLOW, at + v(0.0, 3.6) * size, Vec2::splat(0.62 * size));
        self.oval(
            BLACK,
            at + v(0.0, 3.6) * size,
            Vec2::splat(0.68 * size),
            0.22,
        );
        for k in 0..5 {
            let x = (k as f32 - 2.0) * 0.45;
            let color = if k % 2 == 0 { ORANGE } else { YELLOW };
            let long = self.rng.range(1.6, 3.0);
            self.line(
                color,
                &[at + v(x, -0.2) * size, at + v(x * 1.3, -long) * size],
                0.42 * size,
            );
        }
    }
}

/// A crayon drawing on a sheet of paper, lying on the origin, its top towards `-Z`. `size` is width and height of
/// the sheet; the seed picks what is on it.
pub fn drawing(size: Vec2, seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Cardboard, size.x * size.y * 0.004);
    toy.standing_box(Vec3::new(size.x, SHEET_SOLID, size.y), GroundSurface::Paper);
    if !detail.visuals() {
        return toy;
    }
    let half = size / 2.0;
    let flat = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let outline = rounded_rect(-half, half, 0.12, 2);
    let sheet = super::geom::shapes::extrude(&outline, &[], 0.0, SHEET, 0.0, 0.0, 1);
    toy.part("sheet", sheet.transformed(flat), SurfaceKind::PaperSheet);
    let mut c = Crayons {
        marks: std::array::from_fn(|_| MeshData::default()),
        rng: Rng::new(seed ^ 0xD4A3),
        height: 0.0,
    };
    // Everything is drawn for a sheet 21 wide and 15 high.
    let k = (size.x / 21.0).min(size.y / 15.0);
    let at = |x: f32, y: f32| v(x, y) * k;
    let ground = -5.9 * k;
    match seed % 4 {
        0 => {
            c.sun(at(7.6, 4.8), 1.15 * k);
            c.cloud(at(-6.6, 5.2), 1.1 * k);
            c.house(at(-3.2, -5.6), 3.0 * k, 4.0 * k);
            c.tree(at(5.2, -5.7), 5.4 * k);
            c.person(at(1.7, -5.7), 3.7 * k, BLUE);
            c.person(at(-7.9, -5.7), 2.9 * k, PURPLE);
            c.grass(half.x - 0.5, ground - 0.4);
        }
        1 => {
            c.car(at(-5.2, -3.4), 1.0, 1.0 * k, RED);
            c.car(at(5.4, -2.6), -1.0, 0.95 * k, GREEN);
            c.sun(at(-8.0, 5.0), 1.0 * k);
            c.line(
                ORANGE,
                &[
                    at(-10.0, -4.6),
                    at(-2.0, -4.3),
                    at(3.0, -3.8),
                    at(9.9, -3.9),
                ],
                0.5 * k,
            );
            c.line(
                ORANGE,
                &[
                    at(-10.0, -5.4),
                    at(-2.0, -5.1),
                    at(3.0, -4.6),
                    at(9.9, -4.7),
                ],
                0.5 * k,
            );
            c.cloud(at(3.4, 4.6), 1.2 * k);
            c.line(
                BLACK,
                &[
                    at(0.0, 0.8),
                    at(1.1, 2.6),
                    at(0.6, 1.0),
                    at(2.4, 1.6),
                    at(1.0, 0.2),
                ],
                0.3,
            );
        }
        2 => {
            c.rocket(at(-1.4, -2.2), 1.05 * k);
            c.filled_oval(PURPLE, at(7.0, 3.6), Vec2::splat(1.7 * k));
            c.oval(ORANGE, at(7.0, 3.6), v(3.0, 0.7) * k, 0.3);
            c.oval(YELLOW, at(-7.6, 4.4), Vec2::splat(1.2 * k), 0.4);
            for _ in 0..9 {
                let p = v(c.rng.range(-0.9, 0.9), c.rng.range(-0.85, 0.85)) * half;
                for a in [0.0, FRAC_PI_2, 0.8] {
                    let d = Vec2::from_angle(a) * 0.42;
                    c.line(YELLOW, &[p - d, p + d], 0.17);
                }
            }
        }
        _ => {
            // A dinosaur as big as the tree.
            let spine: Vec<Vec2> = [
                (-9.0, -3.4),
                (-6.0, -2.2),
                (-3.0, 0.4),
                (0.4, 0.9),
                (3.0, 0.2),
                (4.6, 2.8),
                (6.0, 4.6),
                (7.8, 4.4),
                (8.2, 3.4),
                (6.2, 2.9),
                (5.4, 0.4),
                (3.8, -2.4),
                (3.6, -5.4),
                (2.4, -5.4),
                (2.2, -2.9),
                (-1.6, -2.9),
                (-1.8, -5.4),
                (-3.0, -5.4),
                (-3.4, -2.8),
            ]
            .map(|(x, y)| at(x, y))
            .to_vec();
            let belly = |y: f32| {
                let t = (y / k + 2.8) / 3.4;
                (-3.4 * k + t * 0.6 * k, 4.4 * k - t * 0.9 * k)
            };
            c.fill(GREEN, -2.7 * k, 0.4 * k, belly);
            c.closed(GREEN, &spine, 0.36);
            for i in 0..5 {
                let x = -2.8 + i as f32 * 1.35;
                let y = 0.8 - (x - 0.4).abs() * 0.16;
                c.closed(
                    ORANGE,
                    &[at(x - 0.5, y), at(x + 0.5, y), at(x, y + 1.2)],
                    0.3,
                );
            }
            c.line(BLACK, &[at(6.6, 4.0), at(6.7, 4.2)], 0.36);
            c.person(at(-7.4, -5.6), 2.6 * k, RED);
            c.sun(at(-7.4, 4.9), 1.05 * k);
            c.grass(half.x - 0.5, ground - 0.4);
        }
    }
    for (mesh, color) in c.marks.iter().zip(WAX) {
        if !mesh.is_empty() {
            let wax = Surface::tinted(SurfaceKind::CardStock, color);
            toy.part("crayon", mesh.transformed(flat), wax);
        }
    }
    toy
}

/// A sticker: a printed picture on a white disc, facing `+Z`, origin in the middle of its back. `radius` is that of
/// the disc. It has no solid.
pub fn sticker(picture: Picture, radius: f32, color: [u8; 3], detail: Detail) -> Piece {
    let mut out = Piece::default();
    if !detail.visuals() {
        return out;
    }
    let card = |c| Surface::tinted(SurfaceKind::CardStock, c);
    let disc = circle(Vec2::ZERO, radius, 40);
    let backing = super::geom::shapes::extrude(&disc, &[], -0.02, 0.035, 0.0, 0.012, 1);
    out.add_part(
        "sticker",
        backing,
        card([250, 248, 240]),
        Transform::IDENTITY,
    );
    let ring = Shape2::with_holes(
        circle(Vec2::ZERO, radius * 0.93, 40),
        vec![circle(Vec2::ZERO, radius * 0.85, 40)],
    );
    let mut print = fit(&picture.shapes(), radius * 0.56);
    print.push(ring);
    out.add_part(
        "sticker",
        stamped(&print, 0.02, 0.055),
        card(color),
        Transform::IDENTITY,
    );
    out
}

/// A mug that has lost its place in the kitchen, full of pencils. It stands on the origin, 10 high, the pencils
/// reach up to about 21.
pub fn pencil_cup(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::SodaCan, 34.0).tough(60.0);
    let (radius, height, wall) = (3.7, 10.0, 0.38);
    toy.solid(
        SolidShape::Cylinder { radius, height },
        Transform::from_xyz(0.0, height / 2.0, 0.0),
        GroundSurface::Glass,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x3A6);
    let [glaze, stripe] = rng.pick(&[
        [[236, 230, 214], [36, 104, 150]],
        [[46, 120, 132], [244, 226, 180]],
        [[226, 170, 46], [250, 246, 234]],
        [[176, 58, 52], [246, 232, 206]],
    ]);
    let section = rounded_corners(
        &[
            (v(0.0, 0.25), 0.0),
            (v(radius * 0.72, 0.25), 0.1),
            (v(radius * 0.76, 0.0), 0.08),
            (v(radius * 0.88, 0.0), 0.10),
            (v(radius, 0.9), 0.7),
            (v(radius, height), 0.17),
            (v(radius - wall, height), 0.17),
            (v(radius - wall, 0.9), 0.6),
            (v(0.0, 0.8), 0.0),
        ],
        true,
        4,
    );
    let mut mug = revolve(&Profile::ring_with(&section, 0.9), 56, radius);
    // The handle: an oval bow, thicker where it meets the mug.
    let ring: Vec<Vec2> = circle(Vec2::ZERO, 1.0, 14)
        .iter()
        .map(|p| *p * v(0.36, 0.55))
        .collect();
    let bow = Profile::ring(&ring);
    let frames: Vec<Frame> = (0..=22)
        .map(|k| {
            let a = -1.75 + 3.5 * k as f32 / 22.0;
            let (sin, cos) = a.sin_cos();
            let away = Vec3::new(cos * 1.9, sin * 2.7, 0.0);
            let along = Vec3::new(-sin * 1.9, cos * 2.7, 0.0).normalize();
            Frame {
                pos: Vec3::new(radius + 0.35, height * 0.52, 0.0) + away,
                right: Vec3::Z.cross(along),
                up: Vec3::Z,
                s: k as f32 * 0.4,
            }
        })
        .collect();
    let mut handle = MeshData::default();
    sweep(&mut handle, &bow, &frames);
    for (frame, forward) in [(frames.first(), false), (frames.last(), true)] {
        if let Some(frame) = frame {
            cap(&mut handle, &ring, frame, forward);
        }
    }
    mug.append(&handle, Transform::IDENTITY);
    let pot = |c| Surface::tinted(SurfaceKind::ColorPlastic, c);
    toy.part("mug", mug, pot(glaze));
    let mut bands = MeshData::default();
    for (y0, y1) in [(6.9, 7.6), (7.9, 8.1)] {
        let band = [
            v(radius - 0.05, y0),
            v(radius + 0.018, y0),
            v(radius + 0.018, y1),
            v(radius - 0.05, y1),
        ];
        bands.append(
            &revolve(&Profile::ring(&band), 56, radius),
            Transform::IDENTITY,
        );
    }
    toy.part("bands", bands, pot(stripe));

    // Each pencil leans on the rim, its end on the ground of the mug.
    let count = 6;
    for i in 0..count {
        let around = (i as f32 + rng.range(-0.25, 0.25)) / count as f32 * TAU;
        let length = rng.range(13.5, 19.0);
        let out = Vec3::new(around.cos(), 0.0, around.sin());
        let foot = Vec3::Y * 0.95 - out * rng.range(0.6, 1.9);
        let rim = Vec3::Y * height + out * (radius - wall - 0.42);
        let up = (rim - foot).normalize_or(Vec3::Y);
        let turn = Quat::from_rotation_arc(Vec3::NEG_Z, up);
        let middle = foot + up * length / 2.0;
        let place = Transform::from_translation(middle).with_rotation(turn);
        for part in pencil(length, seed.wrapping_mul(7) + i, detail).piece.parts {
            toy.piece
                .add_part(part.name, part.mesh, part.surface, place * part.transform);
        }
    }
    let lean = Quat::from_rotation_z(0.16) * Quat::from_rotation_y(0.7);
    let place = Transform::from_xyz(0.35, 1.1 + 8.5, 0.0)
        .with_rotation(lean * Quat::from_rotation_x(FRAC_PI_2));
    for part in ruler(Vec3::new(2.2, 0.28, 17.0), detail).piece.parts {
        toy.piece
            .add_part(part.name, part.mesh, part.surface, place * part.transform);
    }
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn drawings_stay_on_their_sheet() {
        for seed in 0..4 {
            let toy = drawing(v(21.0, 15.0), seed, Detail::Full);
            let mut triangles = 0;
            for part in &toy.piece.parts {
                let report = analyze(&part.mesh);
                triangles += report.triangles;
                assert_eq!(
                    (report.bad_numbers, report.flipped),
                    (0, 0),
                    "{seed}: {report:?}"
                );
                assert!(part.name == "sheet" || report.min.y > SHEET, "{report:?}");
                assert!(
                    report.min.x > -10.8 && report.max.x < 10.8,
                    "{seed}: {report:?}"
                );
                assert!(
                    report.min.z > -7.8 && report.max.z < 7.8,
                    "{seed}: {report:?}"
                );
                // As flat as the ground it lies on.
                assert!(report.max.y < 0.018, "{seed}: {report:?}");
            }
            println!("drawing {seed}: {triangles} triangles");
            assert!(triangles < 12_000);
        }
    }

    #[test]
    fn the_mug_is_closed_and_full() {
        let toy = pencil_cup(1, Detail::Full);
        let mut triangles = 0;
        for part in &toy.piece.parts {
            let report = analyze(&part.mesh);
            triangles += report.triangles;
            if part.name == "mug" {
                assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
            }
        }
        println!("pencil cup: {triangles} triangles");
        assert!(toy.piece.parts.len() > 20 && triangles < 40_000);
    }
}
