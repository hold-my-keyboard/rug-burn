//! Centre lines of tracks, ramps and bridges.
//!
//! A [`Draft`] is drawn like walking: so far straight on, so sharp a turn, so much higher at the end
//! of each leg. [`Draft::finish`] rounds the crests and dips and eases the banking in and out, so
//! that a car with little ground clearance rolls over every joint.

use asset_gen::sweep::Station as Section;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// Compass directions as yaw angles: 0 faces north (`-Z`), positive turns left.
pub const NORTH: f32 = 0.0;
pub const WEST: f32 = FRAC_PI_2;
pub const SOUTH: f32 = std::f32::consts::PI;
pub const EAST: f32 = -FRAC_PI_2;

/// Unit vector on the ground for a yaw angle.
pub fn heading(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// Distance between the fine samples a route is computed on.
const FINE: f32 = 0.5;
/// Heights and banking are averaged over this much way before and behind.
const EASE: f32 = 6.0;
/// Longest piece between two stations, and the most a road may turn in one.
const MAX_STEP: f32 = 7.0;
const MAX_TURN: f32 = 0.09;
/// Most a road may twist (change its bank) between two stations. A solid cannot twist, it bulges.
const MAX_TWIST: f32 = 0.045;

#[derive(Clone, Copy, Debug)]
struct Leg {
    length: f32,
    /// Radians, positive to the left.
    turn: f32,
    rise: f32,
    /// Radians, positive leans into a left turn.
    bank: f32,
}

/// A route under construction.
#[derive(Clone, Debug)]
pub struct Draft {
    start: Vec3,
    yaw: f32,
    legs: Vec<Leg>,
    ease: f32,
}

/// One point of a finished route, on the road surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub pos: Vec3,
    /// The way the road runs, slope included.
    pub along: Vec3,
    /// The road's normal, bank included.
    pub up: Vec3,
    /// Distance from the start, measured on the ground plan.
    pub s: f32,
}

impl Station {
    pub fn right(&self) -> Vec3 {
        self.along.cross(self.up)
    }

    pub fn section(&self) -> Section {
        Section {
            at: self.pos,
            right: self.right(),
            up: self.up,
        }
    }

    pub fn yaw(&self) -> f32 {
        (-self.along.x).atan2(-self.along.z)
    }

    /// The place at this share of the straight way to another station.
    fn towards(&self, other: &Self, t: f32) -> Self {
        Self {
            pos: self.pos.lerp(other.pos, t),
            along: self.along.lerp(other.along, t).normalize_or(self.along),
            up: self.up.lerp(other.up, t).normalize_or(self.up),
            s: self.s + (other.s - self.s) * t,
        }
    }
}

/// A finished centre line.
#[derive(Clone, Debug, Default)]
pub struct Route {
    /// As few as the bends allow, for solids.
    pub stations: Vec<Station>,
    /// Every [`FINE`] of the way, for everything that is seen.
    pub fine: Vec<Station>,
    /// How far a car has driven at each of the fine stations. Slopes are longer than on the plan.
    driven: Vec<f32>,
}

impl Draft {
    pub fn new(start: Vec3, yaw: f32) -> Self {
        Self {
            start,
            yaw,
            legs: Vec::new(),
            ease: EASE,
        }
    }

    /// Straight on, ending `rise` higher.
    pub fn go(self, length: f32, rise: f32) -> Self {
        self.leg(length, 0.0, rise, 0.0)
    }

    /// A curve to the left. `lean` is the banking in degrees.
    pub fn left(self, radius: f32, degrees: f32, rise: f32, lean: f32) -> Self {
        let turn = degrees.to_radians();
        self.leg(radius * turn, turn, rise, lean.to_radians())
    }

    pub fn right(self, radius: f32, degrees: f32, rise: f32, lean: f32) -> Self {
        let turn = degrees.to_radians();
        self.leg(radius * turn, -turn, rise, -lean.to_radians())
    }

    /// Moves over by `offset` (positive to the right) within `length`, heading the same way after.
    pub fn shift(self, offset: f32, length: f32, rise: f32) -> Self {
        let side = offset.abs().max(0.01);
        let radius = (length * length + side * side) / (4.0 * side);
        let turn = 2.0 * side.atan2(length);
        let arc = |sign: f32| (radius * turn, sign * turn, rise / 2.0, 0.0);
        let first = if offset > 0.0 { -1.0 } else { 1.0 };
        let (a, b) = (arc(first), arc(-first));
        self.leg(a.0, a.1, a.2, a.3).leg(b.0, b.1, b.2, b.3)
    }

    /// Rounds heights over more or less way than usual.
    pub fn ease(mut self, distance: f32) -> Self {
        self.ease = distance.max(FINE);
        self
    }

    fn leg(mut self, length: f32, turn: f32, rise: f32, bank: f32) -> Self {
        self.legs.push(Leg {
            length: length.max(0.01),
            turn,
            rise,
            bank,
        });
        self
    }

    /// Position on the ground plan, yaw, raw height and raw bank at a distance. Beyond the ends the
    /// first and last leg run on straight.
    fn raw(&self, s: f32) -> (Vec2, f32, f32, f32) {
        let mut at = Vec2::new(self.start.x, self.start.z);
        let (mut yaw, mut height, mut from) = (self.yaw, self.start.y, 0.0);
        let flat = |yaw: f32| Vec2::new(-yaw.sin(), -yaw.cos());
        for (i, leg) in self.legs.iter().enumerate() {
            let last = i + 1 == self.legs.len();
            let t = s - from;
            if t <= leg.length || last {
                let (inside, over) = (t.clamp(0.0, leg.length), t - t.clamp(0.0, leg.length));
                let turned = leg.turn * inside / leg.length;
                let end_yaw = yaw + turned;
                let mut p = at + chord(yaw, turned, inside);
                p += flat(end_yaw) * over;
                let h = height + leg.rise * t / leg.length;
                return (p, end_yaw, h, leg.bank);
            }
            at += chord(yaw, leg.turn, leg.length);
            yaw += leg.turn;
            height += leg.rise;
            from += leg.length;
        }
        (at, yaw, height, 0.0)
    }

    pub fn length(&self) -> f32 {
        self.legs.iter().map(|l| l.length).sum()
    }

    pub fn finish(&self) -> Route {
        let total = self.length();
        let steps = (total / FINE).ceil().max(1.0) as usize;
        let ds = total / steps as f32;
        let reach = (self.ease / ds).round().max(1.0) as i32;
        let raw: Vec<_> = (-reach..=steps as i32 + reach)
            .map(|i| self.raw(i as f32 * ds))
            .collect();
        let smooth = |i: usize, pick: fn(&(Vec2, f32, f32, f32)) -> f32| {
            let window = &raw[i..=i + 2 * reach as usize];
            window.iter().map(pick).sum::<f32>() / window.len() as f32
        };
        let fine: Vec<Station> = (0..=steps)
            .map(|i| {
                let (p, yaw, ..) = raw[i + reach as usize];
                let (h, bank) = (smooth(i, |r| r.2), smooth(i, |r| r.3));
                let window = 2.0 * reach as f32 * ds;
                let slope = (raw[i + 2 * reach as usize].2 - raw[i].2) / window;
                let along = (heading(yaw) + Vec3::Y * slope).normalize();
                let flat_right = heading(yaw).cross(Vec3::Y);
                let up = Quat::from_axis_angle(along, -bank) * flat_right.cross(along);
                Station {
                    pos: Vec3::new(p.x, h, p.y),
                    along,
                    up,
                    s: i as f32 * ds,
                }
            })
            .collect();
        // Few pieces where the road is straight, many where it turns.
        let mut stations = vec![fine[0]];
        for (i, here) in fine.iter().enumerate().skip(1) {
            let last = stations[stations.len() - 1];
            let next = fine.get(i + 1).unwrap_or(here);
            let turned = last.along.angle_between(next.along);
            let twisted = (last.right().y - next.right().y).abs();
            if i == steps || next.s - last.s > MAX_STEP || turned > MAX_TURN || twisted > MAX_TWIST
            {
                stations.push(*here);
            }
        }
        Route::new(stations, fine)
    }
}

/// The part of a row of stations between two distances. It ends on the straight lines between them, where the solids
/// of the road are.
fn cut(row: &[Station], from: f32, to: f32) -> Vec<Station> {
    let mut out = Vec::new();
    for pair in row.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let on = |s: f32| a.towards(b, (s - a.s) / (b.s - a.s));
        if (a.s..b.s).contains(&from) {
            out.push(on(from));
        }
        if b.s > from && b.s < to {
            out.push(*b);
        } else if a.s < to && b.s >= to {
            out.push(on(to));
        }
    }
    out
}

/// Where an arc ends that starts at the origin heading `yaw` and turns by `turn` over `length`.
fn chord(yaw: f32, turn: f32, length: f32) -> Vec2 {
    if turn.abs() < 1e-5 {
        return Vec2::new(-yaw.sin(), -yaw.cos()) * length;
    }
    let radius = length / turn;
    // Integral of the heading over the turn.
    Vec2::new(
        ((yaw + turn).cos() - yaw.cos()) * radius,
        -((yaw + turn).sin() - yaw.sin()) * radius,
    )
}

impl Route {
    fn new(stations: Vec<Station>, fine: Vec<Station>) -> Self {
        let mut driven = vec![0.0];
        for pair in fine.windows(2) {
            driven.push(driven[driven.len() - 1] + pair[0].pos.distance(pair[1].pos));
        }
        Self {
            stations,
            fine,
            driven,
        }
    }

    /// The middle of something that lies beside a straight stretch of this road, exactly as high: `offset` to the
    /// right of it (or to the left, if negative), between two distances.
    pub fn beside(&self, offset: f32, from: f32, to: f32) -> Self {
        let moved = |row: &[Station]| {
            let mut row = cut(row, from, to);
            for station in &mut row {
                station.pos += station.right() * offset;
                station.s -= from;
            }
            row
        };
        Self::new(moved(&self.stations), moved(&self.fine))
    }

    /// Length on the plan.
    pub fn length(&self) -> f32 {
        self.stations.last().map_or(0.0, |s| s.s)
    }

    pub fn first(&self) -> Vec3 {
        self.stations.first().map_or(Vec3::ZERO, |s| s.pos)
    }

    pub fn last(&self) -> Vec3 {
        self.stations.last().map_or(Vec3::ZERO, |s| s.pos)
    }

    /// The road at a distance from the start, measured on the plan.
    pub fn at(&self, s: f32) -> Station {
        let i = self.fine.partition_point(|p| p.s <= s);
        self.between(i, |k| self.fine[k].s, s)
    }

    /// The road after a car has driven this far.
    pub fn driven_at(&self, way: f32) -> Station {
        let i = self.driven.partition_point(|d| *d <= way);
        self.between(i, |k| self.driven[k], way)
    }

    /// How far a car has driven when it is at distance `s` of the plan.
    pub fn driven(&self, s: f32) -> f32 {
        let i = self.index(self.fine.partition_point(|p| p.s <= s));
        let (a, b) = (self.fine[i - 1].s, self.fine[i].s);
        let t = ((s - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
        self.driven[i - 1] + (self.driven[i] - self.driven[i - 1]) * t
    }

    /// The end of the fine stretch that ends at station `i`, kept inside the road.
    fn index(&self, i: usize) -> usize {
        i.clamp(1, self.fine.len() - 1)
    }

    fn between(&self, i: usize, measure: impl Fn(usize) -> f32, s: f32) -> Station {
        let i = self.index(i);
        let (a, b) = (self.fine[i - 1], self.fine[i]);
        let (from, to) = (measure(i - 1), measure(i));
        let t = ((s - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
        a.towards(&b, t)
    }

    /// The same road at other heights: `height` tells it for a distance that a car has driven.
    pub fn at_heights(&self, height: impl Fn(f32) -> f32) -> Self {
        let mut out = self.clone();
        for station in out.fine.iter_mut().chain(&mut out.stations) {
            station.pos.y = height(self.driven(station.s));
        }
        out
    }

    /// Distances for navigation nodes: no straight line between two of them cuts a corner by more
    /// than `slack`, none is longer than `longest`, and every one of `marks` is among them.
    pub fn waypoints(&self, longest: f32, slack: f32, marks: &[f32]) -> Vec<f32> {
        let total = self.length();
        let mut goals: Vec<f32> = marks
            .iter()
            .copied()
            .filter(|m| *m > 4.0 && *m < total - 4.0)
            .chain([total])
            .collect();
        goals.sort_by(f32::total_cmp);
        let mut out = vec![0.0];
        let mut from = 0.0;
        for goal in goals {
            while from < goal - 0.01 {
                let mut to = (from + longest).min(goal);
                while to - from > 6.0 && self.sag(from, to) > slack {
                    to -= 1.0;
                }
                // Two even steps instead of a long one and a stub.
                if goal - to > 0.01 && goal - to < 9.0 {
                    to = (from + goal) / 2.0;
                }
                out.push(to);
                from = to;
            }
        }
        out
    }

    /// How far the road strays from the straight line between two of its points.
    fn sag(&self, from: f32, to: f32) -> f32 {
        let (a, b) = (self.at(from).pos, self.at(to).pos);
        let line = (b - a).with_y(0.0).normalize_or(Vec3::X);
        (1..8)
            .map(|k| {
                let p = self.at(from + (to - from) * k as f32 / 8.0).pos - a;
                p.with_y(0.0).reject_from(line).length()
            })
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_go_where_a_driver_expects() {
        // North, left a quarter turn, on: ends in the west, heading west.
        let r = Draft::new(Vec3::ZERO, NORTH)
            .go(10.0, 0.0)
            .left(20.0, 90.0, 5.0, 15.0)
            .go(10.0, 0.0)
            .finish();
        let end = r.last();
        assert!(end.distance(Vec3::new(-30.0, 5.0, -30.0)) < 0.2, "{end}");
        let last = r.stations.last().unwrap();
        assert!((last.along - Vec3::NEG_X).length() < 0.01);
        // Half way round, the road leans to the inside, which is behind and to the left.
        let mid = r.at(10.0 + 20.0 * FRAC_PI_2 / 2.0);
        assert!(mid.up.x < -0.05 && mid.up.z > 0.05, "{}", mid.up);
        assert!((mid.right() - mid.along.cross(mid.up)).length() < 1e-4);
    }

    #[test]
    fn a_shift_keeps_the_heading() {
        let r = Draft::new(Vec3::ZERO, EAST)
            .shift(12.0, 60.0, 9.0)
            .go(5.0, 0.0)
            .finish();
        let end = r.last();
        assert!(end.distance(Vec3::new(65.0, 9.0, 12.0)) < 0.3, "{end}");
        assert!((r.stations.last().unwrap().along - Vec3::X).length() < 0.02);
    }

    /// Otherwise there would be a lip between the two, and cars would trip over it.
    #[test]
    fn what_lies_beside_a_ramp_is_as_high_as_the_ramp() {
        let ramp = Draft::new(Vec3::new(5.0, 0.0, 7.0), WEST)
            .go(4.0, 0.0)
            .go(20.0, 8.0)
            .go(7.0, 0.0)
            .ease(3.0)
            .finish();
        let side = ramp.beside(10.0, 8.5, 29.9);
        assert!((side.length() - 21.4).abs() < 1e-3);
        // Whoever drives west has the north on the right.
        assert!((side.first() - Vec3::new(-3.5, side.first().y, -3.0)).length() < 1e-3);
        let height = |row: &[Station], s: f32| {
            let i = row.partition_point(|p| p.s <= s).clamp(1, row.len() - 1);
            let (a, b) = (&row[i - 1], &row[i]);
            a.towards(b, (s - a.s) / (b.s - a.s)).pos.y
        };
        for i in 0..=42 {
            let s = (i as f32 * 0.5).min(side.length());
            let gap = height(&side.stations, s) - height(&ramp.stations, s + 8.5);
            assert!(gap.abs() < 1e-3, "{gap} at {s}");
            assert!((side.at(s).pos.y - ramp.at(s + 8.5).pos.y).abs() < 1e-3);
        }
    }

    #[test]
    fn crests_are_round() {
        let r = Draft::new(Vec3::ZERO, NORTH)
            .go(10.0, 0.0)
            .go(50.0, 25.0)
            .go(10.0, 0.0)
            .finish();
        assert!((r.first().y, r.last().y) == (0.0, 25.0));
        for pair in r.stations.windows(2) {
            assert!(pair[0].along.angle_between(pair[1].along) < 0.2);
        }
    }
}
