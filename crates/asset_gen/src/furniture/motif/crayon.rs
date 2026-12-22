//! The two crayon drawings on the walls: a house with two people, and a racing car that wins.

use super::Shape;
use crate::furniture::shapes::circle;
use bevy::prelude::*;

/// A crayon line of this width through some points, a little uneven.
fn stroke(points: &[(f32, f32)], width: f32) -> Vec<Vec2> {
    let p: Vec<Vec2> = points.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    let step = |i: usize| (p[(i + 1).min(p.len() - 1)] - p[i]).normalize_or_zero();
    let side = |i: usize| {
        let (before, after) = (if i > 0 { step(i - 1) } else { step(0) }, step(i));
        let along = (before + after).normalize_or(before);
        // Longer at a bend, so the line keeps its width.
        let stretch = (1.0 / along.dot(before).max(0.4)).min(1.8);
        let uneven = 1.0 + 0.18 * ((i * 7 + 3) as f32).sin();
        along.perp() * (width / 2.0 * stretch * uneven)
    };
    let left = (0..p.len()).map(|i| p[i] + side(i));
    let right = (0..p.len()).rev().map(|i| p[i] - side(i));
    left.chain(right).collect()
}

fn polygon<const N: usize>(points: [(f32, f32); N]) -> Vec<Vec2> {
    points.map(|(x, y)| Vec2::new(x, y)).to_vec()
}

/// Rays around a sun.
fn sunshine(out: &mut Vec<Shape>, at: Vec2, radius: f32, from: f32, to: f32) {
    const YELLOW: [u8; 3] = [250, 200, 50];
    out.push((1, YELLOW, circle(at, radius, 20)));
    for k in 0..7 {
        let d = Vec2::from_angle(from + (to - from) * k as f32 / 6.0);
        let (a, c) = (
            at + d * radius * 1.25,
            at + d * radius * (1.8 + 0.3 * (k % 2) as f32),
        );
        out.push((1, YELLOW, stroke(&[(a.x, a.y), (c.x, c.y)], 0.045)));
    }
}

pub(super) fn house() -> Vec<Shape> {
    const RED: [u8; 3] = [212, 62, 54];
    const BLUE: [u8; 3] = [62, 116, 200];
    const GREEN: [u8; 3] = [84, 172, 74];
    const BROWN: [u8; 3] = [138, 90, 56];
    let mut out = Vec::new();
    sunshine(&mut out, Vec2::new(0.58, 1.0), 0.17, 2.4, 5.6);
    let grass: Vec<(f32, f32)> = (0..27)
        .map(|i| {
            (
                -0.9 + i as f32 * 0.069,
                if i % 2 == 0 { -0.78 } else { -0.66 },
            )
        })
        .collect();
    out.push((3, GREEN, stroke(&grass, 0.05)));
    // Walls and roof, each line drawn by itself; they do not quite meet.
    out.push((
        1,
        RED,
        stroke(&[(-0.72, 0.14), (-0.7, -0.3), (-0.71, -0.74)], 0.055),
    ));
    out.push((
        1,
        RED,
        stroke(&[(0.14, 0.16), (0.12, -0.28), (0.14, -0.75)], 0.055),
    ));
    out.push((
        1,
        RED,
        stroke(&[(-0.78, 0.13), (-0.3, 0.15), (0.2, 0.12)], 0.055),
    ));
    out.push((
        2,
        BROWN,
        polygon([(-0.86, 0.17), (0.28, 0.16), (-0.27, 0.68)]),
    ));
    out.push((
        2,
        BROWN,
        polygon([(-0.02, 0.36), (0.1, 0.27), (0.11, 0.7), (-0.03, 0.71)]),
    ));
    let smoke: Vec<(f32, f32)> = (0..16)
        .map(|i| {
            let t = i as f32 / 15.0;
            (0.05 + 0.1 * (t * 9.0).sin() * (0.4 + t), 0.8 + 0.42 * t)
        })
        .collect();
    out.push((1, [120, 124, 136], stroke(&smoke, 0.035)));
    out.push((
        1,
        BLUE,
        polygon([
            (-0.62, -0.02),
            (-0.41, -0.01),
            (-0.4, -0.23),
            (-0.61, -0.22),
        ]),
    ));
    out.push((
        1,
        BLUE,
        polygon([(-0.16, -0.01), (0.04, -0.02), (0.03, -0.24), (-0.15, -0.22)]),
    ));
    out.push((
        2,
        BROWN,
        polygon([
            (-0.4, -0.32),
            (-0.18, -0.31),
            (-0.17, -0.76),
            (-0.41, -0.76),
        ]),
    ));
    // Two people, one of them small, hand in hand.
    for (x, tall, color) in [(0.46f32, 0.62f32, BLUE), (0.78, 0.44, RED)] {
        let (feet, hip, neck) = (-0.76, -0.76 + tall * 0.36, -0.76 + tall * 0.74);
        out.push((
            1,
            [238, 186, 150],
            circle(Vec2::new(x, neck + tall * 0.17), tall * 0.17, 16),
        ));
        out.push((2, color, stroke(&[(x, neck + 0.01), (x + 0.01, hip)], 0.05)));
        out.push((
            1,
            color,
            stroke(&[(x - 0.1, feet), (x, hip + 0.02), (x + 0.1, feet)], 0.04),
        ));
        let hand = neck - tall * 0.2;
        out.push((
            1,
            color,
            stroke(
                &[(x - 0.16, hand), (x, neck - 0.04), (x + 0.16, hand)],
                0.04,
            ),
        ));
    }
    out
}

pub(super) fn fast_car() -> Vec<Shape> {
    const GREEN: [u8; 3] = [56, 164, 92];
    const ORANGE: [u8; 3] = [244, 132, 40];
    const BLACK: [u8; 3] = [48, 48, 56];
    const SKY: [u8; 3] = [120, 190, 232];
    let mut out = Vec::new();
    sunshine(&mut out, Vec2::new(-1.5, 0.95), 0.2, 3.4, 6.4);
    out.push((
        1,
        BLACK,
        stroke(
            &[(-1.9, -0.86), (-0.6, -0.9), (0.7, -0.85), (1.9, -0.9)],
            0.06,
        ),
    ));
    let flames = [
        (-1.12, -0.12),
        (-1.5, 0.0),
        (-1.36, -0.16),
        (-1.8, -0.28),
        (-1.4, -0.34),
        (-1.6, -0.52),
        (-1.1, -0.5),
    ];
    out.push((1, ORANGE, polygon(flames)));
    let body = [
        (-1.16, -0.58),
        (1.24, -0.6),
        (1.34, -0.3),
        (1.0, -0.1),
        (0.56, 0.0),
        (0.3, 0.36),
        (-0.4, 0.38),
        (-0.66, 0.02),
        (-1.02, 0.02),
        (-1.06, 0.3),
        (-1.24, 0.32),
        (-1.2, -0.1),
    ];
    out.push((2, GREEN, polygon(body)));
    out.push((
        3,
        SKY,
        polygon([(0.4, 0.02), (0.2, 0.28), (-0.02, 0.28), (-0.02, 0.02)]),
    ));
    out.push((
        3,
        SKY,
        polygon([(-0.12, 0.02), (-0.12, 0.29), (-0.34, 0.29), (-0.5, 0.02)]),
    ));
    // The number on the door.
    out.push((3, [250, 250, 246], circle(Vec2::new(0.02, -0.3), 0.23, 24)));
    out.push((
        4,
        BLACK,
        stroke(
            &[
                (-0.02, -0.15),
                (-0.13, -0.24),
                (-0.14, -0.4),
                (-0.04, -0.44),
                (-0.01, -0.34),
                (-0.09, -0.3),
            ],
            0.04,
        ),
    ));
    out.push((
        4,
        BLACK,
        stroke(&[(0.08, -0.16), (0.05, -0.33), (0.19, -0.33)], 0.04),
    ));
    out.push((5, BLACK, stroke(&[(0.15, -0.22), (0.15, -0.45)], 0.04)));
    for x in [-0.72f32, 0.82] {
        out.push((3, BLACK, circle(Vec2::new(x, -0.6), 0.27, 22)));
        out.push((
            4,
            [214, 214, 208],
            circle(Vec2::new(x + 0.01, -0.59), 0.12, 14),
        ));
    }
    // It is so fast that the air has lines.
    for (x, y, long) in [
        (-1.86, 0.36, 0.5),
        (-1.7, 0.18, 0.36),
        (0.9, 0.42, 0.44),
        (1.0, 0.6, 0.6),
    ] {
        out.push((
            1,
            SKY,
            stroke(&[(x, y), (x + long * 0.5, y + 0.02), (x + long, y)], 0.04),
        ));
    }
    let cup = [
        (1.42, 0.98),
        (1.82, 0.98),
        (1.76, 0.68),
        (1.65, 0.6),
        (1.65, 0.48),
        (1.76, 0.42),
        (1.48, 0.42),
        (1.59, 0.48),
        (1.59, 0.6),
        (1.48, 0.68),
    ];
    out.push((1, [240, 184, 44], polygon(cup)));
    out
}
