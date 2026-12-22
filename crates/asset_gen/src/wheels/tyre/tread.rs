//! Tread patterns: lists of blocks standing on the carcass.
//!
//! Outlines are drawn on the unrolled tyre: `x` runs across it from the middle to the outer shoulder and
//! on down the side wall, `y` around it in the direction it rolls. The inner half gets the same drawing,
//! moved on by half a pitch.

use super::{Tread, TyreSpec, pitch_angle, under_a_word};
use crate::mesh::MeshData;
use crate::wheels::kit::finish;
use crate::wheels::section::{Mould, Section, block, clip_corners, cut};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_6, TAU};

/// What is left of the height of a lug where it ends on the side wall.
const LUG_END: f32 = 0.42;

/// Everything standing on the carcass of one tyre.
pub fn blocks(spec: &TyreSpec, section: &Section) -> MeshData {
    let mut pad = Pad {
        spec,
        section,
        out: MeshData::default(),
    };
    match spec.tread {
        Tread::Pins => pad.pins(),
        Tread::Rally => pad.rally(),
        Tread::Chevron => pad.chevron(),
        Tread::Claw => pad.claw(),
        Tread::Traction => pad.traction(),
        Tread::Spikes => pad.spikes(),
        Tread::Drag | Tread::Street | Tread::Race | Tread::Balloon | Tread::Highway => {
            return pad.out;
        }
    }
    finish(&pad.out, 34.0)
}

struct Pad<'a> {
    spec: &'a TyreSpec,
    section: &'a Section,
    out: MeshData,
}

/// How the inner half of a pattern follows from the outer one.
#[derive(Clone, Copy, PartialEq)]
enum Flip {
    /// Turned by half a turn: the tyre looks the same from both sides and rolls either way.
    Turned,
    /// The mirror image: the pattern points in the direction of rolling.
    Mirrored,
}

/// Which pitches get a block: every `step`th from `first`, moved on by `shift` of a pitch.
#[derive(Clone, Copy)]
struct Beat {
    n: u32,
    first: u32,
    step: u32,
    shift: f32,
}

impl Beat {
    fn all(n: u32, shift: f32) -> Self {
        Self {
            n,
            first: 0,
            step: 1,
            shift,
        }
    }

    fn other(n: u32, first: u32, shift: f32) -> Self {
        Self {
            n,
            first,
            step: 2,
            shift,
        }
    }

    fn angles(self) -> impl Iterator<Item = f32> {
        (self.first..self.n)
            .step_by(self.step as usize)
            .map(move |i| pitch_angle(i, self.n) + self.shift * TAU / self.n as f32)
    }
}

impl Pad<'_> {
    /// An even number of pitches around the tyre, about `length` apart, and their exact length.
    fn pitches(&self, length: f32) -> (u32, f32) {
        let around = TAU * self.section.crown();
        let n = ((around / length * 0.5).round() as u32).max(3) * 2;
        (n, around / n as f32)
    }

    fn mould(&self) -> Mould {
        let height = self.spec.stand();
        Mould {
            height,
            chamfer: height * 0.24,
            steps: 1,
            draft: height * 0.10,
            bend: self.spec.radius * 0.085,
            sink: height * 0.25,
            fade: (self.wrap(0.04), self.wrap(0.34), LUG_END),
        }
    }

    /// Where the side wall has come down by this share of its height.
    fn wrap(&self, share: f32) -> f32 {
        let crown = self.section.crown();
        self.section
            .side_arc(crown - (crown - self.spec.rim) * share)
    }

    fn half_width(&self) -> f32 {
        self.spec.single_width() * 0.5
    }

    /// One outline as often as the beat says, on both halves of the tyre.
    fn stamp(&mut self, outline: &[Vec2], beat: Beat, flip: Flip, mould: &Mould) {
        let mut inner: Vec<Vec2> = match flip {
            Flip::Turned => outline.iter().map(|p| -*p).collect(),
            Flip::Mirrored => outline.iter().map(|p| Vec2::new(-p.x, p.y)).collect(),
        };
        if flip == Flip::Mirrored {
            inner.reverse();
        }
        for phi in beat.angles() {
            let half = 0.5 * TAU / beat.n as f32;
            block(&mut self.out, self.section, outline, phi, mould);
            block(&mut self.out, self.section, &inner, phi + half, mould);
        }
    }

    /// Rows of one small outline right across the tyre, every other row moved on by half a gap.
    fn rows(&mut self, outline: &[Vec2], gap: f32, reach: f32, mould: &Mould) {
        let (n, _) = self.pitches(gap);
        let rows = (reach / (gap * 0.94)).round().max(1.0) as i32;
        for row in -rows..=rows {
            let s = row as f32 * reach / rows as f32;
            let moved: Vec<Vec2> = outline.iter().map(|p| *p + Vec2::X * s).collect();
            for phi in Beat::all(n, 0.5 * row.rem_euclid(2) as f32).angles() {
                block(&mut self.out, self.section, &moved, phi, mould);
            }
        }
    }

    /// Square pins, for dirt.
    fn pins(&mut self) {
        let gap = self.spec.radius * 0.20;
        let half = gap * 0.29;
        let stand = self.spec.stand();
        let mould = Mould {
            chamfer: stand * 0.20,
            draft: stand * 0.20,
            ..self.mould()
        };
        let square = [
            Vec2::new(-half, -half),
            Vec2::new(half, -half),
            Vec2::new(half, half),
            Vec2::new(-half, half),
        ];
        let reach = self.wrap(0.16);
        self.rows(&clip_corners(&square, half * 0.35), gap, reach, &mould);
    }

    /// Two rows of slanted centre blocks and a row of shoulder blocks on each side.
    fn rally(&mut self) {
        let w = self.half_width();
        let (n, pitch) = self.pitches(self.spec.radius * 0.24);
        let y = pitch * 0.34;
        let lean = pitch * 0.16;
        let mould = self.mould();
        let corner = mould.height * 0.25;
        let center = [
            Vec2::new(0.035 * w, -y - lean),
            Vec2::new(0.44 * w, -y + lean),
            Vec2::new(0.44 * w, y + lean),
            Vec2::new(0.035 * w, y - lean),
        ];
        let center = clip_corners(&center, corner);
        self.stamp(&center, Beat::all(n, 0.0), Flip::Turned, &mould);
        let end = self.wrap(0.22);
        let shoulder = [
            Vec2::new(0.53 * w, -y),
            Vec2::new(end, -y * 0.82),
            Vec2::new(end, y * 0.82),
            Vec2::new(0.53 * w, y),
        ];
        let shoulder = clip_corners(&shoulder, corner);
        self.stamp(&shoulder, Beat::all(n, 0.45), Flip::Turned, &mould);
    }

    /// Long and short bars swept back from the middle, each cut in two by a slit, with low ribs in the
    /// channels between them.
    fn chevron(&mut self) {
        let w = self.half_width();
        let (n, pitch) = self.pitches(self.spec.radius * 0.40);
        let mould = self.mould();
        let lead = pitch * 1.05;
        // The middle line of a bar: steep near the centre, flat at the shoulder.
        let spine = |x: f32| lead * (1.0 - x / (0.95 * w)).clamp(0.0, 1.0).powf(1.35);
        let far = self.wrap(0.38);
        let half = |x: f32| pitch * (0.185 + 0.055 * (x / far).clamp(0.0, 1.0));
        let corner = mould.height * 0.30;
        let bar = |from: f32, to: f32, wide: f32| {
            // Few corners: the chamfer needs room between them.
            let steps = ((to - from) / (mould.height * 0.62))
                .floor()
                .clamp(1.0, 5.0) as u32;
            let side = |i: u32, sign: f32| {
                let x = from + (to - from) * i as f32 / steps as f32;
                Vec2::new(x, spine(x) + sign * half(x) * wide)
            };
            let lower = (0..=steps).map(|i| side(i, -1.0));
            let upper = (0..=steps).rev().map(|i| side(i, 1.0));
            lower.chain(upper).collect::<Vec<_>>()
        };
        let slit = 0.020 * self.spec.radius;
        for (first, start, end) in [(0, 0.05 * w, far), (1, 0.34 * w, self.wrap(0.28))] {
            let split = start + (0.98 * w - start) * 0.50;
            let beat = Beat::other(n, first, 0.0);
            for outline in [bar(start, split - slit, 1.0), bar(split + slit, end, 1.0)] {
                let outline = blunt(&outline, corner);
                self.stamp(&outline, beat, Flip::Mirrored, &mould);
            }
        }
        let low = Mould {
            height: mould.height * 0.24,
            chamfer: mould.height * 0.10,
            ..mould
        };
        let rib = bar(0.50 * w, self.wrap(0.20), 0.30);
        self.stamp(&rib, Beat::all(n, 0.5), Flip::Mirrored, &low);
    }

    /// Interlocking centre blocks with slits, long and short claws, and biters down the side wall.
    fn claw(&mut self) {
        let w = self.half_width();
        let (n, pitch) = self.pitches(self.spec.radius * 0.42);
        let mould = self.mould();
        let slit = 0.014 * self.spec.radius;
        let y = pitch * 0.37;
        let center = [
            Vec2::new(0.05 * w, -y * 0.55),
            Vec2::new(0.24 * w, -y),
            Vec2::new(0.50 * w, -y * 0.72),
            Vec2::new(0.50 * w, y * 0.40),
            Vec2::new(0.28 * w, y),
            Vec2::new(0.05 * w, y * 0.75),
        ];
        for part in slice(&center, Vec2::new(0.35, 1.0).normalize(), slit) {
            self.stamp(&part, Beat::all(n, 0.0), Flip::Turned, &mould);
        }
        let corner = mould.height * 0.22;
        for (first, start, end, half) in [
            (0, 0.60 * w, self.wrap(0.38), pitch * 0.33),
            (1, 0.72 * w, self.wrap(0.28), pitch * 0.27),
        ] {
            let claw = clip_corners(
                &[
                    Vec2::new(start, -half),
                    Vec2::new(end, -half * 0.80),
                    Vec2::new(end, half * 0.80),
                    Vec2::new(start, half),
                ],
                corner,
            );
            for part in slice(&claw, Vec2::Y, slit) {
                self.stamp(&part, Beat::other(n, first, 0.5), Flip::Turned, &mould);
            }
        }
        // Biters: low bars that grip when the wheel hangs against an edge.
        let low = Mould {
            height: mould.height * 0.34,
            chamfer: mould.height * 0.12,
            fade: (0.0, 1.0, 1.0),
            ..mould
        };
        let biter = [
            Vec2::new(self.wrap(0.48), -pitch * 0.17),
            Vec2::new(self.wrap(0.64), -pitch * 0.11),
            Vec2::new(self.wrap(0.64), pitch * 0.11),
            Vec2::new(self.wrap(0.48), pitch * 0.17),
        ];
        let inner: Vec<Vec2> = biter.iter().map(|p| -*p).collect();
        for phi in Beat::other(n, 1, 0.5).angles() {
            // The outer side wall has words on it.
            if !under_a_word(self.spec, phi, 0.17 * TAU / n as f32) {
                block(&mut self.out, self.section, &biter, phi, &low);
            }
            let half = 0.5 * TAU / n as f32;
            block(&mut self.out, self.section, &inner, phi + half, &low);
        }
    }

    /// Straight deep bars from the middle to the shoulder, alternating left and right.
    fn traction(&mut self) {
        let w = self.half_width();
        let (n, pitch) = self.pitches(self.spec.radius * 0.27);
        let half = pitch * 0.29;
        let end = self.wrap(0.26);
        let lean = pitch * 0.28;
        let bar = [
            Vec2::new(-0.10 * w, -half + lean),
            Vec2::new(0.55 * w, -half),
            Vec2::new(end, -half * 1.05),
            Vec2::new(end, half * 1.05),
            Vec2::new(0.55 * w, half),
            Vec2::new(-0.10 * w, half + lean),
        ];
        let mould = self.mould();
        self.stamp(&bar, Beat::all(n, 0.0), Flip::Turned, &mould);
    }

    /// Rounded cones in staggered rows.
    fn spikes(&mut self) {
        let gap = self.spec.radius * 0.18;
        let height = self.spec.stand();
        let mould = Mould {
            chamfer: height * 0.85,
            steps: 2,
            draft: gap * 0.05,
            sink: height * 0.3,
            ..self.mould()
        };
        let round: Vec<Vec2> = (0..6)
            .map(|i| Vec2::from_angle(i as f32 / 6.0 * TAU + FRAC_PI_6) * gap * 0.32)
            .collect();
        let reach = self.wrap(0.12);
        self.rows(&round, gap, reach, &mould);
    }
}

/// Cuts off the four corners at the two ends of a bar, but not the bends along its sides.
fn blunt(bar: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = bar.len();
    let half = n / 2;
    let mut out = Vec::with_capacity(n + 4);
    for i in 0..n {
        let here = bar[i];
        if i == 0 || i == half - 1 || i == half || i == n - 1 {
            for to in [bar[(i + n - 1) % n], bar[(i + 1) % n]] {
                out.push(here + (to - here).normalize_or_zero() * by.min(here.distance(to) * 0.4));
            }
        } else {
            out.push(here);
        }
    }
    out
}

/// Cuts a convex outline in two with a slit through its middle, `slit` wide to each side.
fn slice(outline: &[Vec2], across: Vec2, slit: f32) -> [Vec<Vec2>; 2] {
    let middle = outline.iter().copied().sum::<Vec2>() / outline.len() as f32;
    let at = middle.dot(across);
    [
        cut(outline, across, at - slit),
        cut(outline, -across, -(at + slit)),
    ]
}
