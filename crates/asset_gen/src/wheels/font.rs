//! Raised lettering for tyre side walls: a plain stroke font drawn in code, so the words are ours.

use crate::mesh::MeshData;
use bevy::prelude::*;

type Stroke = &'static [(f32, f32)];

/// Height of a capital in grid cells, including half a stroke above and below.
const CAPITAL: f32 = 4.7;
/// Thickness of a stroke and distance between two letters, in cells.
const THICK: f32 = 0.74;
const ADVANCE: f32 = 3.25;

/// Letters on a grid two cells wide and four tall; `y` points up.
#[rustfmt::skip]
fn strokes(c: char) -> &'static [Stroke] {
    match c {
        'A' => &[&[(0., 0.), (0., 3.), (1., 4.), (2., 3.), (2., 0.)], &[(0., 2.), (2., 2.)]],
        'B' => &[
            &[(0., 0.), (0., 4.), (1.4, 4.), (2., 3.5), (2., 2.5), (1.4, 2.), (0., 2.)],
            &[(1.4, 2.), (2., 1.5), (2., 0.5), (1.4, 0.), (0., 0.)],
        ],
        'C' => &[&[
            (2., 3.4), (1.4, 4.), (0.6, 4.), (0., 3.4), (0., 0.6), (0.6, 0.), (1.4, 0.), (2., 0.6),
        ]],
        'D' => &[&[(0., 0.), (0., 4.), (1.2, 4.), (2., 3.2), (2., 0.8), (1.2, 0.), (0., 0.)]],
        'E' => &[&[(2., 4.), (0., 4.), (0., 0.), (2., 0.)], &[(0., 2.), (1.5, 2.)]],
        'F' => &[&[(2., 4.), (0., 4.), (0., 0.)], &[(0., 2.), (1.5, 2.)]],
        'G' => &[&[
            (2., 3.4), (1.4, 4.), (0.6, 4.), (0., 3.4), (0., 0.6), (0.6, 0.), (1.4, 0.), (2., 0.6),
            (2., 2.), (1., 2.),
        ]],
        'H' => &[&[(0., 0.), (0., 4.)], &[(2., 0.), (2., 4.)], &[(0., 2.), (2., 2.)]],
        'I' => &[&[(1., 0.), (1., 4.)], &[(0.3, 4.), (1.7, 4.)], &[(0.3, 0.), (1.7, 0.)]],
        'J' => &[&[(2., 4.), (2., 0.6), (1.4, 0.), (0.6, 0.), (0., 0.6)]],
        'K' => &[&[(0., 0.), (0., 4.)], &[(2., 4.), (0., 2.)], &[(0.5, 2.5), (2., 0.)]],
        'L' => &[&[(0., 4.), (0., 0.), (2., 0.)]],
        'M' => &[&[(0., 0.), (0., 4.), (1., 2.4), (2., 4.), (2., 0.)]],
        'N' => &[&[(0., 0.), (0., 4.), (2., 0.), (2., 4.)]],
        'O' => &[&[
            (0., 0.6), (0., 3.4), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 0.6), (1.4, 0.), (0.6, 0.),
            (0., 0.6),
        ]],
        'P' => &[&[(0., 0.), (0., 4.), (1.4, 4.), (2., 3.4), (2., 2.6), (1.4, 2.), (0., 2.)]],
        'Q' => &[
            &[
                (0., 0.6), (0., 3.4), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 0.6), (1.4, 0.),
                (0.6, 0.), (0., 0.6),
            ],
            &[(1.2, 1.), (2., 0.)],
        ],
        'R' => &[
            &[(0., 0.), (0., 4.), (1.4, 4.), (2., 3.4), (2., 2.6), (1.4, 2.), (0., 2.)],
            &[(0.8, 2.), (2., 0.)],
        ],
        'S' => &[&[
            (2., 3.4), (1.4, 4.), (0.6, 4.), (0., 3.4), (0., 2.6), (0.6, 2.), (1.4, 2.), (2., 1.4),
            (2., 0.6), (1.4, 0.), (0.6, 0.), (0., 0.6),
        ]],
        'T' => &[&[(0., 4.), (2., 4.)], &[(1., 4.), (1., 0.)]],
        'U' => &[&[(0., 4.), (0., 0.6), (0.6, 0.), (1.4, 0.), (2., 0.6), (2., 4.)]],
        'V' => &[&[(0., 4.), (1., 0.), (2., 4.)]],
        'W' => &[&[(0., 4.), (0.5, 0.), (1., 2.), (1.5, 0.), (2., 4.)]],
        'X' => &[&[(0., 4.), (2., 0.)], &[(0., 0.), (2., 4.)]],
        'Y' => &[&[(0., 4.), (1., 2.), (2., 4.)], &[(1., 2.), (1., 0.)]],
        'Z' => &[&[(0., 4.), (2., 4.), (0., 0.), (2., 0.)]],
        '0' => &[&[
            (0., 0.6), (0., 3.4), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 0.6), (1.4, 0.), (0.6, 0.),
            (0., 0.6),
        ]],
        '1' => &[&[(0.4, 3.2), (1.2, 4.), (1.2, 0.)], &[(0.4, 0.), (2., 0.)]],
        '2' => &[&[(0., 3.4), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 2.6), (0., 0.), (2., 0.)]],
        '3' => &[
            &[(0., 3.6), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 2.6), (1.4, 2.), (0.8, 2.)],
            &[(1.4, 2.), (2., 1.4), (2., 0.6), (1.4, 0.), (0.6, 0.), (0., 0.4)],
        ],
        '4' => &[&[(1.6, 0.), (1.6, 4.), (0., 1.2), (2., 1.2)]],
        '5' => &[&[
            (2., 4.), (0.2, 4.), (0., 2.2), (1.2, 2.5), (2., 1.9), (2., 0.7), (1.4, 0.), (0.6, 0.),
            (0., 0.5),
        ]],
        '6' => &[&[
            (1.8, 4.), (0.6, 3.6), (0., 2.4), (0., 0.6), (0.6, 0.), (1.4, 0.), (2., 0.6), (2., 1.6),
            (1.4, 2.2), (0.6, 2.2), (0., 1.6),
        ]],
        '7' => &[&[(0., 4.), (2., 4.), (0.8, 0.)]],
        '8' => &[
            &[
                (0.6, 2.), (0., 2.6), (0., 3.4), (0.6, 4.), (1.4, 4.), (2., 3.4), (2., 2.6),
                (1.4, 2.), (0.6, 2.),
            ],
            &[
                (0.6, 2.), (0., 1.4), (0., 0.6), (0.6, 0.), (1.4, 0.), (2., 0.6), (2., 1.4),
                (1.4, 2.),
            ],
        ],
        '9' => &[&[
            (0.2, 0.), (1.4, 0.4), (2., 1.6), (2., 3.4), (1.4, 4.), (0.6, 4.), (0., 3.4), (0., 2.4),
            (0.6, 1.8), (1.4, 1.8), (2., 2.4),
        ]],
        '-' => &[&[(0.2, 2.), (1.8, 2.)]],
        '/' => &[&[(0., 0.), (2., 4.)]],
        '.' => &[&[(1., 0.), (1., 0.2)]],
        _ => &[],
    }
}

/// Text as raised solids lying in the XY plane, the baseline on `y = 0`, running along `+X` from the
/// origin. `height` is that of the capitals; strokes stand from `-sink` to `raise` in `z`. Returns
/// the mesh, whose normals still have to be worked out, and the width of the line.
pub fn text(line: &str, height: f32, raise: f32, sink: f32) -> (MeshData, f32) {
    let cell = height / CAPITAL;
    let mut out = MeshData::default();
    let mut x = 0.0;
    for c in line.chars() {
        if c == ' ' {
            x += ADVANCE * 0.65;
            continue;
        }
        for stroke in strokes(c.to_ascii_uppercase()) {
            let origin = Vec2::new(x + THICK * 0.5, THICK * 0.5);
            let points: Vec<Vec2> = stroke
                .iter()
                .map(|&(u, v)| (Vec2::new(u, v) + origin) * cell)
                .collect();
            ribbon(&mut out, &points, THICK * cell * 0.5, raise, sink);
        }
        x += ADVANCE;
    }
    (out, width(line, height))
}

/// How wide a line of text is.
pub fn width(line: &str, height: f32) -> f32 {
    let cells: f32 = line
        .chars()
        .map(|c| if c == ' ' { ADVANCE * 0.65 } else { ADVANCE })
        .sum();
    (cells - ADVANCE + 2.0 + THICK).max(0.0) * height / CAPITAL
}

/// A flat bar along a line of points, `half` to each side, with a chamfered top. Closed when the
/// last point is the first one again.
fn ribbon(out: &mut MeshData, points: &[Vec2], half: f32, raise: f32, sink: f32) {
    let closed = points.len() > 2 && points[0].distance(points[points.len() - 1]) < 1e-5;
    let points = if closed {
        &points[..points.len() - 1]
    } else {
        points
    };
    let n = points.len();
    let direction = |i: usize| (points[(i + 1) % n] - points[i % n]).normalize_or(Vec2::X);
    let chamfer = (raise * 0.45).min(half * 0.5);
    // Cross section: (share of the half width, height), from the left foot over the top to the right.
    let shape = [
        (half, -sink),
        (half, raise - chamfer),
        (half - chamfer, raise),
        (chamfer - half, raise),
        (-half, raise - chamfer),
        (-half, -sink),
    ];
    let base = out.positions.len() as u32;
    for (i, &p) in points.iter().enumerate() {
        let first = !closed && i == 0;
        let last = !closed && i == n - 1;
        let into = if first {
            direction(0)
        } else {
            direction(i + n - 1)
        };
        let onward = if last { into } else { direction(i) };
        let left = |d: Vec2| Vec2::new(-d.y, d.x);
        // Mitred joint, held back on sharp turns.
        let joint = (left(into) + left(onward)).normalize_or(left(into));
        let stretch = 1.0 / joint.dot(left(into)).max(0.5);
        // Open ends reach half a stroke further, so corners made of two strokes close.
        let end = if first {
            -half
        } else if last {
            half
        } else {
            0.0
        };
        for (side, z) in shape {
            let at = p + joint * side * stretch + into * end;
            out.vertex(at.extend(z), Vec3::Z, at);
        }
    }
    let k = shape.len() as u32;
    let spans = if closed { n } else { n - 1 } as u32;
    for i in 0..spans {
        let (a, b) = (base + i * k, base + (i + 1) % n as u32 * k);
        for j in 0..k {
            let next = (j + 1) % k;
            out.triangle(a + j, a + next, b + next);
            out.triangle(a + j, b + next, b + j);
        }
    }
    if !closed {
        let end = base + (n as u32 - 1) * k;
        for j in 1..k - 1 {
            out.triangle(base, base + j + 1, base + j);
            out.triangle(end, end + j, end + j + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::kit::{open_edges, signed_volume};
    use super::*;

    #[test]
    fn every_letter_is_made_of_closed_solids() {
        for c in ('A'..='Z').chain('0'..='9') {
            for stroke in strokes(c) {
                let points: Vec<Vec2> = stroke.iter().map(|&(u, v)| Vec2::new(u, v)).collect();
                let mut solid = MeshData::default();
                ribbon(&mut solid, &points, 0.3, 0.2, 0.1);
                assert_eq!(open_edges(&solid), 0, "{c} leaks");
                assert!(signed_volume(&solid) > 0.0, "{c} is inside out");
            }
            assert!(!strokes(c).is_empty(), "{c} is missing");
        }
    }
}
