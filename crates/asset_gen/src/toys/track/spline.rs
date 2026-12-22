//! A smooth road through given points.

use super::route::{Bank, RAIL_HEIGHT, Route, Run, STEP, Sample, rails};
use bevy::prelude::*;

/// Banks and rails follow the average turn over this distance either way, so they change gently.
const LOOK_AROUND: f32 = 9.0;
/// Over this distance from an end the road becomes level again.
const LEVEL_OUT: f32 = 12.0;

/// A point the road goes through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// On the surface of the road.
    pub pos: Vec3,
    pub width: f32,
}

impl Node {
    pub fn new(pos: Vec3, width: f32) -> Self {
        Self { pos, width }
    }
}

/// Runs a road through the points. `leave` and `arrive` are the directions at the ends; without them the
/// road takes the shortest smooth way.
pub fn through(nodes: &[Node], leave: Option<Vec3>, arrive: Option<Vec3>, bank: Bank) -> Route {
    if nodes.len() < 2 {
        return Route::default();
    }
    let points: Vec<Vec3> = nodes.iter().map(|n| n.pos).collect();
    let mut run = Run::default();
    let ends = [nodes[0].width, nodes[nodes.len() - 1].width];
    run.extend(samples(&points, leave, arrive, ends, bank));
    // Widths belong to the points: find how far along each one is and blend between them.
    let mut marks: Vec<(f32, f32)> = Vec::new();
    let mut from = 0;
    for node in nodes {
        let nearest = (from..run.samples.len())
            .min_by(|&a, &b| {
                let d = |i: usize| run.samples[i].pos.distance_squared(node.pos);
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(from);
        from = nearest;
        marks.push((run.samples[nearest].s, node.width));
    }
    for sample in &mut run.samples {
        let next = marks
            .partition_point(|m| m.0 <= sample.s)
            .clamp(1, marks.len() - 1);
        let (a, b) = (marks[next - 1], marks[next]);
        let t = super::walk::smooth((sample.s - a.0) / (b.0 - a.0).max(1e-3));
        sample.width = a.1 + (b.1 - a.1) * t;
    }
    run.ease_lean();
    run.carry_walls_on();
    Route { runs: vec![run] }
}

/// Evenly spaced samples of the spline, leaning into the curves and level at both ends.
pub(super) fn samples(
    points: &[Vec3],
    leave: Option<Vec3>,
    arrive: Option<Vec3>,
    widths: [f32; 2],
    bank: Bank,
) -> Vec<Sample> {
    let line = evenly(&Cubic::new(points, leave, arrive));
    let n = line.len();
    if n < 3 {
        return Vec::new();
    }
    let forward: Vec<Vec3> = (0..n)
        .map(|i| (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Z))
        .collect();
    let forward_at = |i: usize| match (i, leave, arrive) {
        (0, Some(d), _) => d.normalize_or(forward[0]),
        (i, _, Some(d)) if i == n - 1 => d.normalize_or(forward[i]),
        _ => forward[i],
    };
    let step = line[0].distance(line[1]).max(1e-3);
    // Turn per unit of length seen from above, positive to the left.
    let heading = |v: Vec3| Vec2::new(v.x, v.z).normalize_or(Vec2::NEG_Y);
    let turn: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (forward[i.saturating_sub(1)], forward[(i + 1).min(n - 1)]);
            let span = ((i + 1).min(n - 1) - i.saturating_sub(1)) as f32 * step;
            -heading(a).angle_to(heading(b)) / span
        })
        .collect();
    let reach = (LOOK_AROUND / step) as usize;
    let total = (n - 1) as f32 * step;
    (0..n)
        .map(|i| {
            let (from, to) = (i.saturating_sub(reach), (i + reach).min(n - 1));
            let (mut sum, mut weight) = (0.0, 0.0);
            for (k, turn) in turn.iter().enumerate().take(to + 1).skip(from) {
                let w = 1.0 - (k.abs_diff(i) as f32 / (reach + 1) as f32);
                sum += turn * w;
                weight += w;
            }
            let s = i as f32 * step;
            let level = super::walk::smooth(s.min(total - s) / LEVEL_OUT.min(total / 2.0));
            let curvature = sum / weight.max(1e-6) * level;
            let lean = match bank {
                Bank::Auto => bank.lean(curvature),
                // A fixed lean still has to fade in with the curve.
                Bank::Degrees(_) => bank.lean(curvature) * (curvature.abs() * 60.0).min(1.0),
            } * -curvature.signum();
            let forward = forward_at(i);
            let left = Vec3::Y.cross(forward).normalize_or(Vec3::NEG_X);
            let up = Quat::from_axis_angle(forward, lean) * forward.cross(left);
            let growth = rails(curvature);
            Sample {
                pos: line[i],
                forward,
                up: up.normalize_or(Vec3::Y),
                s,
                width: widths[0] + (widths[1] - widths[0]) * s / total,
                rails: growth.map(|r| r.max(RAIL_HEIGHT)),
            }
        })
        .collect()
}

/// A curve with continuous curvature through all points (a cubic spline over the chord lengths).
struct Cubic {
    points: Vec<Vec3>,
    knots: Vec<f32>,
    /// First derivative at every point.
    slopes: Vec<Vec3>,
}

impl Cubic {
    fn new(points: &[Vec3], leave: Option<Vec3>, arrive: Option<Vec3>) -> Self {
        let mut points: Vec<Vec3> = points.to_vec();
        points.dedup_by(|a, b| a.distance(*b) < 0.5);
        let n = points.len();
        let mut knots = vec![0.0; n.max(1)];
        for i in 1..n {
            knots[i] = knots[i - 1] + points[i].distance(points[i - 1]);
        }
        if n < 2 {
            return Self {
                slopes: vec![Vec3::ZERO; n],
                points,
                knots,
            };
        }
        // Tridiagonal system for the slopes: given directions at the ends, or no curvature there.
        let h: Vec<f32> = (1..n).map(|i| knots[i] - knots[i - 1]).collect();
        let (mut a, mut b, mut c, mut d) = (
            vec![0.0; n],
            vec![1.0; n],
            vec![0.0; n],
            vec![Vec3::ZERO; n],
        );
        let secant = |i: usize| (points[i + 1] - points[i]) / h[i];
        match leave {
            Some(dir) => d[0] = dir.normalize_or(Vec3::NEG_Z),
            None => (b[0], c[0], d[0]) = (2.0, 1.0, 3.0 * secant(0)),
        }
        for i in 1..n - 1 {
            a[i] = h[i];
            b[i] = 2.0 * (h[i - 1] + h[i]);
            c[i] = h[i - 1];
            d[i] = 3.0 * (h[i] * secant(i - 1) + h[i - 1] * secant(i));
        }
        match arrive {
            Some(dir) => d[n - 1] = dir.normalize_or(Vec3::NEG_Z),
            None => (a[n - 1], b[n - 1], d[n - 1]) = (1.0, 2.0, 3.0 * secant(n - 2)),
        }
        for i in 1..n {
            let w = a[i] / b[i - 1];
            b[i] -= w * c[i - 1];
            let before = d[i - 1];
            d[i] -= w * before;
        }
        let mut slopes = vec![Vec3::ZERO; n];
        slopes[n - 1] = d[n - 1] / b[n - 1];
        for i in (0..n - 1).rev() {
            slopes[i] = (d[i] - c[i] * slopes[i + 1]) / b[i];
        }
        Self {
            points,
            knots,
            slopes,
        }
    }

    fn at(&self, i: usize, t: f32) -> Vec3 {
        let h = self.knots[i + 1] - self.knots[i];
        let (t2, t3) = (t * t, t * t * t);
        self.points[i] * (2.0 * t3 - 3.0 * t2 + 1.0)
            + self.slopes[i] * h * (t3 - 2.0 * t2 + t)
            + self.points[i + 1] * (3.0 * t2 - 2.0 * t3)
            + self.slopes[i + 1] * h * (t3 - t2)
    }
}

/// The curve as points about [`STEP`] apart, evenly spaced along its length.
fn evenly(curve: &Cubic) -> Vec<Vec3> {
    let mut dense: Vec<Vec3> = Vec::new();
    for i in 0..curve.points.len().saturating_sub(1) {
        let steps = ((curve.knots[i + 1] - curve.knots[i]) / (STEP * 0.25)).ceil() as usize;
        for k in 0..steps {
            dense.push(curve.at(i, k as f32 / steps as f32));
        }
    }
    dense.extend(curve.points.last());
    let mut along = vec![0.0f32];
    for pair in dense.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let total = along[along.len() - 1];
    if total < STEP {
        return Vec::new();
    }
    let count = (total / STEP).round().max(2.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    let mut i = 0;
    for k in 0..=count {
        let s = total * k as f32 / count as f32;
        while i + 2 < along.len() && along[i + 1] < s {
            i += 1;
        }
        let t = ((s - along[i]) / (along[i + 1] - along[i]).max(1e-9)).clamp(0.0, 1.0);
        out.push(dense[i].lerp(dense[i + 1], t));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_road_passes_through_every_point_with_the_right_width() {
        let nodes = [
            Node::new(Vec3::new(0.0, 52.0, 0.0), 10.0),
            Node::new(Vec3::new(50.0, 58.0, -30.0), 11.0),
            Node::new(Vec3::new(90.0, 66.0, 20.0), 9.0),
            Node::new(Vec3::new(150.0, 75.0, 0.0), 10.0),
        ];
        let route = through(&nodes, Some(Vec3::X), Some(Vec3::X), Bank::Auto);
        let run = &route.runs[0];
        for node in &nodes {
            let near = run
                .samples
                .iter()
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(node.pos)
                        .total_cmp(&b.pos.distance_squared(node.pos))
                })
                .unwrap();
            assert!(near.pos.distance(node.pos) < 0.2, "{node:?} {near:?}");
            assert!((near.width - node.width).abs() < 0.1);
        }
        assert!(run.start().forward.abs_diff_eq(Vec3::X, 1e-3));
        assert!(run.end().bank().abs() < 1e-3);
        // Curvature is continuous: neighbouring turns are alike.
        let turns: Vec<f32> = run
            .samples
            .windows(2)
            .map(|p| p[0].forward.angle_between(p[1].forward))
            .collect();
        for pair in turns.windows(2) {
            assert!((pair[0] - pair[1]).abs() < 0.004, "{pair:?}");
        }
    }

    #[test]
    fn it_leans_into_the_curve() {
        // Bends to the left (from -Z towards -X).
        let nodes = [
            Vec3::ZERO,
            Vec3::new(-10.0, 0.0, -40.0),
            Vec3::new(-50.0, 0.0, -60.0),
        ]
        .map(|p| Node::new(p, 10.0));
        let route = through(&nodes, Some(Vec3::NEG_Z), Some(Vec3::NEG_X), Bank::Auto);
        let middle = route.runs[0].at(route.length() / 2.0);
        assert!(middle.bank() < -0.2, "{}", middle.bank());
        assert!(middle.rails[1] > middle.rails[0], "{:?}", middle.rails);
    }
}
