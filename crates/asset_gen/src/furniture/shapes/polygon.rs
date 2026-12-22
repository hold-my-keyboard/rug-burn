//! Flat outlines: making them, tidying them up, cutting them into triangles.

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Points closer together than this are one point.
const SAME: f32 = 1e-4;

/// Counter-clockwise rectangle between two corners.
pub fn rect(min: Vec2, max: Vec2) -> Vec<Vec2> {
    vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]
}

/// Points on an arc, both ends included.
pub fn arc(center: Vec2, radius: f32, from: f32, to: f32, steps: u32) -> Vec<Vec2> {
    let steps = steps.max(1);
    (0..=steps)
        .map(|i| center + Vec2::from_angle(from + (to - from) * i as f32 / steps as f32) * radius)
        .collect()
}

/// A full circle, counter-clockwise, without repeating the first point.
pub fn circle(center: Vec2, radius: f32, sides: u32) -> Vec<Vec2> {
    let sides = sides.max(3);
    (0..sides)
        .map(|i| center + Vec2::from_angle(TAU * i as f32 / sides as f32) * radius)
        .collect()
}

/// Counter-clockwise rectangle with round corners, centred on the origin.
pub fn rounded_rect(half: Vec2, radius: f32, per_corner: u32) -> Vec<Vec2> {
    let radius = radius.clamp(0.0, half.min_element() * 0.999);
    let mut out = Vec::new();
    for (corner, start) in [
        (Vec2::new(1.0, -1.0), -FRAC_PI_2),
        (Vec2::new(1.0, 1.0), 0.0),
        (Vec2::new(-1.0, 1.0), FRAC_PI_2),
        (Vec2::new(-1.0, -1.0), PI),
    ] {
        let center = corner * (half - Vec2::splat(radius));
        out.extend(arc(center, radius, start, start + FRAC_PI_2, per_corner));
    }
    out
}

/// Moves an outline.
pub fn shifted(outline: &[Vec2], by: Vec2) -> Vec<Vec2> {
    outline.iter().map(|p| *p + by).collect()
}

pub fn signed_area(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        / 2.0
}

/// Without repeated points, running counter-clockwise (or clockwise for a hole).
pub fn tidy(outline: &[Vec2], hole: bool) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(outline.len());
    for p in outline {
        if out.last().is_none_or(|q| q.distance(*p) > SAME) {
            out.push(*p);
        }
    }
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) <= SAME {
        out.pop();
    }
    if (signed_area(&out) < 0.0) != hole {
        out.reverse();
    }
    out
}

/// Cuts a counter-clockwise outline with clockwise holes into triangles. The indices count through
/// `outer` first and then through the holes one after another.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<[u32; 3]> {
    let mut points: Vec<Vec2> = outer.to_vec();
    let mut ring: Vec<usize> = (0..outer.len()).collect();
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for hole in holes {
        starts.push((points.len(), hole.len()));
        points.extend_from_slice(hole);
    }
    // Holes furthest to the right first, so a bridge never crosses a hole that is not joined yet.
    let rightmost = |&(start, len): &(usize, usize)| {
        (start..start + len).max_by(|a, b| points[*a].x.total_cmp(&points[*b].x))
    };
    let mut entries: Vec<(usize, usize, usize)> = starts
        .iter()
        .filter_map(|s| rightmost(s).map(|at| (at, s.0, s.1)))
        .collect();
    entries.sort_by(|a, b| points[b.0].x.total_cmp(&points[a.0].x));
    for (at, start, len) in entries {
        let Some(slot) = bridge(&points, &ring, points[at]) else {
            continue;
        };
        let anchor = ring[slot];
        let around = (0..=len).map(|k| start + (at - start + k) % len);
        let seam: Vec<usize> = around.chain([anchor]).collect();
        ring.splice(slot + 1..slot + 1, seam);
    }
    clip_ears(&points, ring)
}

/// Where to cut the ring open to reach a hole at `m`: the position in `ring` of a corner that `m`
/// can see to its right.
fn bridge(points: &[Vec2], ring: &[usize], m: Vec2) -> Option<usize> {
    let n = ring.len();
    let mut best: Option<(f32, usize)> = None;
    for i in 0..n {
        let (a, b) = (points[ring[i]], points[ring[(i + 1) % n]]);
        // Only edges going up have the material on their left, facing the hole.
        if !(a.y <= m.y && b.y >= m.y) || (b.y - a.y).abs() < 1e-9 {
            continue;
        }
        let x = a.x + (m.y - a.y) / (b.y - a.y) * (b.x - a.x);
        if x < m.x - SAME || best.is_some_and(|(found, _)| x >= found) {
            continue;
        }
        best = Some((x, if a.x > b.x { i } else { (i + 1) % n }));
    }
    let (x, candidate) = best?;
    let hit = Vec2::new(x, m.y);
    let p = points[ring[candidate]];
    // Another corner may stand between: take the one closest to the ray.
    let blocking = (0..n)
        .filter(|&i| {
            let q = points[ring[i]];
            q.distance(p) > SAME && q.x > m.x && in_triangle(q, m, hit, p)
        })
        .min_by(|&a, &b| {
            let slope = |i: usize| {
                let d = points[ring[i]] - m;
                d.y.abs() / d.x.max(1e-6)
            };
            slope(a).total_cmp(&slope(b))
        });
    Some(blocking.unwrap_or(candidate))
}

/// Whether `p` is in the triangle or on its border, whichever way the corners run.
fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let sides = [
        (b - a).perp_dot(p - a),
        (c - b).perp_dot(p - b),
        (a - c).perp_dot(p - c),
    ];
    sides.iter().all(|s| *s >= -1e-6) || sides.iter().all(|s| *s <= 1e-6)
}

fn clip_ears(points: &[Vec2], mut ring: Vec<usize>) -> Vec<[u32; 3]> {
    let mut out = Vec::with_capacity(ring.len());
    let mut from = 0;
    while ring.len() > 3 {
        let n = ring.len();
        let corner = |i: usize| (ring[(i + n - 1) % n], ring[i % n], ring[(i + 1) % n]);
        let is_ear = |i: usize| {
            let (a, b, c) = corner(i);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            if (pb - pa).perp_dot(pc - pb) <= 1e-9 {
                return false;
            }
            !ring.iter().any(|&o| {
                let q = points[o];
                let shared = [pa, pb, pc].iter().any(|k| k.distance(q) < SAME);
                !shared && in_triangle(q, pa, pb, pc)
            })
        };
        // Start where the last cut was: fans of slivers come from always starting at the front.
        let found = (0..n).map(|k| (from + k) % n).find(|&i| is_ear(i));
        // An outline that touches itself still ends: flat corners are dropped, then any corner.
        let flat = || {
            (0..n).find(|&i| {
                let (a, b, c) = corner(i);
                (points[b] - points[a])
                    .perp_dot(points[c] - points[b])
                    .abs()
                    <= 1e-9
            })
        };
        let i = found.or_else(flat).unwrap_or(0);
        let (a, b, c) = corner(i);
        out.push([a as u32, b as u32, c as u32]);
        ring.remove(i);
        from = i + 1;
    }
    if let [a, b, c] = ring[..] {
        out.push([a as u32, b as u32, c as u32]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(outer: &[Vec2], holes: &[Vec<Vec2>]) -> f32 {
        let points: Vec<Vec2> = outer
            .iter()
            .chain(holes.iter().flatten())
            .copied()
            .collect();
        triangulate(outer, holes)
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| points[i as usize]);
                let area = (b - a).perp_dot(c - a) / 2.0;
                assert!(area > -1e-4, "a triangle is upside down");
                area
            })
            .sum()
    }

    #[test]
    fn concave_outlines_are_covered_exactly() {
        let l = [
            Vec2::ZERO,
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert!((covered(&l, &[]) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn holes_stay_open() {
        let outer = rounded_rect(Vec2::new(20.0, 12.0), 2.0, 5);
        let holes: Vec<Vec<Vec2>> = [
            (-12.0, 0.0, 3.0),
            (0.0, 4.0, 2.5),
            (11.0, -3.0, 4.0),
            (0.0, -5.0, 3.0),
        ]
        .iter()
        .map(|(x, y, r)| tidy(&circle(Vec2::new(*x, *y), *r, 20), true))
        .collect();
        let expected = signed_area(&outer) + holes.iter().map(|h| signed_area(h)).sum::<f32>();
        let got = covered(&outer, &holes);
        assert!((got - expected).abs() < 0.01, "{got} instead of {expected}");
    }
}
