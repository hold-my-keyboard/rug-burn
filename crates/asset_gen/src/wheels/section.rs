//! The cross section of a tyre, and the tread blocks that stand on its curved surface.

use super::kit::{Profile, inset};
use crate::mesh::MeshData;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// Where the side wall is widest, between the rim (0) and the crown (1).
const WIDEST: f32 = 0.52;
/// Points from the crown to the widest place, and from there to the rim.
const SHOULDER_STEPS: u32 = 12;
const WALL_STEPS: u32 = 7;

/// Half of a tyre's cross section, from the middle of the crown out to the toe of the bead.
///
/// `(r, a)` is the distance from the axle and the position along it. The other half is the mirror
/// image. A signed arc length `s` walks from one bead over the crown to the other: negative on the
/// inner side of the wheel.
#[derive(Clone, Debug)]
pub struct Section {
    half: Vec<Vec2>,
    arc: Vec<f32>,
}

impl Section {
    /// The outline of an inflated tyre. `crown` is the radius in the middle of the tread, `half_width`
    /// the widest point, `rim` and `bead` the radius and position where the rubber meets the rim.
    /// `square` is 2 for a round balloon and 5 for the flat, sharp-shouldered crown of a drag slick.
    pub fn tyre(crown: f32, half_width: f32, rim: f32, bead: f32, square: f32) -> Self {
        let widest = rim + (crown - rim) * WIDEST;
        let power = 2.0 / square;
        let mut half = Vec::new();
        for i in 0..=SHOULDER_STEPS {
            let t = FRAC_PI_2 * i as f32 / SHOULDER_STEPS as f32;
            half.push(Vec2::new(
                widest + (crown - widest) * t.cos().max(0.0).powf(power),
                half_width * t.sin().powf(power),
            ));
        }
        for i in 1..=WALL_STEPS {
            let t = i as f32 / WALL_STEPS as f32;
            half.push(Vec2::new(
                widest + (rim - widest) * t,
                half_width - (half_width - bead) * t.powf(2.3),
            ));
        }
        Self::new(half)
    }

    fn new(half: Vec<Vec2>) -> Self {
        let mut arc = vec![0.0];
        let mut length = 0.0;
        for w in half.windows(2) {
            length += w[0].distance(w[1]);
            arc.push(length);
        }
        Self { half, arc }
    }

    /// Moves points in: a channel around the crown, `half` to each side of the axial position `at`.
    pub fn groove(self, at: f32, half: f32, depth: f32) -> Self {
        let (a, b) = (self.arc_at_width(at - half), self.arc_at_width(at + half));
        self.moulded(a, b, -depth)
    }

    /// Moves points out: a thin rib around the side wall at radius `r`.
    pub fn rib(self, r: f32, half: f32, height: f32) -> Self {
        let (a, b) = (self.side_arc(r + half), self.side_arc(r - half));
        self.moulded(a, b, height)
    }

    /// Lifts the stretch between two arc lengths by `height`, with steep flanks.
    fn moulded(self, a: f32, b: f32, height: f32) -> Self {
        let flank = (b - a) * 0.22;
        let mut keep: Vec<(f32, Vec2)> = self
            .arc
            .iter()
            .copied()
            .zip(self.half.iter().copied())
            .filter(|(s, _)| *s < a - 1e-4 || *s > b + 1e-4)
            .collect();
        let mut add = |s: f32, lift: f32| {
            if s >= 0.0 {
                let (p, n) = self.at(s);
                keep.push((s, p + n * lift));
            }
        };
        add(a, 0.0);
        add(a + flank, height);
        add(b - flank, height);
        add(b, 0.0);
        if a < 0.0 {
            add(0.0, height);
        }
        keep.sort_by(|x, y| x.0.total_cmp(&y.0));
        keep.dedup_by(|x, y| (x.0 - y.0).abs() < 1e-5);
        Self::new(keep.into_iter().map(|(_, p)| p).collect())
    }

    /// The arc length on the crown at the axial position `a`; negative stays negative.
    fn arc_at_width(&self, a: f32) -> f32 {
        if a <= 0.0 {
            return a;
        }
        for i in 1..self.half.len() {
            let (p, q) = (self.half[i - 1], self.half[i]);
            if q.y >= a {
                let t = (a - p.y) / (q.y - p.y).max(1e-6);
                return self.arc[i - 1] + (self.arc[i] - self.arc[i - 1]) * t;
            }
        }
        self.length()
    }

    /// Length from the middle of the crown to the toe.
    pub fn length(&self) -> f32 {
        self.arc.last().copied().unwrap_or(0.0)
    }

    /// Radius in the middle of the crown.
    pub fn crown(&self) -> f32 {
        self.half.first().map_or(0.0, |p| p.x)
    }

    /// The `(r, a)` point and its outward normal at signed arc length `s`.
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let side = if s < 0.0 { -1.0 } else { 1.0 };
        let s = s.abs().min(self.length());
        let i = self
            .arc
            .partition_point(|&x| x <= s)
            .clamp(1, self.half.len() - 1);
        let span = (self.arc[i] - self.arc[i - 1]).max(1e-6);
        let t = ((s - self.arc[i - 1]) / span).clamp(0.0, 1.0);
        let point = self.half[i - 1].lerp(self.half[i], t);
        // Blending the directions of the neighbouring pieces keeps blocks from kinking.
        let direction = |i: usize| {
            let i = i.clamp(1, self.half.len() - 1);
            (self.half[i] - self.half[i - 1]).normalize_or(Vec2::Y)
        };
        let (here, near, share) = if t < 0.5 {
            (direction(i), direction(i.saturating_sub(1)), 0.5 - t)
        } else {
            (direction(i), direction(i + 1), t - 0.5)
        };
        let d = here.lerp(near, share).normalize_or(Vec2::Y);
        // At the crown the mirrored half continues the curve, so the normal points straight out.
        let d = if s < self.arc[1] * 0.5 { Vec2::Y } else { d };
        (
            Vec2::new(point.x, point.y * side),
            Vec2::new(d.y, -d.x * side),
        )
    }

    /// Place and normal on the tyre at `s` along the section and the angle `phi` around it.
    pub fn surface(&self, s: f32, phi: f32) -> (Vec3, Vec3) {
        let (p, n) = self.at(s);
        let (sin, cos) = phi.sin_cos();
        (
            Vec3::new(p.y, p.x * cos, p.x * sin),
            Vec3::new(n.y, n.x * cos, n.x * sin),
        )
    }

    /// The arc length on the outer side wall where the radius has dropped to `r`.
    pub fn side_arc(&self, r: f32) -> f32 {
        for i in (1..self.half.len()).rev() {
            let (a, b) = (self.half[i - 1], self.half[i]);
            if a.x >= r && b.x <= r {
                let t = (a.x - r) / (a.x - b.x).max(1e-6);
                return self.arc[i - 1] + (self.arc[i] - self.arc[i - 1]) * t;
            }
        }
        self.length()
    }

    /// The whole closed cross section, counter-clockwise, lined on the inside at `liner` radius.
    pub fn profile(&self, liner: f32) -> Profile {
        let mut profile = Profile::new();
        for p in self.half.iter().rev() {
            profile = profile.to(p.x, -p.y);
        }
        for p in &self.half {
            profile = profile.to(p.x, p.y);
        }
        let toe = self.half.last().copied().unwrap_or(Vec2::ZERO);
        // The toe is cut back, or it would show inside the lip of the rim.
        let foot = toe.y * 0.84;
        profile
            .corner(toe.x, toe.y)
            .corner(liner, foot)
            .corner(liner, -foot)
            .corner(toe.x, -toe.y)
            .close()
    }
}

/// How a raised block is moulded.
#[derive(Clone, Copy, Debug)]
pub struct Mould {
    pub height: f32,
    /// Width of the rounded edge around the top.
    pub chamfer: f32,
    pub steps: u32,
    /// How much wider the foot is than the top: moulded blocks lean.
    pub draft: f32,
    /// Longest step along the section, so that blocks bend around the shoulder with the tyre.
    pub bend: f32,
    /// Depth of the foot below the surface.
    pub sink: f32,
    /// Blocks lose height from the first of these places to the second (distance from the middle
    /// along the section), down to the share given last: lugs run out on the side wall.
    pub fade: (f32, f32, f32),
}

impl Mould {
    fn share(&self, s: f32) -> f32 {
        let (from, to, least) = self.fade;
        let t = ((s.abs() - from) / (to - from).max(1e-4)).clamp(0.0, 1.0);
        1.0 + (least - 1.0) * t * t * (3.0 - 2.0 * t)
    }
}

/// A block standing on the section. `outline` is counter-clockwise in centimetres: `x` along the section
/// (as in [`Section::at`]), `y` around the tyre in the direction it rolls, measured on the crown from the
/// angle `phi`. A line along `y` may cross it only twice, and its edges must be longer than twice the
/// chamfer.
pub fn block(out: &mut MeshData, section: &Section, outline: &[Vec2], phi: f32, mould: &Mould) {
    let around = section.crown();
    let place = |p: Vec2, lift: f32| {
        let (point, normal) = section.surface(p.x, phi - p.y / around);
        let lift = if lift > 0.0 {
            lift * mould.share(p.x)
        } else {
            lift
        };
        point + normal * lift
    };
    // (moved inwards, height) of the rings from the foot to the edge of the top.
    let mut rings = vec![(-mould.draft, -mould.sink)];
    let chamfer = mould.chamfer.min(mould.height * 0.9);
    rings.push((0.0, mould.height - chamfer));
    for k in 1..=mould.steps {
        let t = FRAC_PI_2 * k as f32 / mould.steps as f32;
        rings.push((
            chamfer * (1.0 - t.cos()),
            mould.height - chamfer + chamfer * t.sin(),
        ));
    }
    let rungs = rungs(outline, mould.bend);
    let n = rungs.len() as u32 * 2;
    let base = out.positions.len() as u32;
    for &(pull, lift) in &rings {
        for p in ladder(&inset(outline, pull), &rungs) {
            out.vertex(place(p, lift), Vec3::Y, p);
        }
    }
    let last = base + (rings.len() as u32 - 1) * n;
    for ring in 0..rings.len() as u32 - 1 {
        for i in 0..n {
            let (a, b) = (base + ring * n + i, base + ring * n + (i + 1) % n);
            out.triangle(a, b, b + n);
            out.triangle(a, b + n, a + n);
        }
    }
    // Rungs between the two long sides: the top and the foot bend without a crease.
    for i in 0..n / 2 - 1 {
        let (a, b, c, d) = (i, i + 1, n - 2 - i, n - 1 - i);
        out.triangle(last + a, last + b, last + c);
        out.triangle(last + a, last + c, last + d);
        out.triangle(base + a, base + c, base + b);
        out.triangle(base + a, base + d, base + c);
    }
}

/// Where the two long sides of an outline are joined: a corner, counted from left to right, and how far
/// from it to the next one. No two rungs are further apart than `longest`.
fn rungs(outline: &[Vec2], longest: f32) -> Vec<(usize, f32)> {
    let corners = corners(outline);
    let mut out = vec![(0, 0.0)];
    let mut from = 0;
    for to in 1..corners.len() {
        let gap = corners[to] - corners[from];
        // Two corners above each other share a rung.
        if gap < 1e-3 {
            continue;
        }
        let steps = (gap / longest).ceil().max(1.0) as u32;
        for k in 1..steps {
            out.push((from, k as f32 / steps as f32));
        }
        out.push((to, 0.0));
        from = to;
    }
    out
}

/// The `x` of all corners from left to right.
fn corners(outline: &[Vec2]) -> Vec<f32> {
    let mut at: Vec<f32> = outline.iter().map(|p| p.x).collect();
    at.sort_by(f32::total_cmp);
    at
}

/// The outline with matching points on its lower and its upper side: the lower side from left to right,
/// then the upper one back.
fn ladder(outline: &[Vec2], rungs: &[(usize, f32)]) -> Vec<Vec2> {
    let corners = corners(outline);
    let at: Vec<f32> = rungs
        .iter()
        .enumerate()
        .map(|(i, &(corner, t))| {
            let next = rungs[i..]
                .iter()
                .find(|r| r.0 > corner)
                .map_or(corner, |r| r.0);
            corners[corner] + (corners[next] - corners[corner]) * t
        })
        .collect();
    let lower = at.iter().map(|&x| Vec2::new(x, across(outline, x).0));
    let upper = at.iter().rev().map(|&x| Vec2::new(x, across(outline, x).1));
    lower.chain(upper).collect()
}

/// Lowest and highest point of an outline on the line at `x`.
fn across(outline: &[Vec2], x: f32) -> (f32, f32) {
    const SAME: f32 = 1e-5;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        if x < a.x.min(b.x) - SAME || x > a.x.max(b.x) + SAME {
            continue;
        }
        let ends = if (b.x - a.x).abs() < SAME {
            [a.y, b.y]
        } else {
            let t = ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
            [a.y + (b.y - a.y) * t; 2]
        };
        for y in ends {
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    (lo, hi)
}

/// Cuts off the corners of an outline by `cut` along each edge.
pub fn clip_corners(outline: &[Vec2], cut: f32) -> Vec<Vec2> {
    let n = outline.len();
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (before, here, after) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
        let reach = |to: Vec2| cut.min(here.distance(to) * 0.45);
        out.push(here + (before - here).normalize_or_zero() * reach(before));
        out.push(here + (after - here).normalize_or_zero() * reach(after));
    }
    out
}

/// The part of a convex outline on the side of a line that `normal` points away from.
pub fn cut(outline: &[Vec2], normal: Vec2, offset: f32) -> Vec<Vec2> {
    let n = outline.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (da, db) = (a.dot(normal) - offset, b.dot(normal) - offset);
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}
