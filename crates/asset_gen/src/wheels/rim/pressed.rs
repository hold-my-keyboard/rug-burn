//! Wheel centres pressed from one sheet of steel: a turned dish with a ring of windows punched through
//! a straight stretch of it. One closed surface, exact where it is round and flat where it is flat.

use crate::mesh::MeshData;
use crate::wheels::kit::{Rp, finish, revolve};
use crate::wheels::plate::arc;
use crate::wheels::stamp;
use bevy::prelude::*;
use std::f32::consts::PI;

/// Edges of one sector along its two arcs. Even, so that the turned parts have the same corners.
const EDGES: u32 = 4;
/// Bends flatter than this many degrees look round.
const CREASE: f32 = 38.0;

pub struct Pressed<'a> {
    /// The front of the sheet from the middle outwards: radius and height along the axle.
    pub line: &'a [(f32, f32)],
    /// The windows lie between this point of the line and the next one.
    pub band: usize,
    pub thick: f32,
    /// Number of windows, and the half of one, as [`stamp::sector`] wants it.
    pub count: u32,
    pub window: Vec<Vec2>,
    /// Rounding of the window edges.
    pub bevel: f32,
}

impl Pressed<'_> {
    pub fn build(&self) -> MeshData {
        let half = PI / self.count as f32;
        let segments = self.count * EDGES;
        let front = |p: &(f32, f32)| Rp {
            r: p.0,
            a: p.1,
            hard: false,
        };
        let back = |p: &(f32, f32)| Rp {
            r: p.0,
            a: p.1 - self.thick,
            hard: false,
        };
        let (inner, outer) = self.line.split_at(self.band + 1);
        let (Some(from), Some(to)) = (inner.last(), outer.first()) else {
            return MeshData::default();
        };
        // Both turned parts are open towards the band.
        let middle: Vec<Rp> = inner
            .iter()
            .rev()
            .map(front)
            .chain(inner.iter().map(back))
            .collect();
        let edge: Vec<Rp> = outer
            .iter()
            .map(back)
            .chain(outer.iter().rev().map(front))
            .collect();
        let mut raw = revolve(&middle, segments);
        raw.append(&revolve(&edge, segments), Transform::IDENTITY);

        let sector = stamp::sector(
            half,
            &arc(to.0, -half, half, EDGES),
            std::slice::from_ref(&self.window),
            from.0,
            EDGES,
        );
        let sector = stamp::open_rings(sector, from.0, to.0);
        let mut band = stamp::pressing(&sector, self.count, -self.thick, 0.0, self.bevel, 2);
        for p in &mut band.positions {
            let t = (p.yz().length() - from.0) / (to.0 - from.0);
            p.x += from.1 + (to.1 - from.1) * t;
        }
        raw.append(&band, Transform::IDENTITY);
        finish(&raw, CREASE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::kit::{open_edges, signed_volume};
    use crate::wheels::stamp::half_circle;

    #[test]
    fn a_pressed_wheel_is_one_closed_surface() {
        let line = [(0.1, 0.0), (0.3, 0.0), (0.45, 0.1), (0.7, 0.0), (0.9, -0.1)];
        let mesh = Pressed {
            line: &line,
            band: 2,
            thick: 0.04,
            count: 9,
            window: half_circle(PI / 9.0, 0.57, 0.07, 6),
            bevel: 0.01,
        }
        .build();
        assert_eq!(open_edges(&mesh), 0);
        let full = PI * (0.81 - 0.01) * 0.04;
        let volume = signed_volume(&mesh);
        assert!(
            volume > full * 0.8 && volume < full * 0.98,
            "{volume} of {full}"
        );
    }
}
