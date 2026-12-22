//! The drawings on pictures, posters and the toy chest: flat outlines in layers. All of them are ours.

mod crayon;

use super::kit::Build;
use super::shapes::{arc, circle, extrude, extrude_with_holes, rect, shifted};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::{Face, text};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Outside of every frame, in the units of the drawings.
const FAR: f32 = 9.0;
/// Thickness of one layer of paper in a picture.
pub(super) const LAYER: f32 = 0.035;

/// What a picture shows. All of them are our own drawings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    /// A ringed planet with moons and stars.
    Planets,
    /// A rocket over clouds.
    Rocket,
    /// A little racing car in front of a rising sun.
    Racer,
    /// Mountains at night.
    Mountains,
    /// In crayon: a house, the sun and two people, higher than wide.
    House,
    /// In crayon: a racing car that wins, wider than high.
    Drawing,
}

pub(super) const fn paper(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::PaperSheet, color)
}

impl Motif {
    pub(super) fn background(self) -> Surface {
        paper(match self {
            Self::Planets => [34, 42, 84],
            Self::Rocket => [72, 160, 178],
            Self::Racer => [244, 182, 84],
            Self::Mountains => [52, 58, 104],
            Self::House | Self::Drawing => [252, 251, 246],
        })
    }

    /// What is printed under the drawing. Children draw on the bare paper.
    pub(super) fn ground(self) -> Option<Surface> {
        (!matches!(self, Self::House | Self::Drawing)).then(|| self.background())
    }

    /// Draws into a frame of `half` size. `layer(n)` is the place of the n-th layer above the
    /// background; `x` runs to the right as you look at it.
    pub(super) fn draw(self, b: &mut Build, half: Vec2) {
        // Everything is drawn for a picture 2 x 2.8 and scaled to fit.
        let scale = half.x.min(half.y / 1.4);
        let mut count = 0;
        let mut put = |shape: &[Vec2], layer: u32, color: [u8; 3]| {
            let scaled: Vec<Vec2> = shape
                .iter()
                .map(|p| (*p * scale).clamp(-half, half) * Vec2::new(-1.0, 1.0))
                .collect();
            let mesh = extrude(&scaled, LAYER, 0.0, 0, Vec2::ZERO);
            // Neighbours in one layer may overlap: they lie a hair apart.
            count += 1;
            let z = -(layer as f32 - 0.4 + (count % 4) as f32 * 0.2) * LAYER;
            b.mesh(
                "picture",
                paper(color),
                &mesh,
                Transform::from_xyz(0.0, 0.0, z),
            );
        };
        match self {
            Self::Planets => {
                for (x, y, r) in STARS {
                    put(&star(Vec2::new(x, y), r), 1, [250, 236, 190]);
                }
                let c = Vec2::new(0.05, -0.1);
                put(&band(c, 1.0, 0.27, 0.35, 0.0, PI), 1, [226, 160, 92]);
                put(&circle(c, 0.52, 48), 2, [222, 104, 78]);
                put(&slice(c, 0.52, 0.16, 0.34), 3, [238, 142, 96]);
                put(&slice(c, 0.52, -0.3, -0.14), 3, [238, 142, 96]);
                put(&band(c, 1.0, 0.27, 0.35, PI, TAU), 4, [244, 190, 112]);
                put(
                    &circle(Vec2::new(-0.62, 0.86), 0.17, 28),
                    1,
                    [196, 204, 220],
                );
                put(
                    &circle(Vec2::new(-0.67, 0.9), 0.045, 14),
                    2,
                    [160, 170, 190],
                );
                put(&circle(Vec2::new(-0.57, 0.8), 0.03, 12), 2, [160, 170, 190]);
                put(
                    &circle(Vec2::new(0.64, -0.98), 0.12, 24),
                    1,
                    [118, 186, 162],
                );
            }
            Self::Rocket => {
                put(&circle(Vec2::new(0.52, 0.86), 0.24, 36), 1, [250, 226, 148]);
                for (x, y, r) in [
                    (-0.7, -1.1, 0.34),
                    (-0.25, -1.2, 0.4),
                    (0.3, -1.16, 0.36),
                    (0.75, -1.08, 0.32),
                ] {
                    put(&circle(Vec2::new(x, y), r, 32), 1, [250, 250, 244]);
                }
                let tilt = Vec2::from_angle(-0.32);
                for (layer, color, shape) in rocket() {
                    let turned: Vec<Vec2> = shape
                        .iter()
                        .map(|p| tilt.rotate(*p) + Vec2::new(-0.08, 0.1))
                        .collect();
                    put(&turned, layer + 2, color);
                }
            }
            Self::Racer => {
                let sun = Vec2::new(0.0, -0.18);
                for k in 0..12 {
                    let a = k as f32 / 12.0 * PI;
                    let ray = vec![
                        sun,
                        sun + Vec2::from_angle(a + 0.02) * 1.9,
                        sun + Vec2::from_angle(a + 0.15) * 1.9,
                    ];
                    put(&ray, 1, [250, 206, 118]);
                }
                put(&arc(sun, 0.62, 0.0, PI, 40), 2, [226, 92, 62]);
                put(
                    &rect(Vec2::new(-FAR, -0.9), Vec2::new(FAR, -0.18)),
                    3,
                    [62, 66, 82],
                );
                for k in 0..10 {
                    for row in 0..2 {
                        let x = -1.0 + (k as f32 * 2.0 + row as f32) * 0.1;
                        let y = -1.02 + row as f32 * 0.06;
                        put(
                            &rect(Vec2::new(x, y), Vec2::new(x + 0.1, y + 0.06)),
                            3,
                            [248, 244, 232],
                        );
                    }
                }
                let body = [
                    (-0.74, -0.52),
                    (0.72, -0.52),
                    (0.76, -0.42),
                    (0.7, -0.33),
                    (0.34, -0.29),
                    (0.2, -0.16),
                    (-0.04, -0.13),
                    (-0.18, -0.28),
                    (-0.5, -0.3),
                    (-0.56, -0.16),
                    (-0.78, -0.14),
                    (-0.74, -0.3),
                ];
                put(&body.map(|(x, y)| Vec2::new(x, y)), 4, [38, 120, 170]);
                put(
                    &circle(Vec2::new(-0.02, -0.09), 0.1, 24),
                    3,
                    [250, 240, 214],
                );
                put(
                    &rect(Vec2::new(-0.7, -0.43), Vec2::new(0.72, -0.385)),
                    5,
                    [250, 246, 236],
                );
                for x in [-0.46f32, 0.46] {
                    put(&circle(Vec2::new(x, -0.53), 0.17, 32), 5, [32, 34, 42]);
                    put(&circle(Vec2::new(x, -0.53), 0.08, 22), 6, [226, 226, 220]);
                }
            }
            Self::Mountains => {
                put(&circle(Vec2::new(-0.35, 0.7), 0.26, 40), 1, [250, 238, 200]);
                for (x, y, r) in STARS {
                    if y > 0.2 {
                        put(&star(Vec2::new(x, y), r * 0.8), 1, [240, 232, 206]);
                    }
                }
                let ridge = |points: &[(f32, f32)]| -> Vec<Vec2> {
                    // Beyond the drawing the outermost heights go on; the frame cuts them off.
                    let mut out = vec![Vec2::new(-FAR, -1.4), Vec2::new(FAR, -1.4)];
                    if let (Some(first), Some(last)) = (points.first(), points.last()) {
                        out.push(Vec2::new(FAR, last.1));
                        out.extend(points.iter().rev().map(|(x, y)| Vec2::new(*x, *y)));
                        out.push(Vec2::new(-FAR, first.1));
                    }
                    out
                };
                put(
                    &ridge(&[
                        (-1.0, -0.1),
                        (-0.55, 0.32),
                        (-0.2, 0.0),
                        (0.25, 0.46),
                        (0.7, 0.05),
                        (1.0, 0.2),
                    ]),
                    2,
                    [92, 104, 152],
                );
                put(
                    &ridge(&[
                        (-1.0, -0.42),
                        (-0.7, -0.2),
                        (-0.3, -0.5),
                        (0.1, -0.12),
                        (0.5, -0.5),
                        (1.0, -0.25),
                    ]),
                    3,
                    [66, 128, 146],
                );
                put(
                    &ridge(&[
                        (-1.0, -0.7),
                        (-0.4, -0.86),
                        (0.2, -0.66),
                        (0.62, -0.82),
                        (1.0, -0.68),
                    ]),
                    4,
                    [44, 92, 96],
                );
                let cap = [
                    Vec2::new(0.1, 0.32),
                    Vec2::new(0.17, 0.27),
                    Vec2::new(0.25, 0.33),
                    Vec2::new(0.32, 0.27),
                    Vec2::new(0.39, 0.33),
                    Vec2::new(0.25, 0.46),
                ];
                put(&cap, 3, [246, 246, 250]);
            }
            Self::House => {
                for (layer, color, shape) in crayon::house() {
                    put(&shape, layer, color);
                }
            }
            Self::Drawing => {
                for (layer, color, shape) in crayon::fast_car() {
                    put(&shape, layer, color);
                }
            }
        }
    }
}

/// Layer, colour and outline.
type Shape = (u32, [u8; 3], Vec<Vec2>);

/// A line of text of flat letters. They stand on `y = 0` of `at`, centred, and are readable for whoever
/// looks along its `+Z`.
pub(super) fn lettering(
    b: &mut Build,
    name: &'static str,
    surface: Surface,
    line: &str,
    height: f32,
    thick: f32,
    at: Transform,
) {
    if !b.visuals() {
        return;
    }
    let turned =
        |ring: &Vec<Vec2>| -> Vec<Vec2> { ring.iter().map(|p| Vec2::new(-p.x, p.y)).collect() };
    for shape in text(line, Face::Sans, height) {
        let holes: Vec<Vec<Vec2>> = shape.holes.iter().map(turned).collect();
        let mesh = extrude_with_holes(&turned(&shape.outer), &holes, thick, 0.0, 0, Vec2::ZERO);
        b.mesh(name, surface, &mesh, at);
    }
}

const STARS: [(f32, f32, f32); 11] = [
    (-0.8, 0.45, 0.05),
    (-0.2, 1.18, 0.06),
    (0.3, 0.72, 0.045),
    (0.78, 1.12, 0.07),
    (0.82, 0.52, 0.04),
    (-0.85, -0.5, 0.05),
    (-0.5, -1.1, 0.07),
    (0.1, -1.2, 0.045),
    (0.86, -0.5, 0.05),
    (-0.86, 1.24, 0.04),
    (0.36, 1.28, 0.035),
];

fn star(at: Vec2, radius: f32) -> Vec<Vec2> {
    let points: Vec<Vec2> = (0..8)
        .map(|i| {
            let r = if i % 2 == 0 { radius } else { radius * 0.36 };
            Vec2::from_angle(FRAC_PI_2 + TAU * i as f32 / 8.0) * r
        })
        .collect();
    shifted(&points, at)
}

/// Half of a flat ring seen at an angle, tipped a little to the side.
fn band(at: Vec2, wide: f32, inner: f32, outer: f32, from: f32, to: f32) -> Vec<Vec2> {
    let tip = Vec2::from_angle(0.24);
    let point = |angle: f32, rx: f32, ry: f32| {
        at + tip.rotate(Vec2::new(angle.cos() * rx * 0.86, angle.sin() * ry))
    };
    let steps = 26;
    let angle = |k: i32| from + (to - from) * k as f32 / steps as f32;
    let mut out: Vec<Vec2> = (0..=steps)
        .map(|k| point(angle(k), wide, outer * 0.62))
        .collect();
    out.extend(
        (0..=steps)
            .rev()
            .map(|k| point(angle(k), wide * 0.76, inner * 0.52)),
    );
    out
}

/// The part of a disc between two heights.
fn slice(at: Vec2, radius: f32, low: f32, high: f32) -> Vec<Vec2> {
    let (a, c) = ((low / radius).asin(), (high / radius).asin());
    let mut out = arc(at, radius, a, c, 8);
    out.extend(arc(at, radius, PI - c, PI - a, 8));
    out
}

/// A toy rocket that stands upright, 1.9 tall around the origin: layer (from 0, the lowest), colour and
/// outline of every part. The chest wears the same one as the picture.
pub(super) fn rocket() -> Vec<(u32, [u8; 3], Vec<Vec2>)> {
    const RED: [u8; 3] = [204, 62, 52];
    const CREAM: [u8; 3] = [250, 246, 236];
    let mut out = Vec::new();
    let flame = [
        (-0.13, -0.62),
        (0.13, -0.62),
        (0.2, -0.86),
        (0.06, -0.8),
        (0.0, -1.12),
        (-0.06, -0.8),
        (-0.2, -0.86),
    ];
    let flame = flame.map(|(x, y)| Vec2::new(x, y)).to_vec();
    out.push((0, [248, 160, 56], flame));
    for side in [-1.0f32, 1.0] {
        let mut fin = [(0.17, -0.18), (0.44, -0.52), (0.42, -0.72), (0.14, -0.56)]
            .map(|(x, y)| Vec2::new(x * side, y));
        if side < 0.0 {
            fin.reverse();
        }
        out.push((1, RED, fin.to_vec()));
    }
    // Half the width of the hull at a height, and the outline between two heights.
    let wide = |y: f32| {
        let t = (y + 0.62) / 1.42;
        (0.25 * (1.0 - (t - 0.18).max(0.0).powf(2.2) * 1.55)).max(0.0)
    };
    let between = |low: f32, high: f32, more: f32| {
        // Steps wider than the bevel of whoever cuts it from wood.
        let steps = ((high - low) * 42.0).clamp(1.0, 14.0) as i32;
        let height = |k: i32| low + (high - low) * k as f32 / steps as f32;
        let mut line: Vec<Vec2> = (0..=steps)
            .map(|k| Vec2::new(wide(height(k)) + more, height(k)))
            .collect();
        // A pointed end is one point, not two.
        let back = if wide(high) + more < 1e-3 {
            steps - 1
        } else {
            steps
        };
        line.extend(
            (0..=back)
                .rev()
                .map(|k| Vec2::new(-wide(height(k)) - more, height(k))),
        );
        line
    };
    out.push((2, CREAM, between(-0.62, 0.8, 0.0)));
    // Paint goes a hair around the edge of the hull.
    out.push((3, RED, between(0.5, 0.8, 0.012)));
    out.push((3, RED, between(-0.38, -0.3, 0.012)));
    out.push((3, RED, circle(Vec2::new(0.0, 0.14), 0.13, 28)));
    out.push((4, [92, 184, 214], circle(Vec2::new(0.0, 0.14), 0.09, 24)));
    out
}
