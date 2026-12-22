//! Letters and digits as flat shapes, for carving, moulding and embossing.

use super::poly::{contains, signed_area, simplify_ring};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::sync::LazyLock;

/// An outline with holes. The outline runs counter-clockwise, the holes clockwise.
#[derive(Clone, Debug, Default)]
pub struct Shape2 {
    pub outer: Vec<Vec2>,
    pub holes: Vec<Vec<Vec2>>,
}

impl Shape2 {
    pub fn solid(outer: Vec<Vec2>) -> Self {
        Self::with_holes(outer, Vec::new())
    }

    pub fn with_holes(outer: Vec<Vec2>, holes: Vec<Vec<Vec2>>) -> Self {
        Self {
            outer: super::poly::ccw(outer),
            holes: holes.into_iter().map(super::poly::cw).collect(),
        }
    }

    pub fn map(&self, f: impl Fn(Vec2) -> Vec2) -> Self {
        Self::with_holes(
            self.outer.iter().map(|p| f(*p)).collect(),
            self.holes
                .iter()
                .map(|h| h.iter().map(|p| f(*p)).collect())
                .collect(),
        )
    }
}

/// Smallest box around some shapes.
pub fn bounds(shapes: &[Shape2]) -> (Vec2, Vec2) {
    shapes
        .iter()
        .flat_map(|s| &s.outer)
        .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        })
}

/// Shapes moved and scaled to fit into a square of this half size around the origin.
pub fn fit(shapes: &[Shape2], half: f32) -> Vec<Shape2> {
    let (lo, hi) = bounds(shapes);
    let size = (hi - lo).max(Vec2::splat(1e-4));
    let scale = (2.0 * half / size.x).min(2.0 * half / size.y);
    let middle = (lo + hi) / 2.0;
    shapes
        .iter()
        .map(|s| s.map(|p| (p - middle) * scale))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Heavy letters with serifs, as on wooden blocks.
    Serif,
    /// Plain bold letters, as on rulers and moulded plastic.
    Sans,
}

struct Glyph {
    advance: f32,
    rings: Vec<Vec<Vec2>>,
}

type Table = HashMap<char, Glyph>;

static SERIF: LazyLock<Table> = LazyLock::new(|| parse(include_str!("serif.txt")));
static SANS: LazyLock<Table> = LazyLock::new(|| parse(include_str!("sans.txt")));

/// One line of text as shapes. Capitals are `height` high and stand on `y = 0`; the line is centred on
/// `x = 0`. Characters that are not in the table (including blanks) leave a gap.
pub fn text(line: &str, face: Face, height: f32) -> Vec<Shape2> {
    let table: &Table = match face {
        Face::Serif => &SERIF,
        Face::Sans => &SANS,
    };
    let scale = height / 1000.0;
    let mut x = 0.0;
    let mut out = Vec::new();
    for c in line.chars() {
        let Some(glyph) = table.get(&c.to_ascii_uppercase()) else {
            x += 350.0;
            continue;
        };
        // Coarser for small letters: nobody sees the corners of a curve 0.01 wide.
        let tolerance = (0.004 / scale).clamp(2.0, 14.0);
        let rings: Vec<Vec<Vec2>> = glyph
            .rings
            .iter()
            .map(|r| {
                simplify_ring(r, tolerance)
                    .into_iter()
                    .map(|p| (p + Vec2::new(x, 0.0)) * scale)
                    .collect()
            })
            .collect();
        out.extend(nest(rings));
        x += glyph.advance;
    }
    let half = x * scale / 2.0;
    out.iter()
        .map(|s| s.map(|p| p - Vec2::new(half, 0.0)))
        .collect()
}

/// Sorts loose rings into outlines and the holes inside them.
fn nest(rings: Vec<Vec<Vec2>>) -> Vec<Shape2> {
    let depth = |i: usize| {
        (0..rings.len())
            .filter(|&j| j != i && contains(&rings[j], rings[i][0]))
            .count()
    };
    let outers: Vec<usize> = (0..rings.len()).filter(|&i| depth(i) % 2 == 0).collect();
    outers
        .iter()
        .map(|&o| {
            let holes = (0..rings.len())
                .filter(|h| !outers.contains(h) && contains(&rings[o], rings[*h][0]))
                .map(|h| rings[h].clone())
                .collect();
            Shape2::with_holes(rings[o].clone(), holes)
        })
        .collect()
}

fn parse(table: &str) -> Table {
    let mut out = Table::default();
    for line in table.lines().filter(|l| !l.starts_with("# ")) {
        let mut words = line.split_ascii_whitespace();
        let (Some(name), Some(advance)) = (words.next(), words.next()) else {
            continue;
        };
        let (Some(c), Ok(advance)) = (name.chars().next(), advance.parse()) else {
            continue;
        };
        let rings = outline(words);
        out.insert(c, Glyph { advance, rings });
    }
    out
}

/// Reads path commands and flattens the curves.
fn outline<'a>(words: impl Iterator<Item = &'a str>) -> Vec<Vec<Vec2>> {
    let words: Vec<&str> = words.collect();
    let mut rings = Vec::new();
    let mut ring: Vec<Vec2> = Vec::new();
    let mut i = 0;
    let point = |i: usize| {
        let n = |k: usize| {
            words
                .get(k)
                .and_then(|w| w.parse::<f32>().ok())
                .unwrap_or(0.0)
        };
        Vec2::new(n(i), n(i + 1))
    };
    while i < words.len() {
        match words[i] {
            "M" | "L" => {
                ring.push(point(i + 1));
                i += 3;
            }
            "Q" => {
                let from = ring.last().copied().unwrap_or_default();
                let (control, to) = (point(i + 1), point(i + 3));
                let steps = (from.distance(control) + control.distance(to)) / 45.0;
                let steps = steps.ceil().clamp(2.0, 8.0) as u32;
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    ring.push(from.lerp(control, t).lerp(control.lerp(to, t), t));
                }
                i += 5;
            }
            _ => {
                if ring.len() > 1 && ring[0].distance(ring[ring.len() - 1]) < 0.5 {
                    ring.pop();
                }
                if ring.len() > 2 && signed_area(&ring).abs() > 1.0 {
                    rings.push(std::mem::take(&mut ring));
                }
                ring.clear();
                i += 1;
            }
        }
    }
    rings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_have_their_holes() {
        for (face, letters) in [
            (Face::Serif, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"),
            (Face::Sans, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"),
        ] {
            for c in letters.chars() {
                let shapes = text(&c.to_string(), face, 10.0);
                assert_eq!(shapes.len(), 1, "{c}");
                let holes = match c {
                    'A' | 'D' | 'O' | 'P' | 'Q' | 'R' | '0' | '4' | '6' | '9' => 1,
                    'B' | '8' => 2,
                    _ => 0,
                };
                assert_eq!(shapes[0].holes.len(), holes, "{c}");
                let (lo, hi) = bounds(&shapes);
                assert!(hi.y > 9.5 && hi.y < 10.6 && lo.y < 0.1, "{c} {lo} {hi}");
            }
        }
    }

    #[test]
    fn a_line_is_centred() {
        let shapes = text("RUN 42", Face::Sans, 2.0);
        assert_eq!(shapes.len(), 5);
        let (lo, hi) = bounds(&shapes);
        assert!((lo.x + hi.x).abs() < 0.4 && hi.x > 3.0);
    }
}
