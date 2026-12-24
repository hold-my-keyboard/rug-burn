//! The arena's navigation graph, compiled for quick searching, with what the bots measured about it.

mod mobility;
mod search;
mod survey;

pub use mobility::Mobility;
pub use search::{Reach, Taste, ZONES, reach, route_to, zone_index};
pub use survey::survey;

use bevy::prelude::*;
use core_sim::prelude::*;
use smallvec::SmallVec;
use std::f32::consts::TAU;

/// A way between two places, with everything that does not depend on who drives it.
#[derive(Clone, Copy, Debug)]
pub struct Road {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: LinkKind,
    pub width: f32,
    pub length: f32,
    /// Height gained, negative when it goes down.
    pub rise: f32,
    /// Straight road before `from` that a car can use to gather speed.
    pub run_up: f32,
    /// What the tyres roll on for most of the way.
    pub surface: GroundSurface,
}

impl Road {
    /// Rise per unit of road, -1..1.
    pub fn slope(&self) -> f32 {
        if self.length < 0.01 {
            return 0.0;
        }
        (self.rise / self.length).clamp(-1.0, 1.0)
    }

    /// Ways that must be taken straight and with the right speed.
    pub fn is_special(&self) -> bool {
        is_special(self.kind)
    }
}

pub fn is_special(kind: LinkKind) -> bool {
    matches!(
        kind,
        LinkKind::Jump { .. } | LinkKind::Drop | LinkKind::Boost
    )
}

#[derive(Resource, Default)]
pub struct RoadMap {
    pub nodes: Vec<NavNode>,
    /// Sorted by `from`.
    pub roads: Vec<Road>,
    /// The roads leaving node `n` are `roads[first[n]..first[n + 1]]`.
    first: Vec<u32>,
    /// Indices into `roads` sorted by `to`, and where each node's share starts.
    arriving: Vec<u32>,
    first_arriving: Vec<u32>,
    /// Roads whose surface has been looked at.
    surveyed: usize,
    /// Raised with every new graph, so routes on an old one are dropped.
    pub edition: u32,
}

/// A road counts as straight on if it bends less than this, as a cosine (about 20 degrees).
const STRAIGHT: f32 = 0.94;
/// Longer run-ups than this are not worth counting.
const LONGEST_RUN_UP: f32 = 150.0;

impl RoadMap {
    pub fn is_empty(&self) -> bool {
        self.roads.is_empty()
    }

    /// How many roads have been looked at so far.
    pub fn surveyed(&self) -> usize {
        self.surveyed
    }

    pub fn compile(graph: &NavGraph, edition: u32) -> Self {
        let count = graph.nodes.len();
        let mut roads: Vec<Road> = graph
            .links
            .iter()
            .filter(|l| (l.from as usize) < count && (l.to as usize) < count && l.from != l.to)
            .map(|l| {
                let (a, b) = (graph.node(l.from).position, graph.node(l.to).position);
                Road {
                    from: l.from,
                    to: l.to,
                    kind: l.kind,
                    width: l.width,
                    length: a.distance(b).max(0.1),
                    rise: b.y - a.y,
                    run_up: 0.0,
                    surface: usual_surface(graph.node(l.to).zone),
                }
            })
            .collect();
        roads.sort_by_key(|r| (r.from, r.to));

        let offsets = |key: &dyn Fn(usize) -> NodeId| {
            let mut first = vec![0_u32; count + 1];
            for i in 0..roads.len() {
                first[key(i) as usize + 1] += 1;
            }
            for i in 0..count {
                first[i + 1] += first[i];
            }
            first
        };
        let mut arriving: Vec<u32> = (0..roads.len() as u32).collect();
        arriving.sort_by_key(|i| roads[*i as usize].to);
        let first = offsets(&|i| roads[i].from);
        let first_arriving = offsets(&|i| roads[arriving[i] as usize].to);

        let mut map = Self {
            nodes: graph.nodes.clone(),
            roads,
            first,
            arriving,
            first_arriving,
            surveyed: 0,
            edition,
        };
        for i in 0..map.roads.len() {
            if map.roads[i].is_special() {
                map.roads[i].run_up = map.straight_before(i, LONGEST_RUN_UP);
            }
        }
        map
    }

    pub fn node(&self, id: NodeId) -> &NavNode {
        &self.nodes[id as usize]
    }

    /// Indices of the roads leaving a node.
    pub fn leaving(&self, id: NodeId) -> std::ops::Range<usize> {
        self.first[id as usize] as usize..self.first[id as usize + 1] as usize
    }

    /// Indices of the roads arriving at a node.
    pub fn arriving(&self, id: NodeId) -> impl Iterator<Item = usize> + '_ {
        let range = self.first_arriving[id as usize] as usize
            ..self.first_arriving[id as usize + 1] as usize;
        self.arriving[range].iter().map(|i| *i as usize)
    }

    /// Where to wait at a node without blocking the roads through it: to the side with the widest gap
    /// between them. `half` is half the width of the car.
    pub fn lay_by(&self, id: NodeId, half: f32) -> Vec3 {
        let node = self.node(id);
        let room = (node.radius - half - 1.0).clamp(0.0, 9.0) * 0.8;
        let mut ways: SmallVec<[f32; 12]> = self
            .leaving(id)
            .map(|road| self.heading(road))
            .chain(self.arriving(id).map(|road| -self.heading(road)))
            .filter(|way| way.length_squared() > 0.5)
            .map(|way| way.x.atan2(way.z))
            .collect();
        if room < 1.5 || ways.is_empty() {
            return node.position;
        }
        ways.sort_by(f32::total_cmp);
        let next = |i: usize| ways.get(i + 1).copied().unwrap_or(ways[0] + TAU);
        let (widest, gap) = (0..ways.len())
            .map(|i| (i, next(i) - ways[i]))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .unwrap_or((0, 0.0));
        let angle = ways[widest] + gap * 0.5;
        node.position + Vec3::new(angle.sin(), 0.0, angle.cos()) * room
    }

    /// Horizontal direction of a road.
    pub fn heading(&self, road: usize) -> Vec3 {
        let r = &self.roads[road];
        (self.node(r.to).position - self.node(r.from).position)
            .with_y(0.0)
            .normalize_or_zero()
    }

    /// Length of straight road leading up to the start of `road`, following the straightest roads
    /// backwards.
    fn straight_before(&self, road: usize, limit: f32) -> f32 {
        let heading = self.heading(road);
        let mut at = self.roads[road].from;
        let mut total = 0.0;
        while total < limit {
            let next = self
                .arriving(at)
                .filter(|i| {
                    matches!(self.roads[*i].kind, LinkKind::Drive | LinkKind::Ramp)
                        && self.heading(*i).dot(heading) > STRAIGHT
                })
                .max_by(|a, b| {
                    self.heading(*a)
                        .dot(heading)
                        .total_cmp(&self.heading(*b).dot(heading))
                });
            let Some(next) = next else { break };
            total += self.roads[next].length;
            at = self.roads[next].from;
        }
        total.min(limit)
    }

    /// The nodes a car at `position` could drive to first, best first, with a rough distance.
    /// `blocked` answers whether something solid is between two points.
    pub fn entries(
        &self,
        position: Vec3,
        forward: Vec3,
        blocked: impl Fn(Vec3, Vec3) -> bool,
    ) -> SmallVec<[(NodeId, f32); 4]> {
        let mut near: SmallVec<[(NodeId, f32); 8]> = SmallVec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            let offset = node.position - position;
            // Being on the right shelf matters more than being close in plan view.
            let climb = (offset.y.abs() - 2.0).max(0.0) * 5.0;
            let flat = offset.with_y(0.0);
            let inside = (flat.length() - node.radius * 0.5).max(0.0);
            let behind = if flat.dot(forward) < 0.0 { 4.0 } else { 0.0 };
            let cost = inside + climb + behind;
            if near.len() == near.capacity() && near.last().is_some_and(|l| l.1 <= cost) {
                continue;
            }
            let place = near.partition_point(|n| n.1 <= cost);
            if near.len() == 8 {
                near.pop();
            }
            near.insert(place, (i as NodeId, cost));
        }
        let mut entries: SmallVec<[(NodeId, f32); 4]> = near
            .iter()
            .take(4)
            .map(|&(id, cost)| {
                let there = self.node(id).position + Vec3::Y * 1.6;
                let wall = blocked(position + Vec3::Y * 1.6, there);
                (id, cost + if wall { 60.0 } else { 0.0 })
            })
            .collect();
        entries.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        entries
    }

    /// The node nearest to a point, height differences counting several times.
    pub fn nearest(&self, point: Vec3) -> Option<NodeId> {
        let cost = |n: &NavNode| {
            let d = n.position - point;
            d.with_y(0.0).length() + (d.y.abs() - 2.0).max(0.0) * 4.0
        };
        self.nodes
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| cost(a).total_cmp(&cost(b)))
            .map(|(i, _)| i as NodeId)
    }
}

/// What the floor of a zone usually is, until the survey has looked.
fn usual_surface(zone: NavZone) -> GroundSurface {
    match zone {
        NavZone::Rug => GroundSurface::Carpet,
        NavZone::BedTop => GroundSurface::Fabric,
        NavZone::Track => GroundSurface::PlasticTrack,
        _ => GroundSurface::Hardwood,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn node(x: f32, y: f32, z: f32) -> NavNode {
        NavNode {
            position: Vec3::new(x, y, z),
            radius: 8.0,
            zone: NavZone::Floor,
            vantage: 0.0,
            cover: 0.0,
        }
    }

    pub fn link(from: NodeId, to: NodeId, kind: LinkKind, width: f32) -> NavLink {
        NavLink {
            from,
            to,
            kind,
            width,
        }
    }

    /// A square with a jump across the middle:
    ///
    /// ```text
    ///  5 ── 0 ── 1 ═jump═ 2
    ///       │             │
    ///       3 ─────────── 4
    /// ```
    pub fn square() -> NavGraph {
        let mut graph = NavGraph {
            nodes: vec![
                node(0.0, 0.0, 0.0),
                node(40.0, 0.0, 0.0),
                node(90.0, 0.0, 0.0),
                node(0.0, 0.0, 200.0),
                node(90.0, 0.0, 200.0),
                node(-60.0, 0.0, 0.0),
            ],
            links: Vec::new(),
        };
        for (a, b) in [(5, 0), (0, 1), (0, 3), (3, 4), (4, 2)] {
            graph.links.push(link(a, b, LinkKind::Drive, 20.0));
            graph.links.push(link(b, a, LinkKind::Drive, 20.0));
        }
        graph
            .links
            .push(link(1, 2, LinkKind::Jump { min_speed: 40.0 }, 12.0));
        graph
    }

    #[test]
    fn compiled_map_keeps_every_link() {
        let graph = square();
        let map = RoadMap::compile(&graph, 1);
        assert_eq!(map.roads.len(), graph.links.len());
        for (id, _) in graph.nodes.iter().enumerate() {
            let id = id as NodeId;
            assert_eq!(map.leaving(id).count(), graph.links_from(id).count());
            assert!(map.leaving(id).all(|r| map.roads[r].from == id));
            assert!(map.arriving(id).all(|r| map.roads[r].to == id));
        }
    }

    #[test]
    fn run_up_follows_straight_roads_back() {
        let map = RoadMap::compile(&square(), 1);
        let jump = map.roads.iter().find(|r| r.is_special()).unwrap();
        assert_eq!(jump.run_up, 100.0);
    }

    #[test]
    fn who_waits_does_not_block_the_road() {
        let map = RoadMap::compile(&square(), 1);
        for id in 0..map.nodes.len() as NodeId {
            let spot = map.lay_by(id, 1.4);
            let node = map.node(id);
            assert!(spot.distance(node.position) < node.radius);
            for road in map.leaving(id) {
                let offset = spot - node.position;
                let along = offset.dot(map.heading(road));
                let aside = (offset - map.heading(road) * along).length();
                assert!(
                    along < 0.1 || aside > 3.0,
                    "node {id}: {offset} blocks a road"
                );
            }
        }
        // No room, no lay-by.
        let mut graph = square();
        graph.nodes[1].radius = 2.0;
        let map = RoadMap::compile(&graph, 1);
        assert_eq!(map.lay_by(1, 1.4), graph.nodes[1].position);
    }

    #[test]
    fn a_broken_graph_is_ignored_not_fatal() {
        let mut graph = square();
        graph.links.push(link(3, 77, LinkKind::Drive, 20.0));
        graph.links.push(link(2, 2, LinkKind::Drive, 20.0));
        let map = RoadMap::compile(&graph, 1);
        assert_eq!(map.roads.len(), graph.links.len() - 2);
        assert!(RoadMap::compile(&NavGraph::default(), 1).is_empty());
    }

    #[test]
    fn entries_prefer_the_same_level() {
        let mut graph = square();
        graph.nodes.push(node(2.0, 30.0, 0.0));
        let map = RoadMap::compile(&graph, 1);
        let entries = map.entries(Vec3::new(2.0, 0.0, 0.0), Vec3::X, |_, _| false);
        assert_eq!(entries[0].0, 0);
        assert_eq!(map.nearest(Vec3::new(3.0, 29.0, 1.0)), Some(6));
    }
}
