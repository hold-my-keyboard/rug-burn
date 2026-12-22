//! The line a belt follows around its wheels.
//!
//! Works in the side view of a vehicle: `x` is the game's `Z` (towards the rear), `y` is up. The belt
//! runs the way it moves when driving forwards: backwards along the ground, up at the rear, forwards
//! on top. The wheels are on its left.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// A wheel the belt goes around, and how far it hangs through on the way to the next one.
#[derive(Clone, Copy, Debug)]
pub struct Support {
    pub center: Vec2,
    /// Radius of the pin line, not of the wheel.
    pub radius: f32,
    pub sag: f32,
}

/// A closed line with its length at every point.
pub struct BeltPath {
    points: Vec<Vec2>,
    along: Vec<f32>,
    /// For every support: distance along the line where the belt lies on it, and the direction from
    /// its centre there.
    touches: Vec<(f32, f32)>,
}

/// Direction that is to the right of `d`, away from the wheels.
fn outwards(d: Vec2) -> Vec2 {
    Vec2::new(d.y, -d.x)
}

/// Where the straight stretch between two wheels leaves them, as a direction from both centres.
fn tangent(a: &Support, b: &Support) -> Vec2 {
    let between = b.center - a.center;
    let length = between.length().max(1e-4);
    let along = between / length;
    let lean = ((a.radius - b.radius) / length).clamp(-0.99, 0.99);
    along * lean + outwards(along) * (1.0 - lean * lean).sqrt()
}

impl BeltPath {
    /// A belt around `supports`, in the order it meets them.
    pub fn around(supports: &[Support]) -> Self {
        /// Angle between two points on an arc.
        const ARC_STEP: f32 = 0.05;
        /// Points on a stretch that sags.
        const SPAN_STEPS: u32 = 24;
        let n = supports.len();
        let mut points: Vec<Vec2> = Vec::new();
        let mut marks: Vec<(usize, f32)> = Vec::new();
        for i in 0..n {
            let (before, here, after) = (
                &supports[(i + n - 1) % n],
                &supports[i],
                &supports[(i + 1) % n],
            );
            let (into, out) = (tangent(before, here), tangent(here, after));
            // A wheel that the belt passes without bending is touched in one point.
            let bend = into.angle_to(out).rem_euclid(TAU);
            let bend = if bend > 1.5 * PI { 0.0 } else { bend };
            let steps = (bend / ARC_STEP).ceil() as u32;
            let first = points.len();
            for k in 0..=steps {
                let turn = bend * k as f32 / steps.max(1) as f32;
                points.push(here.center + Vec2::from_angle(turn).rotate(into) * here.radius);
            }
            let middle = Vec2::from_angle(bend * 0.5).rotate(into);
            marks.push((first + steps as usize / 2, middle.to_angle()));
            let from = here.center + out * here.radius;
            let to = after.center + out * after.radius;
            for k in 1..SPAN_STEPS {
                let t = k as f32 / SPAN_STEPS as f32;
                let hang = here.sag * 4.0 * t * (1.0 - t);
                points.push(from.lerp(to, t) - Vec2::Y * hang);
            }
        }
        let mut along = Vec::with_capacity(points.len() + 1);
        let mut total = 0.0;
        for i in 0..points.len() {
            along.push(total);
            total += points[i].distance(points[(i + 1) % points.len()]);
        }
        along.push(total);
        // The mark is the middle of the arc only if it has an even number of steps; walk the rest.
        let touches = marks
            .iter()
            .zip(supports)
            .map(|(&(index, angle), support)| {
                let there = (points[index] - support.center).to_angle();
                let rest = (angle - there + PI).rem_euclid(TAU) - PI;
                (along[index] + rest * support.radius, angle)
            })
            .collect();
        Self {
            points,
            along,
            touches,
        }
    }

    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The point `s` along the line, which goes round and round.
    pub fn at(&self, s: f32) -> Vec2 {
        let s = s.rem_euclid(self.length().max(1e-4));
        let i = self
            .along
            .partition_point(|&a| a <= s)
            .clamp(1, self.points.len())
            - 1;
        let (from, to) = (self.along[i], self.along[i + 1]);
        let t = (s - from) / (to - from).max(1e-6);
        self.points[i].lerp(self.points[(i + 1) % self.points.len()], t)
    }

    /// Where a pin has to be so that, on support `index`, one of a ring of pins `step` apart points
    /// straight up. The teeth of a sprocket are made to fit that.
    pub fn in_step_with(&self, index: usize, radius: f32, step: f32) -> f32 {
        let (s, angle) = self.touches[index];
        // Angles here grow along the belt, straight up is a quarter turn.
        let ahead = (std::f32::consts::FRAC_PI_2 - angle).rem_euclid(step);
        s + ahead * radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_belt_around_two_wheels_has_the_right_length() {
        let wheel = |x: f32| Support {
            center: Vec2::new(x, 1.0),
            radius: 0.5,
            sag: 0.0,
        };
        let path = BeltPath::around(&[wheel(-2.0), wheel(2.0)]);
        assert!(
            (path.length() - (8.0 + PI)).abs() < 0.01,
            "{}",
            path.length()
        );
        // Along the ground backwards, then up at the rear.
        let half = path.length() * 0.5;
        assert!(path.at(half * 0.2).y < 1.0);
        let start = path.in_step_with(1, 0.5, TAU / 8.0);
        let pin = path.at(start) - Vec2::new(2.0, 1.0);
        let turns = (pin.to_angle() - PI * 0.5) / (TAU / 8.0);
        assert!((turns - turns.round()).abs() < 0.02, "{turns}");
        assert!((path.at(start + path.length()) - path.at(start)).length() < 1e-3);
    }
}
