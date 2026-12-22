//! The line a race follows: from gate to gate along the roads of the arena. Pure geometry.
//!
//! Positions, wrong-way warnings and "you fell off, back you go" all come from asking where on this
//! line a car is.

use crate::arena::Checkpoint;
use crate::nav::{NavGraph, NodeId};
use bevy::prelude::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A road between two gates that is this many times longer than the straight line is a gap in the
/// road map, not a road.
const MAX_DETOUR: f32 = 8.0;
/// A gate is on the road where nodes of the map lie between its posts, no further than this before
/// or behind it. Without such a node it takes the closest one within the larger reach.
const GATE_DEPTH: f32 = 30.0;
const GATE_REACH: f32 = 45.0;
/// Going straight from a gate to a node counts as this much longer than it is, so that the way
/// rather follows the nodes.
const SHORTCUT: f32 = 1.15;
/// How far below and above a gate a car may cross it. The levels of the room are further apart.
const GATE_BELOW: f32 = 6.0;
const GATE_ABOVE: f32 = 22.0;
/// The driving direction at a place is measured over this stretch of road, so a kink in the road
/// map does not count as a bend.
const LOOK_BACK: f32 = 6.0;
const LOOK_AHEAD: f32 = 12.0;

/// A lap, cut into legs from gate to gate.
#[derive(Clone, Debug, Default)]
pub struct Course {
    pub gates: Vec<Checkpoint>,
    /// `legs[i]` goes from gate `i` to the next one.
    legs: Vec<Leg>,
    /// Units from the start line to each gate.
    starts: Vec<f32>,
    /// Units of road from every node of the map to every gate: `roads[gate][node]`.
    roads: Vec<Vec<f32>>,
    pub lap_length: f32,
}

#[derive(Clone, Debug)]
struct Leg {
    points: Vec<Vec3>,
    /// Distance from the start of the leg to each point.
    at: Vec<f32>,
}

/// A spot on the course.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Units from the start of the leg.
    pub along: f32,
    pub point: Vec3,
    /// Driving direction there.
    pub forward: Vec3,
}

impl Leg {
    fn new(mut points: Vec<Vec3>) -> Self {
        points.dedup_by(|a, b| a.distance(*b) < 0.5);
        let mut at = vec![0.0];
        for pair in points.windows(2) {
            at.push(at[at.len() - 1] + pair[0].distance(pair[1]));
        }
        Self { points, at }
    }

    fn length(&self) -> f32 {
        self.at[self.at.len() - 1]
    }

    fn point(&self, along: f32) -> Vec3 {
        let next = self.at.partition_point(|a| *a <= along);
        if next == 0 {
            return self.points[0];
        }
        if next == self.points.len() {
            return self.points[next - 1];
        }
        let share = (along - self.at[next - 1]) / (self.at[next] - self.at[next - 1]);
        self.points[next - 1].lerp(self.points[next], share)
    }

    fn place(&self, along: f32) -> Place {
        let along = along.clamp(0.0, self.length());
        let ahead = self.point(along + LOOK_AHEAD) - self.point(along - LOOK_BACK);
        Place {
            along,
            point: self.point(along),
            forward: ahead.normalize_or(Vec3::NEG_Z),
        }
    }

    /// The place closest to a point. Height counts double: the floor below a shelf is not the shelf.
    fn closest(&self, p: Vec3) -> Place {
        let cost = |q: Vec3| {
            let d = q - p;
            Vec3::new(d.x, d.y * 2.0, d.z).length_squared()
        };
        let mut best = (cost(self.points[0]), 0.0);
        for (i, pair) in self.points.windows(2).enumerate() {
            let step = pair[1] - pair[0];
            let share = ((p - pair[0]).dot(step) / step.length_squared()).clamp(0.0, 1.0);
            let here = cost(pair[0] + step * share);
            if here < best.0 {
                best = (here, self.at[i] + (self.at[i + 1] - self.at[i]) * share);
            }
        }
        self.place(best.1)
    }
}

impl Course {
    /// Lays the course through the gates. Fewer than two gates make no course.
    pub fn new(gates: &[Checkpoint], nav: &NavGraph) -> Self {
        if gates.len() < 2 {
            return Self::default();
        }
        let count = gates.len();
        let roads: Vec<Roads> = gates
            .iter()
            .map(|gate| Roads::to(nav, &around_gate(nav, gate, false)))
            .collect();
        let mut legs = Vec::with_capacity(count);
        for (i, gate) in gates.iter().enumerate() {
            let next = &gates[(i + 1) % count];
            let straight = gate.position.distance(next.position);
            let ways = &roads[(i + 1) % count];
            let road = around_gate(nav, gate, true)
                .into_iter()
                .map(|(node, near)| (near + ways.distance[node as usize], node))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .and_then(|(_, from)| ways.route(from))
                .map(|route| {
                    let mut points = vec![gate.position];
                    points.extend(route.iter().map(|id| nav.node(*id).position));
                    points.push(next.position);
                    Leg::new(points)
                })
                .filter(|leg| leg.length() <= straight * MAX_DETOUR + 20.0);
            if road.is_none() && !nav.nodes.is_empty() {
                warn!(
                    "race course: no road from gate {i} to the next one, taking the straight line"
                );
            }
            legs.push(road.unwrap_or_else(|| Leg::new(vec![gate.position, next.position])));
        }
        let mut starts = Vec::with_capacity(count);
        let mut lap_length = 0.0;
        for leg in &legs {
            starts.push(lap_length);
            lap_length += leg.length();
        }
        Self {
            gates: gates.to_vec(),
            legs,
            starts,
            roads: roads.into_iter().map(|r| r.distance).collect(),
            lap_length,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.gates.is_empty()
    }

    /// Where everybody drives to from the starting grid: past the start line, which is gate 0.
    pub fn first_gate(&self) -> u8 {
        u8::from(!self.is_empty())
    }

    /// The gate a car has passed when `gate` is its next one.
    pub fn before(&self, gate: usize) -> usize {
        (gate + self.gates.len() - 1) % self.gates.len()
    }

    /// Length of the leg that leads to `gate`.
    pub fn leg_length(&self, gate: usize) -> f32 {
        self.legs[self.before(gate)].length()
    }

    /// Where a car on its way to `gate` is on the course.
    pub fn locate(&self, gate: usize, p: Vec3) -> Place {
        self.legs[self.before(gate)].closest(p)
    }

    /// The place `back` units before `gate`, along the leg that leads to it and those before that.
    pub fn place_before(&self, gate: usize, back: f32) -> Place {
        let mut leg = self.before(gate);
        let mut left = back;
        for _ in 0..self.legs.len() {
            if left <= self.legs[leg].length() {
                break;
            }
            left -= self.legs[leg].length();
            leg = self.before(leg);
        }
        self.legs[leg].place(self.legs[leg].length() - left)
    }

    /// The place `ahead` units after `gate`, on the leg that leaves it.
    pub fn place_after(&self, gate: usize, ahead: f32) -> Place {
        self.legs[gate].place(ahead)
    }

    /// The place `ahead` units after `gate`, or before it if that is negative.
    pub fn place_near(&self, gate: usize, ahead: f32) -> Place {
        if ahead < 0.0 {
            self.place_before(gate, -ahead)
        } else {
            self.place_after(gate, ahead)
        }
    }

    /// Units driven since the start line, for a car with `lap` laps behind it and `gate` ahead. Cars
    /// that wait behind the start line get a negative number.
    pub fn progress(&self, lap: u8, gate: usize, p: Vec3) -> f32 {
        let leg = self.before(gate);
        let place = self.legs[leg].closest(p);
        let along = if place.along > 0.0 {
            place.along
        } else {
            -place.point.distance(p)
        };
        self.start_of(lap, gate) + along
    }

    /// Units from the start line to the gate a car has just passed, for a car with `lap` laps behind
    /// it and `gate` ahead.
    pub fn start_of(&self, lap: u8, gate: usize) -> f32 {
        f32::from(lap) * self.lap_length + self.starts[self.before(gate)]
    }

    /// How many gates a car with `lap` laps behind it and `gate` ahead has passed since the start.
    pub fn passed(&self, lap: u8, gate: usize) -> usize {
        lap as usize * self.gates.len() + self.before(gate)
    }

    /// Whether something that moved from `from` to `to` went through a gate, in the right direction,
    /// and after which share of the way. `reach` is how much of it may stick out over the posts.
    pub fn crossed(&self, gate: usize, from: Vec3, to: Vec3, reach: f32) -> Option<f32> {
        let gate = &self.gates[gate];
        let forward = gate.forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let (before, after) = (
            (from - gate.position).dot(forward),
            (to - gate.position).dot(forward),
        );
        if before >= 0.0 || after < 0.0 {
            return None;
        }
        let share = before / (before - after);
        let at = from.lerp(to, share) - gate.position;
        let side = at.dot(forward.cross(Vec3::Y));
        let through =
            side.abs() <= gate.half_width + reach && at.y > -GATE_BELOW && at.y < GATE_ABOVE;
        through.then_some(share)
    }

    /// Units of road from a point to `gate`, or `None` when the map does not know a way.
    pub fn road(&self, nav: &NavGraph, p: Vec3, gate: usize) -> Option<f32> {
        let node = nav.nearest(p)?;
        let road = *self.roads.get(gate)?.get(node as usize)?;
        road.is_finite()
            .then(|| road + p.distance(nav.node(node).position))
    }
}

/// The nodes where the road leaves a gate, or where it arrives there, with their distance from it.
fn around_gate(nav: &NavGraph, gate: &Checkpoint, leaving: bool) -> Vec<(NodeId, f32)> {
    let forward = gate.forward.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y);
    let towards = if leaving { 1.0 } else { -1.0 };
    // A node a little on the wrong side of the line does no harm.
    let nodes = nav.nodes.iter().enumerate().filter_map(|(id, node)| {
        let offset = node.position - gate.position;
        let ahead = offset.dot(forward) * towards;
        (ahead > -3.0).then_some((id as NodeId, offset, ahead))
    });
    let between_the_posts: Vec<_> = nodes
        .clone()
        .filter(|(_, offset, ahead)| {
            *ahead < GATE_DEPTH
                && offset.dot(right).abs() < gate.half_width
                && offset.y.abs() < GATE_BELOW
        })
        .map(|(id, offset, _)| (id, offset.length() * SHORTCUT))
        .collect();
    if !between_the_posts.is_empty() {
        return between_the_posts;
    }
    // Height counts double: the floor below a shelf is not the shelf.
    nodes
        .map(|(id, offset, _)| (id, (offset * Vec3::new(1.0, 2.0, 1.0)).length()))
        .filter(|(_, distance)| *distance < GATE_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .or_else(|| {
            let id = nav.nearest(gate.position)?;
            Some((id, nav.node(id).position.distance(gate.position)))
        })
        .into_iter()
        .collect()
}

/// The shortest ways from everywhere to one place.
struct Roads {
    distance: Vec<f32>,
    /// The node to drive to next.
    next: Vec<Option<NodeId>>,
}

impl Roads {
    /// `goals` are the nodes around the place, with their distance from it.
    fn to(nav: &NavGraph, goals: &[(NodeId, f32)]) -> Self {
        let count = nav.nodes.len();
        let mut roads = Self {
            distance: vec![f32::INFINITY; count],
            next: vec![None; count],
        };
        let mut into: Vec<Vec<(NodeId, f32)>> = vec![Vec::new(); count];
        for link in &nav.links {
            let length = nav
                .node(link.from)
                .position
                .distance(nav.node(link.to).position);
            into[link.to as usize].push((link.from, length));
        }
        // Lengths are positive, so their bit patterns sort like the numbers.
        let mut open = BinaryHeap::new();
        for (goal, near) in goals {
            roads.distance[*goal as usize] = *near;
            open.push((Reverse(near.to_bits()), *goal));
        }
        while let Some((Reverse(bits), node)) = open.pop() {
            let so_far = f32::from_bits(bits);
            if so_far > roads.distance[node as usize] {
                continue;
            }
            for (from, length) in &into[node as usize] {
                let total = so_far + length;
                if total < roads.distance[*from as usize] {
                    roads.distance[*from as usize] = total;
                    roads.next[*from as usize] = Some(node);
                    open.push((Reverse(total.to_bits()), *from));
                }
            }
        }
        roads
    }

    /// All nodes on the way from `from` to the goal.
    fn route(&self, from: NodeId) -> Option<Vec<NodeId>> {
        if !self.distance[from as usize].is_finite() {
            return None;
        }
        let mut route = vec![from];
        let mut here = from;
        while let Some(next) = self.next[here as usize] {
            route.push(next);
            here = next;
        }
        Some(route)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::{LinkKind, NavLink, NavNode, NavZone};

    /// A square block with one gate in the middle of each side, driven clockwise seen from above,
    /// and a ring road with rounded corners around it.
    fn block() -> (Vec<Checkpoint>, NavGraph) {
        let gate = |x: f32, z: f32, forward| Checkpoint {
            position: Vec3::new(x, 0.0, z),
            forward,
            half_width: 10.0,
        };
        let gates = vec![
            gate(0.0, -100.0, Vec3::X),
            gate(100.0, 0.0, Vec3::Z),
            gate(0.0, 100.0, Vec3::NEG_X),
            gate(-100.0, 0.0, Vec3::NEG_Z),
        ];
        let mut nav = NavGraph::default();
        let ring = 32;
        for i in 0..ring {
            let angle = i as f32 / ring as f32 * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            // Between a circle and a square, so that it passes through the gates.
            let reach = 100.0 / sin.abs().max(cos.abs()).powf(0.7);
            nav.nodes.push(NavNode {
                position: Vec3::new(sin * reach, 0.0, -cos * reach),
                radius: 8.0,
                zone: NavZone::Floor,
                vantage: 0.0,
                cover: 0.0,
            });
            nav.links.push(NavLink {
                from: i,
                to: (i + 1) % ring,
                kind: LinkKind::Drive,
                width: 12.0,
            });
        }
        (gates, nav)
    }

    #[test]
    fn the_course_follows_the_road_and_not_the_straight_line() {
        let (gates, nav) = block();
        let course = Course::new(&gates, &nav);
        let straight = gates[0].position.distance(gates[1].position);
        assert!(course.leg_length(1) > straight * 1.05);
        assert!(course.leg_length(1) < 220.0, "{}", course.leg_length(1));
        // Halfway through the first leg is the corner. Before it goes east, after it south.
        let place = course.locate(1, Vec3::new(75.0, 0.0, -75.0));
        assert!((place.along / course.leg_length(1) - 0.5).abs() < 0.1);
        let before = course.locate(1, Vec3::new(50.0, 0.0, -95.0));
        let after = course.locate(1, Vec3::new(95.0, 0.0, -50.0));
        assert!(before.along < place.along && place.along < after.along);
        assert!(before.forward.x > 0.9, "{before:?}");
        assert!(after.forward.z > 0.9, "{after:?}");
    }

    #[test]
    fn a_side_road_that_starts_at_a_gate_does_not_lead_the_course_astray() {
        let (mut gates, mut nav) = block();
        gates[1].position = Vec3::new(97.0, 0.0, 5.0);
        let straight_on = Course::new(&gates, &nav).leg_length(2);
        // Closer to the gate than the ring road, but from here it goes back to the last corner.
        let side = nav.nodes.len() as NodeId;
        nav.nodes.push(NavNode {
            position: Vec3::new(95.0, 0.0, 7.0),
            ..nav.nodes[0]
        });
        nav.links.push(NavLink {
            from: side,
            to: 4,
            ..nav.links[0]
        });
        assert_eq!(Course::new(&gates, &nav).leg_length(2), straight_on);
    }

    #[test]
    fn without_a_road_map_the_course_is_straight() {
        let (gates, _) = block();
        let course = Course::new(&gates, &NavGraph::default());
        let straight = gates[0].position.distance(gates[1].position);
        assert!((course.leg_length(1) - straight).abs() < 1e-3);
        assert_eq!(course.road(&NavGraph::default(), Vec3::ZERO, 1), None);
        assert!(Course::new(&gates[..1], &NavGraph::default()).is_empty());
    }

    #[test]
    fn progress_grows_all_the_way_round() {
        let (gates, nav) = block();
        let course = Course::new(&gates, &nav);
        let mut before = f32::NEG_INFINITY;
        let (mut lap, mut gate) = (0u8, 1usize);
        let steps = 400;
        let mut last = gates[0].position + Vec3::NEG_X * 5.0;
        for i in 1..steps * 2 {
            // Half a unit inside the road, so it is not exactly on the line.
            let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            let reach = 99.5 / sin.abs().max(cos.abs()).powf(0.7);
            let here = Vec3::new(sin * reach, 0.0, -cos * reach);
            if course.crossed(gate, last, here, 2.0).is_some() {
                if gate == 0 {
                    lap += 1;
                }
                gate = (gate + 1) % gates.len();
            }
            let now = course.progress(lap, gate, here);
            assert!(now > before - 1.0, "step {i}: {before} then {now}");
            before = before.max(now);
            last = here;
        }
        assert_eq!((lap, gate), (1, 0));
        assert!(before > course.lap_length * 1.95);
        assert_eq!(course.passed(0, 1), 0);
        assert_eq!(course.passed(1, 0), 7);
    }

    #[test]
    fn cars_on_the_grid_are_behind_the_line() {
        let (gates, nav) = block();
        let course = Course::new(&gates, &nav);
        let row = |back: f32| course.progress(0, 1, gates[0].position - Vec3::X * back);
        assert!(row(5.0) < 0.0 && row(20.0) < row(5.0));
        let slot = course.place_before(0, 20.0);
        assert!(slot.point.distance(gates[0].position) < 21.0);
        assert!(slot.forward.x > 0.9, "{slot:?}");
        assert_eq!(course.place_near(0, -20.0), slot);
        assert_eq!(course.place_near(0, 20.0), course.place_after(0, 20.0));
        // Further back than the whole last leg.
        let far = course.place_before(0, course.leg_length(0) + 10.0);
        assert!(far.point.distance(gates[3].position) < 12.0, "{far:?}");
    }

    #[test]
    fn a_gate_counts_only_forwards_and_between_the_posts() {
        let (gates, nav) = block();
        let course = Course::new(&gates, &nav);
        let crossed = |from: Vec3, to: Vec3, reach| course.crossed(0, from, to, reach).is_some();
        let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, -100.0 + z);
        assert!(crossed(at(-1.0, 0.0, 0.0), at(1.0, 0.0, 0.0), 0.0));
        assert!(!crossed(at(1.0, 0.0, 0.0), at(-1.0, 0.0, 0.0), 0.0));
        assert!(!crossed(at(-1.0, 0.0, 12.0), at(1.0, 0.0, 12.0), 1.0));
        assert!(crossed(at(-1.0, 0.0, 11.0), at(1.0, 0.0, 11.0), 1.5));
        assert!(
            crossed(at(-1.0, 12.0, 0.0), at(1.0, 12.0, 0.0), 0.0),
            "a jump"
        );
        assert!(
            !crossed(at(-1.0, 40.0, 0.0), at(1.0, 40.0, 0.0), 0.0),
            "a level above"
        );
        let share = course.crossed(0, at(-3.0, 0.0, 0.0), at(1.0, 0.0, 0.0), 0.0);
        assert_eq!(share, Some(0.75));
    }

    #[test]
    fn the_road_tells_how_far_a_fallen_car_has_to_go() {
        let (gates, nav) = block();
        let course = Course::new(&gates, &nav);
        let near = course.road(&nav, Vec3::new(99.0, 0.0, -20.0), 1).unwrap();
        // The ring is one-way: just past the gate it is a whole lap.
        let past = course.road(&nav, Vec3::new(97.0, 0.0, 25.0), 1).unwrap();
        assert!(near < 40.0 && past > 500.0, "{near} {past}");
    }
}
