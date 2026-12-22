//! Where the track goes: a smooth centre line with the way the road is turned at every point.
//!
//! Two ways to make one. [`Walk`](super::Walk) follows a list of segments like a turtle (straights,
//! curves, hills, spirals, loops, jumps); [`through`](super::through) runs a spline through control
//! points. Everything downstream (meshes, solids, supports, navigation) only reads [`Run`]s.

use super::section::{DECK, OVERHANG};
use bevy::prelude::*;
use core_sim::units::GRAVITY;

/// Distance between the fine samples of a run. Meshes use far fewer, picked by how much the road turns.
pub const STEP: f32 = 0.25;
/// Narrowest and widest lane the generator builds.
pub const LANE_RANGE: (f32, f32) = (6.0, 14.0);
pub const DEFAULT_LANE: f32 = 10.0;
/// How far the guard rails stand above the road on straights and on the inside of curves; outside they grow. The
/// climbing help of the cars leaves everything alone that is made of
/// [`PlasticTrack`](core_sim::surface::GroundSurface::PlasticTrack), or it would hoist them over every rail.
///
/// Wheels look for the ground from up to 1.92 above it (all shells but the crawlers). A lower rail takes
/// the weight of a wheel that is pressed against it, and its spring throws the car over the rail. Much higher
/// ones would stand in the way of the guns.
pub const RAIL_HEIGHT: f32 = 2.0;

/// One point of the centre line, on the surface of the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub pos: Vec3,
    /// The way the road runs.
    pub forward: Vec3,
    /// The road's surface normal, leaning with the bank.
    pub up: Vec3,
    /// Distance from the start of the run.
    pub s: f32,
    /// Drivable width between the rails.
    pub width: f32,
    /// Height of the left and the right rail.
    pub rails: [f32; 2],
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            up: Vec3::Y,
            s: 0.0,
            width: DEFAULT_LANE,
            rails: [RAIL_HEIGHT; 2],
        }
    }
}

impl Sample {
    /// Across the road to the left of the driver. This is the `x` axis of the cross-section.
    pub fn left(&self) -> Vec3 {
        self.up.cross(self.forward)
    }

    /// Road lean in radians, positive when the right side is lower.
    pub fn bank(&self) -> f32 {
        self.left().y.clamp(-1.0, 1.0).asin()
    }

    /// Climb angle in radians, positive going up.
    pub fn pitch(&self) -> f32 {
        self.forward.y.clamp(-1.0, 1.0).asin()
    }

    /// Heading in radians, 0 faces `-Z`, positive turns left.
    pub fn yaw(&self) -> f32 {
        (-self.forward.x).atan2(-self.forward.z)
    }

    /// From road space (`x` left, `y` up from the surface, `z` forward) to the world.
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.pos + self.left() * p.x + self.up * p.y + self.forward * p.z
    }

    /// Turns things built with `-Z` forward and `+X` right to stand on the road here.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.pos).looking_to(self.forward, self.up)
    }

    pub(super) fn lerp(&self, other: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let forward = self
            .forward
            .lerp(other.forward, t)
            .normalize_or(self.forward);
        let up = self.up.lerp(other.up, t);
        Self {
            pos: self.pos.lerp(other.pos, t),
            forward,
            up: (up - forward * forward.dot(up)).normalize_or(self.up),
            s: mix(self.s, other.s),
            width: mix(self.width, other.width),
            rails: [
                mix(self.rails[0], other.rails[0]),
                mix(self.rails[1], other.rails[1]),
            ],
        }
    }
}

/// What a stretch of road does besides carrying cars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FeatureKind {
    /// Rollers and arrows that push cars on to at least this speed.
    Booster { speed: f32 },
    /// The last stretch of a ramp: cars leave the ground at its end.
    Launch,
    /// A vertical loop: cars drive on the inside.
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feature {
    pub kind: FeatureKind,
    pub s0: f32,
    pub s1: f32,
}

/// How an end of a run is finished.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum End {
    /// Cut off square: the edge of a jump, or something else carries on.
    #[default]
    Open,
    /// A flap that runs down to whatever the track lies on, [`DECK`](super::DECK) below the road.
    /// It is [`APRON`](super::APRON) long and sticks out beyond the end of the run.
    Apron,
    /// Hooked onto the front of a board that is level with the road: a plate with screws, this high.
    Plate { height: f32 },
}

/// A stretch of road without gaps.
#[derive(Clone, Debug, Default)]
pub struct Run {
    /// Fine samples about [`STEP`] apart, the last one exactly at the end.
    pub samples: Vec<Sample>,
    pub features: Vec<Feature>,
    /// How the start and the end are finished.
    pub ends: [End; 2],
}

impl Run {
    pub fn length(&self) -> f32 {
        self.samples.last().map_or(0.0, |s| s.s)
    }

    pub fn start(&self) -> Sample {
        self.samples.first().copied().unwrap_or_default()
    }

    pub fn end(&self) -> Sample {
        self.samples.last().copied().unwrap_or_default()
    }

    /// The road at distance `s`. Beyond the ends it goes straight on.
    pub fn at(&self, s: f32) -> Sample {
        let n = self.samples.len();
        if n < 2 {
            return self.start();
        }
        let beyond = |edge: Sample| Sample {
            pos: edge.pos + edge.forward * (s - edge.s),
            s,
            ..edge
        };
        if s <= 0.0 {
            return beyond(self.start());
        }
        if s >= self.length() {
            return beyond(self.end());
        }
        let i = self.samples.partition_point(|p| p.s <= s).clamp(1, n - 1);
        let (a, b) = (&self.samples[i - 1], &self.samples[i]);
        a.lerp(b, ((s - a.s) / (b.s - a.s).max(1e-6)).clamp(0.0, 1.0))
    }

    /// Distances at which a cross-section is needed to follow the road within `max_angle` radians of turn
    /// between neighbours and `max_step` of length. Both ends are included.
    pub fn stations(&self, from: f32, to: f32, max_angle: f32, max_step: f32) -> Vec<f32> {
        let mut out = vec![from];
        if to <= from {
            return out;
        }
        let mut last = self.at(from);
        let steps = ((to - from) / STEP).ceil() as usize;
        for i in 1..steps {
            let s = from + (to - from) * i as f32 / steps as f32;
            let here = self.at(s);
            let turn = last
                .forward
                .angle_between(here.forward)
                .max(last.up.angle_between(here.up));
            let reshaped = (here.width - last.width).abs() > 0.2
                || (here.rails[0] - last.rails[0]).abs() > 0.12
                || (here.rails[1] - last.rails[1]).abs() > 0.12;
            if turn >= max_angle || s - last.s >= max_step || reshaped {
                out.push(s);
                last = here;
            }
        }
        // A last step much shorter than the others makes slivers.
        if out.len() > 1 && to - out[out.len() - 1] < STEP {
            out.pop();
        }
        out.push(to);
        out
    }

    /// Adds samples from another stretch that starts where this one ends.
    pub(super) fn extend(&mut self, more: impl IntoIterator<Item = Sample>) {
        for mut sample in more {
            match self.samples.last() {
                None => sample.s = 0.0,
                Some(last) => {
                    let step = last.pos.distance(sample.pos);
                    if step < 1e-4 {
                        continue;
                    }
                    sample.s = last.s + step;
                }
            }
            self.samples.push(sample);
        }
    }
}

impl Run {
    /// Raises every sample by its own amount and turns the road to follow the new slope.
    fn lift(&mut self, by: &[f32]) {
        let old = std::mem::take(&mut self.samples);
        let raised: Vec<Vec3> = old
            .iter()
            .zip(by)
            .map(|(s, lift)| s.pos + Vec3::Y * *lift)
            .collect();
        let n = raised.len();
        let mut distances = Vec::with_capacity(n);
        for (i, sample) in old.iter().enumerate() {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let forward = (raised[b] - raised[a]).normalize_or(sample.forward);
            // Ends keep their direction, so that they still fit to what they lead to.
            let forward = if i == 0 || i == n - 1 {
                sample.forward
            } else {
                forward
            };
            let up = (sample.up - forward * forward.dot(sample.up)).normalize_or(sample.up);
            let s = distances
                .last()
                .map_or(0.0, |d| d + raised[i].distance(raised[a]));
            distances.push(s);
            self.samples.push(Sample {
                pos: raised[i],
                forward,
                up,
                s,
                ..*sample
            });
        }
        // Features keep their place on the road.
        let moved = |s: f32| {
            let i = old.partition_point(|p| p.s < s).min(n - 1);
            distances[i] + (s - old[i].s)
        };
        for feature in &mut self.features {
            (feature.s0, feature.s1) = (moved(feature.s0), moved(feature.s1));
        }
    }
}

/// Spreads a height profile over its neighbourhood so that it has gentle slopes and is nowhere lower than it
/// was.
fn eased(lift: &[f32]) -> Vec<f32> {
    // Samples to each side: high lifts take a longer way up.
    let highest = lift.iter().copied().fold(0.0, f32::max);
    let reach = ((highest * 2.2).clamp(4.0, 12.0) / STEP) as usize;
    let n = lift.len();
    let window = |i: usize| i.saturating_sub(reach)..(i + reach + 1).min(n);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            lift[i.saturating_sub(2 * reach)..(i + 2 * reach + 1).min(n)]
                .iter()
                .copied()
                .fold(0.0, f32::max)
        })
        .collect();
    for _ in 0..2 {
        out = (0..n)
            .map(|i| out[window(i)].iter().sum::<f32>() / window(i).len() as f32)
            .collect();
    }
    // The ends stay where the plan has them.
    let edge = |i: usize| super::walk::smooth(i.min(n - 1 - i) as f32 * STEP / 6.0);
    (0..n).map(|i| out[i] * edge(i)).collect()
}

/// One edge of the road, as the driver sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What is left of a rail where it is opened: the edge lies flat with the road.
const OPEN_RAIL: f32 = 0.03;
/// Deeper than any bank can reach into the ground.
const DEEPEST: f32 = 6.5;
/// Distance over which a rail comes down to an opening.
const RAIL_TAPER: f32 = 2.2;

/// A place on a road laid out by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    /// On the driving surface.
    pub pos: Vec3,
    pub forward: Vec3,
    /// The road's surface normal.
    pub up: Vec3,
    pub width: f32,
}

/// A whole track: one or more runs, with gaps (jumps) between them.
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub runs: Vec<Run>,
}

impl Route {
    /// One run exactly along the given points, which should be 0.2 to 1 apart. Rails grow in curves as
    /// they do elsewhere.
    pub fn from_waypoints(points: &[Waypoint]) -> Self {
        let mut run = Run::default();
        let n = points.len();
        run.extend(points.iter().enumerate().map(|(i, p)| {
            let (a, b) = (&points[i.saturating_sub(4)], &points[(i + 4).min(n - 1)]);
            let heading = |v: Vec3| Vec2::new(v.x, v.z).normalize_or(Vec2::NEG_Y);
            let turn = -heading(a.forward).angle_to(heading(b.forward));
            let forward = p.forward.normalize_or(Vec3::NEG_Z);
            Sample {
                pos: p.pos,
                forward,
                up: (p.up - forward * forward.dot(p.up)).normalize_or(Vec3::Y),
                s: 0.0,
                width: p.width.clamp(LANE_RANGE.0, LANE_RANGE.1),
                rails: rails(turn / a.pos.distance(b.pos).max(0.1)),
            }
        }));
        run.carry_walls_on();
        Self { runs: vec![run] }
    }

    /// Leaves out the rail on one side between two distances: here another lane joins.
    pub fn open_rail(mut self, run: usize, side: Side, s0: f32, s1: f32) -> Self {
        for sample in self
            .runs
            .get_mut(run)
            .into_iter()
            .flat_map(|r| &mut r.samples)
        {
            // 0 inside the opening, 1 where the rail has its full height again.
            let outside = (s0 - sample.s).max(sample.s - s1).max(0.0);
            let t = super::walk::smooth(outside / RAIL_TAPER);
            let rail = &mut sample.rails[side as usize];
            *rail = OPEN_RAIL + (*rail - OPEN_RAIL).max(0.0) * t;
        }
        self
    }

    /// Lifts the road where the low side of a banked curve would sink into the ground, easing in and out.
    /// [`build`](super::build) does this by itself; `ground` is the same as there.
    pub fn resting_on(mut self, ground: &dyn Fn(Vec3) -> Option<f32>) -> Self {
        for run in &mut self.runs {
            let lift: Vec<f32> = run
                .samples
                .iter()
                .map(|s| {
                    let low = [1.0, -1.0]
                        .map(|side| {
                            let foot = Vec3::new((s.width / 2.0 + OVERHANG) * side, -DECK, 0.0);
                            s.point(foot)
                        })
                        // Much higher ground is a table that the road runs below.
                        .map(|p| ground(p).map_or(0.0, |g| g - p.y))
                        .map(|depth| if depth < DEEPEST { depth } else { 0.0 });
                    low[0].max(low[1]).max(0.0)
                })
                .collect();
            if lift.iter().any(|l| *l > 0.02) {
                run.lift(&eased(&lift));
            }
        }
        self
    }

    /// Sets how the first run starts and the last one ends.
    pub fn with_ends(mut self, start: End, end: End) -> Self {
        if let Some(run) = self.runs.first_mut() {
            run.ends[0] = start;
        }
        if let Some(run) = self.runs.last_mut() {
            run.ends[1] = end;
        }
        self
    }

    pub fn length(&self) -> f32 {
        self.runs.iter().map(Run::length).sum()
    }

    pub fn start(&self) -> Sample {
        self.runs.first().map(Run::start).unwrap_or_default()
    }

    pub fn end(&self) -> Sample {
        self.runs.last().map(Run::end).unwrap_or_default()
    }

    /// The speed needed at the end of run `i` to land on the start of the next one, if a jump can
    /// reach it at all.
    pub fn jump_speed(&self, i: usize) -> Option<f32> {
        let from = self.runs.get(i)?.end();
        let to = self.runs.get(i + 1)?.start();
        launch_speed(from.pos, from.forward, to.pos)
    }
}

/// Speed at which a body leaves `from` along `forward` and lands on `to`, or `None` if its path can
/// never get there (the target is above the launch line).
pub fn launch_speed(from: Vec3, forward: Vec3, to: Vec3) -> Option<f32> {
    let flat = Vec3::new(forward.x, 0.0, forward.z);
    if flat.length() < 1e-3 {
        return None;
    }
    let reach = (to - from).with_y(0.0).dot(flat.normalize());
    if reach <= 0.5 {
        return None;
    }
    let angle = forward.y.clamp(-1.0, 1.0).asin();
    let rise = to.y - from.y;
    let denominator = 2.0 * angle.cos().powi(2) * (reach * angle.tan() - rise);
    (denominator > 1e-3).then(|| (GRAVITY * reach * reach / denominator).sqrt())
}

/// How steep the road leans in curves.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Bank {
    /// Fits the curve: tight ones lean more.
    #[default]
    Auto,
    /// Always this many degrees, towards the inside of the curve.
    Degrees(f32),
}

/// Speed that automatic banks and rail heights are made for.
const DESIGN_SPEED: f32 = 62.0;
/// Part of the ideal lean that is built; the rest is left to the tyres.
const LEAN_SHARE: f32 = 0.52;
const MAX_LEAN: f32 = 0.66;
/// Outer rails grow in curves by this much times the turn per unit, up to a limit: a wall 3 high at radius 64, and
/// 3.8 from radius 36 on. Whoever is pressed against it at full speed has left the road a little on the way there,
/// and the wheels of a crawler look for the ground from 3.65 above it.
///
/// The wall does not lean in at its top. Wheels are rays from above: they would take an overhang for the ground.
const RAIL_GROWTH: f32 = 65.0;
const MAX_RAIL_GROWTH: f32 = 1.8;

impl Bank {
    /// Lean in radians, never negative, for a curve that turns by `curvature` radians per unit.
    pub(super) fn lean(self, curvature: f32) -> f32 {
        match self {
            Self::Degrees(degrees) => degrees.to_radians().abs(),
            Self::Auto => {
                let ideal = (curvature.abs() * DESIGN_SPEED * DESIGN_SPEED / GRAVITY).atan();
                (ideal * LEAN_SHARE).min(MAX_LEAN)
            }
        }
    }
}

/// Rail heights in a curve; `curvature` is positive when turning left.
pub(super) fn rails(curvature: f32) -> [f32; 2] {
    let growth = (curvature.abs() * RAIL_GROWTH).min(MAX_RAIL_GROWTH);
    let (left, right) = if curvature > 0.0 {
        (0.0, growth)
    } else {
        (growth, 0.0)
    };
    [RAIL_HEIGHT + left, RAIL_HEIGHT + right]
}

/// The road's surface normal for a heading, climb and lean (positive when the right side is lower).
pub(super) fn frame(yaw: f32, pitch: f32, bank: f32) -> (Vec3, Vec3) {
    let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    (
        turn * Vec3::NEG_Z,
        turn * Quat::from_rotation_z(-bank) * Vec3::Y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_speed_agrees_with_a_simulated_flight() {
        let from = Vec3::new(0.0, 20.0, 0.0);
        let forward = Vec3::new(0.0, 0.4, -1.0).normalize();
        let to = Vec3::new(0.0, 12.0, -40.0);
        let speed = launch_speed(from, forward, to).unwrap();
        let (mut p, mut v) = (from, forward * speed);
        let dt = 1e-3;
        while p.z > to.z {
            v.y -= GRAVITY * dt;
            p += v * dt;
        }
        assert!((p.y - to.y).abs() < 0.3, "{p} should hit {to}");
        assert!(launch_speed(from, Vec3::NEG_Z, Vec3::new(0.0, 30.0, -20.0)).is_none());
    }

    #[test]
    fn frames_lean_the_way_the_names_say() {
        let (forward, up) = frame(0.0, 0.0, 0.3);
        assert!(forward.abs_diff_eq(Vec3::NEG_Z, 1e-5));
        let sample = Sample {
            forward,
            up,
            ..Default::default()
        };
        assert!((sample.bank() - 0.3).abs() < 1e-4);
        // Left of -Z is -X, and it is the higher side.
        assert!(sample.left().x < 0.0 && sample.left().y > 0.0);
        let (forward, _) = frame(0.0, 0.5, 0.0);
        assert!(forward.y > 0.0);
        assert!(
            (Sample {
                forward,
                ..Default::default()
            }
            .pitch()
                - 0.5)
                .abs()
                < 1e-4
        );
    }
}
