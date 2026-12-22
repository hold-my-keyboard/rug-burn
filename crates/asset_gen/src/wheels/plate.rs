//! Plates with windows: the spokes of a rim, the disc of a road wheel, a brake disc with holes.
//!
//! A cast wheel is one piece of metal with holes in it, so that is how it is modelled: the disc is
//! split into cells that share their borders, every cell has a window with round corners, and what is
//! left between the windows are the spokes. The front follows any relief, window edges are rounded,
//! and the whole thing is one closed surface without a visible joint.

use super::kit::{finish, inset, pattern};
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// A hole with rounded corners. The inside of the shape is empty.
#[derive(Clone, Debug)]
pub struct Window {
    core: Vec<Vec2>,
    round: f32,
}

impl Window {
    /// `corners` counter-clockwise, all of them rounded with radius `round`.
    pub fn new(corners: &[Vec2], round: f32) -> Self {
        Self {
            core: inset(corners, round),
            round,
        }
    }

    pub fn circle(center: Vec2, radius: f32) -> Self {
        let tiny = radius * 0.02;
        let core = (0..3)
            .map(|i| center + Vec2::from_angle(i as f32 / 3.0 * TAU) * tiny)
            .collect();
        Self {
            core,
            round: radius - tiny * 0.5,
        }
    }

    /// The window turned around the axle, by an angle given as a unit vector.
    pub fn turned(self, turn: Vec2) -> Self {
        Self {
            core: self.core.iter().map(|p| turn.rotate(*p)).collect(),
            round: self.round,
        }
    }

    /// Distance to the edge of the hole, negative inside it.
    pub fn distance(&self, p: Vec2) -> f32 {
        polygon_distance(&self.core, p) - self.round
    }

    fn center(&self) -> Vec2 {
        self.core.iter().copied().sum::<Vec2>() / self.core.len().max(1) as f32
    }
}

/// Signed distance to a simple polygon, negative inside.
fn polygon_distance(corners: &[Vec2], p: Vec2) -> f32 {
    let mut nearest = f32::MAX;
    let mut inside = false;
    let mut b = corners[corners.len() - 1];
    for &a in corners {
        let edge = b - a;
        let to = p - a;
        let along = (to.dot(edge) / edge.length_squared().max(1e-12)).clamp(0.0, 1.0);
        nearest = nearest.min((to - edge * along).length_squared());
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        b = a;
    }
    nearest.sqrt() * if inside { -1.0 } else { 1.0 }
}

/// One region of the plate.
#[derive(Clone, Debug)]
pub struct Cell {
    /// Border, counter-clockwise seen from the front. Neighbours must share border points exactly.
    pub border: Vec<Vec2>,
    pub window: Option<Window>,
}

/// The shape of the metal around the windows. Positions are in the wheel plane: `x` is up, `y` is
/// towards `+Z`, seen from the front (`+X`) angles grow counter-clockwise.
pub struct Relief<'a> {
    /// Height of the front and the back face. Must agree on both sides of a border.
    pub front: &'a dyn Fn(Vec2) -> f32,
    pub back: &'a dyn Fn(Vec2) -> f32,
    /// Rounding of the window edges at the front; the back gets half of it.
    pub bevel: f32,
    pub bevel_steps: u32,
    /// Rows of faces between a window edge and the border.
    pub rows: u32,
}

/// A point of the wheel plane at height `x` along the axle.
fn lift(p: Vec2, x: f32) -> Vec3 {
    Vec3::new(x, p.x, p.y)
}

/// Builds `count` copies of a sector around the axle. The cells tile the sector; borders that no
/// other cell shares get a wall.
pub fn plate(sector: &[Cell], count: u32, relief: &Relief) -> MeshData {
    let mut raw = MeshData::default();
    for cell in sector {
        mesh_cell(&mut raw, cell, relief);
    }
    let edges: Vec<(Vec2, Vec2)> = sector
        .iter()
        .flat_map(|cell| {
            let n = cell.border.len();
            (0..n).map(move |i| (cell.border[i], cell.border[(i + 1) % n]))
        })
        .collect();
    // An edge is shared when another one, here or in the sector before or after, has its middle in
    // the same place.
    let step = TAU / count as f32;
    let (one_back, one_ahead) = (Vec2::from_angle(-step), Vec2::from_angle(step));
    let middles: Vec<Vec2> = edges.iter().map(|(a, b)| (*a + *b) * 0.5).collect();
    let shared = |i: usize| {
        let near = |p: Vec2, q: Vec2| p.distance_squared(q) < 1e-8;
        let here = middles[i];
        let (back, ahead) = (one_back.rotate(here), one_ahead.rotate(here));
        middles.iter().enumerate().any(|(j, &other)| {
            near(back, other) || near(ahead, other) || (i != j && near(here, other))
        })
    };
    for (i, &(a, b)) in edges.iter().enumerate() {
        if shared(i) {
            continue;
        }
        let uv = |p: Vec2, x: f32| Vec2::new(p.x + p.y, x);
        let (fa, fb) = ((relief.front)(a), (relief.front)(b));
        let (ba, bb) = ((relief.back)(a), (relief.back)(b));
        raw.quad(
            [lift(b, fb), lift(a, fa), lift(a, ba), lift(b, bb)],
            [uv(b, fb), uv(a, fa), uv(a, ba), uv(b, bb)],
        );
    }
    finish(&pattern(&raw, count, 0.0), 32.0)
}

fn mesh_cell(out: &mut MeshData, cell: &Cell, relief: &Relief) {
    let n = cell.border.len();
    // Every border point owns a line that runs over the front to the window, through it, and back
    // over the rear face to the border.
    let lines: Vec<Vec<(Vec2, f32)>> = match &cell.window {
        Some(window) => {
            let center = window.center();
            cell.border
                .iter()
                .map(|&b| window_line(window, center, b, relief))
                .collect()
        }
        None => {
            let center = cell.border.iter().copied().sum::<Vec2>() / n as f32;
            let rows = relief.rows.max(1);
            cell.border
                .iter()
                .map(|&b| {
                    let at = |k: u32| b.lerp(center, k as f32 / rows as f32);
                    let front = (0..=rows).map(|k| (at(k), (relief.front)(at(k))));
                    let back = (0..=rows).rev().map(|k| (at(k), (relief.back)(at(k))));
                    front.chain(back).collect()
                })
                .collect()
        }
    };
    let rows = lines[0].len();
    let base = out.positions.len() as u32;
    for line in &lines {
        for &(p, x) in line {
            out.vertex(lift(p, x), Vec3::X, Vec2::new(p.x, p.y + x));
        }
    }
    let at = |line: usize, row: usize| base + (line % n * rows + row) as u32;
    for i in 0..n {
        for j in 0..rows - 1 {
            // Two neighbouring lines meet in one point at the middle of a windowless cell; `finish`
            // drops the empty triangles.
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            out.triangle(a, b, c);
            out.triangle(a, c, d);
        }
    }
}

/// From a border point over the front face, around the edge of the window and back to the border on
/// the rear face, as (place in the plane, height along the axle).
fn window_line(window: &Window, center: Vec2, border: Vec2, relief: &Relief) -> Vec<(Vec2, f32)> {
    let point = |t: f32| center.lerp(border, t);
    let room = window.distance(border).max(1e-4);
    // Where on the way to the border the window edge is `d` away.
    let find = |d: f32| {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..18 {
            let mid = 0.5 * (lo + hi);
            if window.distance(point(mid)) < d {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    };
    let steps = relief.bevel_steps.max(1);
    let rows = relief.rows.max(1);
    let mut line = Vec::new();
    for (face, bevel, sign) in [
        (relief.front, relief.bevel, 1.0),
        (relief.back, relief.bevel * 0.5, -1.0),
    ] {
        let b = bevel.min(room * 0.9);
        let start = find(b);
        let mut half: Vec<(Vec2, f32)> = (0..rows)
            .map(|k| {
                let p = point(1.0 + (start - 1.0) * k as f32 / rows as f32);
                (p, face(p))
            })
            .collect();
        for k in 0..=steps {
            let angle = FRAC_PI_2 * k as f32 / steps as f32;
            let p = point(find(b * (1.0 - angle.sin())));
            half.push((p, face(p) - sign * b * (1.0 - angle.cos())));
        }
        if sign < 0.0 {
            half.reverse();
        }
        line.extend(half);
    }
    line
}

/// Points along a border: an arc of radius `r` from `from` to `to` radians, both ends included.
pub fn arc(r: f32, from: f32, to: f32, steps: u32) -> Vec<Vec2> {
    (0..=steps)
        .map(|i| Vec2::from_angle(from + (to - from) * i as f32 / steps as f32) * r)
        .collect()
}

/// Points of a straight line, without the last one.
pub fn line(a: Vec2, b: Vec2, steps: u32) -> impl Iterator<Item = Vec2> {
    (0..steps).map(move |i| a.lerp(b, i as f32 / steps as f32))
}

/// The border of a ring sector: out along one side, around, and back in along the other. `radial`
/// points along the sides, `outer` and `inner` along the arcs.
pub fn sector(r0: f32, r1: f32, half_angle: f32, radial: u32, outer: u32, inner: u32) -> Vec<Vec2> {
    let (lo, hi) = (Vec2::from_angle(-half_angle), Vec2::from_angle(half_angle));
    let mut border: Vec<Vec2> = line(lo * r0, lo * r1, radial).collect();
    border.extend(&arc(r1, -half_angle, half_angle, outer)[..outer as usize]);
    border.extend(line(hi * r1, hi * r0, radial));
    border.extend(&arc(r0, half_angle, -half_angle, inner)[..inner as usize]);
    border
}

#[cfg(test)]
mod tests {
    use super::super::kit::{open_edges, signed_volume};
    use super::*;

    #[test]
    fn a_plate_with_windows_is_one_closed_solid() {
        let half = TAU / 10.0;
        let window: Vec<Vec2> = sector(0.35, 0.85, half * 0.7, 6, 8, 5);
        let cell = Cell {
            border: sector(0.2, 1.0, half, 8, 12, 8),
            window: Some(Window::new(&window, 0.06)),
        };
        let front = |p: Vec2| 0.1 - 0.05 * p.length();
        let back = |p: Vec2| front(p) - 0.08;
        let relief = Relief {
            front: &front,
            back: &back,
            bevel: 0.02,
            bevel_steps: 2,
            rows: 2,
        };
        let mesh = plate(&[cell], 5, &relief);
        assert_eq!(open_edges(&mesh), 0);
        assert!(signed_volume(&mesh) > 0.0);
        let disc = std::f32::consts::PI * (1.0 - 0.04) * 0.08;
        assert!(signed_volume(&mesh) < disc * 0.8, "the windows are open");
    }

    #[test]
    fn polygon_distance_has_the_right_sign_and_size() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        assert!((polygon_distance(&square, Vec2::new(0.5, 0.4)) + 0.4).abs() < 1e-5);
        assert!((polygon_distance(&square, Vec2::new(1.5, 0.5)) - 0.5).abs() < 1e-5);
    }
}
