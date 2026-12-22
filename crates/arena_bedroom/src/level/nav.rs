//! Writes the road map of the room: named places and the ways between them.
//!
//! Hand placed nodes carry names so the level code reads like a route description. A grid of nodes
//! covers the open floor; [`NavBuilder::grid`] drops the ones that stand in furniture and links the
//! ones a car can roll between.

use super::route::Route;
use super::world::StaticWorld;
use bevy::prelude::*;
use core_sim::nav::{LinkKind, NavGraph, NavLink, NavNode, NavZone, NodeId};
use std::collections::{BTreeMap, BTreeSet};

/// Width of a lane a big rig can use, with room to spare.
pub const WIDE: f32 = 10.0;
/// A way for buggies, muscle cars and the forklift: narrow and as steep as 30 degrees.
pub const NARROW: f32 = 4.65;
/// How close counts as arrived, unless a node asks for more.
pub const ARRIVED: f32 = 4.5;
/// Slope above which a way counts as a ramp, in units up per unit along.
const RAMP_GRADE: f32 = 0.15;
/// Room kept free around a floor node, about a big rig's half width plus a margin.
pub const CLEARANCE: f32 = 3.6;
/// Difference in height that makes one spot on the floor better than the other.
const CLOTH: f32 = 0.3;

/// How the nodes along a road are linked.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub zone: NavZone,
    pub width: f32,
    /// Only in the direction of the route.
    pub one_way: bool,
}

impl Way {
    pub fn both(zone: NavZone, width: f32) -> Self {
        Self {
            zone,
            width,
            one_way: false,
        }
    }

    pub fn single(zone: NavZone, width: f32) -> Self {
        Self {
            zone,
            width,
            one_way: true,
        }
    }
}

/// A link by the names of its ends, so that the areas may be built in any order.
struct Pending {
    from: String,
    to: String,
    /// `None` = rolling, drive or ramp by the slope.
    kind: Option<LinkKind>,
    width: f32,
}

#[derive(Default)]
pub struct NavBuilder {
    nodes: Vec<NavNode>,
    links: Vec<NavLink>,
    pending: Vec<Pending>,
    names: BTreeMap<String, NodeId>,
    /// Mistakes in the level data, reported by the tests.
    pub problems: Vec<String>,
}

impl NavBuilder {
    /// A place. Vantage and cover are worked out later from the finished room.
    pub fn node(&mut self, name: &str, position: Vec3, zone: NavZone) {
        self.spot(name, position, zone, ARRIVED);
    }

    pub fn spot(&mut self, name: &str, position: Vec3, zone: NavZone, radius: f32) {
        let id = self.nodes.len() as NodeId;
        if self.names.insert(name.to_owned(), id).is_some() {
            self.problems.push(format!("node {name} exists twice"));
        }
        self.nodes.push(NavNode {
            position,
            radius,
            zone,
            vantage: 0.0,
            cover: 0.0,
        });
    }

    fn id(&mut self, name: &str) -> Option<NodeId> {
        let found = self.names.get(name).copied();
        if found.is_none() {
            self.problems.push(format!("no node called {name}"));
        }
        found
    }

    pub fn position(&self, name: &str) -> Option<Vec3> {
        self.names
            .get(name)
            .map(|id| self.nodes[*id as usize].position)
    }

    /// The name of a node, for messages.
    pub fn name(&self, id: NodeId) -> String {
        self.names
            .iter()
            .find(|(_, n)| **n == id)
            .map_or_else(|| id.to_string(), |(name, _)| name.clone())
    }

    fn one_way(&mut self, a: &str, b: &str, kind: Option<LinkKind>, width: f32) {
        self.pending.push(Pending {
            from: a.to_owned(),
            to: b.to_owned(),
            kind,
            width,
        });
    }

    /// Turns the links noted so far into links between nodes.
    pub fn connect(&mut self) {
        for p in std::mem::take(&mut self.pending) {
            let (Some(from), Some(to)) = (self.id(&p.from), self.id(&p.to)) else {
                continue;
            };
            if self.links.iter().any(|l| l.from == from && l.to == to) {
                self.problems
                    .push(format!("link {} to {} exists twice", p.from, p.to));
                continue;
            }
            let kind = p.kind.unwrap_or_else(|| self.rolling(from, to));
            self.links.push(NavLink {
                from,
                to,
                kind,
                width: p.width,
            });
        }
    }

    /// Drive or ramp, by the slope between the two places.
    fn rolling(&self, a: NodeId, b: NodeId) -> LinkKind {
        let way = self.nodes[b as usize].position - self.nodes[a as usize].position;
        if way.y.abs() / way.with_y(0.0).length().max(0.1) > RAMP_GRADE {
            LinkKind::Ramp
        } else {
            LinkKind::Drive
        }
    }

    /// A way to roll along in both directions.
    pub fn drive(&mut self, a: &str, b: &str, width: f32) {
        self.one_way(a, b, None, width);
        self.one_way(b, a, None, width);
    }

    /// A way to roll along in one direction only.
    pub fn drive_one_way(&mut self, a: &str, b: &str, width: f32) {
        self.one_way(a, b, None, width);
    }

    /// Consecutive nodes joined in both directions.
    pub fn chain(&mut self, width: f32, names: &[&str]) {
        for pair in names.windows(2) {
            self.drive(pair[0], pair[1], width);
        }
    }

    /// Take off at `a` with `min_speed` to land at `b`.
    pub fn jump(&mut self, a: &str, b: &str, min_speed: f32, width: f32) {
        self.one_way(a, b, Some(LinkKind::Jump { min_speed }), width);
    }

    pub fn fall(&mut self, a: &str, b: &str, width: f32) {
        self.one_way(a, b, Some(LinkKind::Drop), width);
    }

    pub fn boost(&mut self, a: &str, b: &str, width: f32) {
        self.one_way(a, b, Some(LinkKind::Boost), width);
    }

    /// Nodes `{prefix}0`, `{prefix}1`, ... along a road, linked in order, with one at each of
    /// `marks`. Returns how many there are.
    pub fn along(&mut self, route: &Route, prefix: &str, way: Way, marks: &[f32]) -> usize {
        let stops = route.waypoints(30.0, 1.3, marks);
        for (i, s) in stops.iter().enumerate() {
            let at = route.at(*s).pos;
            self.spot(&format!("{prefix}{i}"), at, way.zone, 3.6);
        }
        for i in 1..stops.len() {
            let (a, b) = (format!("{prefix}{}", i - 1), format!("{prefix}{i}"));
            if way.one_way {
                self.drive_one_way(&a, &b, way.width);
            } else {
                self.drive(&a, &b, way.width);
            }
        }
        stops.len()
    }

    /// The node of a road closest to a point: `{prefix}` followed by a number.
    pub fn closest(&mut self, prefix: &str, to: Vec3) -> String {
        let found = self
            .names
            .iter()
            .filter(|(name, _)| {
                name.strip_prefix(prefix)
                    .is_some_and(|rest| rest.parse::<u16>().is_ok())
            })
            .map(|(name, id)| (self.nodes[*id as usize].position.distance(to), name))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name.clone());
        found.unwrap_or_else(|| {
            self.problems.push(format!("no road called {prefix}"));
            String::new()
        })
    }

    /// Links whose straight way runs over a booster pad between two points become boost links.
    pub fn boosted(&mut self, prefix: &str, pad: Vec3) {
        let of_road: Vec<NodeId> = self
            .names
            .iter()
            .filter(|(n, _)| n.starts_with(prefix))
            .map(|(_, id)| *id)
            .collect();
        for link in &mut self.links {
            if !of_road.contains(&link.from) || !of_road.contains(&link.to) {
                continue;
            }
            let a = self.nodes[link.from as usize].position;
            let b = self.nodes[link.to as usize].position;
            let along = (b - a).normalize_or(Vec3::X);
            let t = (pad - a).dot(along);
            let off = (pad - a - along * t).length();
            if t > 0.0 && t <= a.distance(b) && off < 5.0 {
                link.kind = LinkKind::Boost;
            }
        }
    }

    /// Puts every hand placed node exactly on the ground, searching as far as `reach` says.
    pub fn settle(&mut self, world: &StaticWorld, reach: impl Fn(Vec3) -> f32) {
        for (name, id) in &self.names {
            let node = &mut self.nodes[*id as usize];
            let p = node.position;
            match world.settled(p, reach(p)) {
                Some(on_ground) => node.position = on_ground,
                None => self
                    .problems
                    .push(format!("node {name} at {p} hangs in the air")),
            }
        }
    }

    /// Nodes on a regular grid over one level of the room, named `{prefix}_{ix}_{iz}`. Only spots
    /// where the ground is within `tolerance` of `level` and nothing stands are kept; neighbours a
    /// car can roll between are linked.
    ///
    /// A spot moves over a little if something stands there, if an edge runs below the wheels, or to
    /// get off a cloth that lies on the floor.
    pub fn grid(&mut self, world: &StaticWorld, spec: &Grid, zone: impl Fn(Vec3) -> NavZone) {
        let columns = ((spec.max.x - spec.min.x) / spec.step).round() as i32;
        let rows = ((spec.max.y - spec.min.y) / spec.step).round() as i32;
        let mut made: BTreeMap<(i32, i32), Vec3> = BTreeMap::new();
        for ix in 0..=columns {
            for iz in 0..=rows {
                let home = Vec2::new(
                    spec.min.x + ix as f32 * spec.step,
                    spec.min.y + iz as f32 * spec.step,
                );
                let nudge = spec.step * 0.22;
                let tries = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
                let free = tries.iter().filter_map(|(dx, dz)| {
                    let (x, z) = (home.x + *dx as f32 * nudge, home.y + *dz as f32 * nudge);
                    let (y, _) = world.ground(x, z, spec.level + spec.tolerance + 1.0)?;
                    let p = Vec3::new(x, y, z);
                    let good = (y - spec.level).abs() <= spec.tolerance
                        && !world.blocked(p, CLEARANCE + 1.0);
                    good.then_some(p)
                });
                // Of equally good spots this takes the first one.
                let best = free.min_by_key(|p| {
                    let cloth = (p.y / CLOTH).round() as i32;
                    (!world.even(*p, CLEARANCE), cloth)
                });
                if let Some(p) = best {
                    self.node(&format!("{}_{ix}_{iz}", spec.prefix), p, zone(p));
                    made.insert((ix, iz), p);
                }
            }
        }
        for (&(ix, iz), &a) in &made {
            for (dx, dz) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                let Some(&b) = made.get(&(ix + dx, iz + dz)) else {
                    continue;
                };
                if world.clear_line(a, b, CLEARANCE) {
                    let (na, nb) = (
                        format!("{}_{ix}_{iz}", spec.prefix),
                        format!("{}_{}_{}", spec.prefix, ix + dx, iz + dz),
                    );
                    self.drive(&na, &nb, WIDE);
                }
            }
        }
    }

    /// Takes back the nodes of a grid that no way leads to from any hand placed node: a spot on a
    /// crumpled scarf, a pocket between boxes, also one with several nodes that only know each other. For
    /// the time before [`Self::connect`], while links go by name.
    pub fn forget_lonely(&mut self, prefix: &str) {
        let wanted = format!("{prefix}_");
        let mut known: BTreeSet<&str> = self
            .names
            .keys()
            .map(String::as_str)
            .filter(|name| !name.starts_with(&wanted))
            .collect();
        loop {
            let before = known.len();
            for p in &self.pending {
                if known.contains(p.from.as_str()) || known.contains(p.to.as_str()) {
                    known.extend([p.from.as_str(), p.to.as_str()]);
                }
            }
            if known.len() == before {
                break;
            }
        }
        let lonely: BTreeSet<String> = self
            .names
            .keys()
            .filter(|name| !known.contains(name.as_str()))
            .cloned()
            .collect();
        self.pending
            .retain(|p| !lonely.contains(&p.from) && !lonely.contains(&p.to));
        for name in lonely {
            let Some(gone) = self.names.remove(&name) else {
                continue;
            };
            self.nodes.remove(gone as usize);
            for id in self.names.values_mut().filter(|id| **id > gone) {
                *id -= 1;
            }
        }
    }

    /// Joins a hand placed node to the nodes of a grid within `radius` that a car can roll to in a
    /// straight line, at most the four nearest. Reports it if there is none.
    pub fn attach(&mut self, world: &StaticWorld, name: &str, prefix: &str, radius: f32) {
        let Some(from) = self.position(name) else {
            self.problems.push(format!("attach: no node {name}"));
            return;
        };
        let wanted = format!("{prefix}_");
        let mut near: Vec<(f32, String)> = self
            .names
            .iter()
            .filter(|(n, _)| n.starts_with(&wanted) && n.as_str() != name)
            .filter_map(|(n, id)| {
                let p = self.nodes[*id as usize].position;
                let d = p.distance(from);
                (d <= radius && world.clear_line(from, p, 2.6)).then(|| (d, n.clone()))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(4);
        if near.is_empty() {
            self.problems
                .push(format!("{name} reaches no {prefix} node within {radius}"));
        }
        for (_, other) in near {
            self.drive(name, &other, WIDE);
        }
    }

    /// Sets how much each place overlooks, how well it hides and how much free ground lies around
    /// it, from the finished room.
    pub fn analyse(&mut self, world: &StaticWorld) {
        for node in &mut self.nodes {
            let eye = node.position + Vec3::Y * 3.0;
            let (mut blocked, mut open_far) = (0.0, 0.0);
            for i in 0..12 {
                let angle = i as f32 / 12.0 * std::f32::consts::TAU;
                let level = Vec3::new(angle.cos(), 0.0, angle.sin());
                if world.cast(eye, level, 16.0).is_some() {
                    blocked += 1.0 / 12.0;
                }
                // Looking slightly down: over an edge there is a lot to see and to shoot at.
                let down = level - Vec3::Y * 0.3;
                if world.cast(eye, down, 90.0).is_none() {
                    open_far += 1.0 / 12.0;
                }
            }
            node.cover = (blocked as f32).clamp(0.0, 1.0);
            let height = ((node.position.y - 6.0) / 100.0).clamp(0.0, 1.0);
            node.vantage = (0.5 * height + 0.7 * open_far as f32).clamp(0.0, 1.0);
            node.radius = free_radius(world, node.position).max(node.radius);
        }
    }

    /// The nodes that cannot be reached from the first one, or cannot get back to it.
    pub fn cut_off(&self) -> Vec<String> {
        let reach = |forward: bool| {
            let mut seen = vec![false; self.nodes.len()];
            let mut open = vec![0usize];
            if let Some(first) = seen.first_mut() {
                *first = true;
            }
            while let Some(at) = open.pop() {
                for link in &self.links {
                    let (from, to) = if forward {
                        (link.from, link.to)
                    } else {
                        (link.to, link.from)
                    };
                    if from as usize == at && !seen[to as usize] {
                        seen[to as usize] = true;
                        open.push(to as usize);
                    }
                }
            }
            seen
        };
        let (out, back) = (reach(true), reach(false));
        (0..self.nodes.len())
            .filter(|i| !out[*i] || !back[*i])
            .map(|i| self.name(i as NodeId))
            .collect()
    }

    pub fn finish(self) -> (NavGraph, Vec<String>, Vec<String>) {
        let mut names = vec![String::new(); self.nodes.len()];
        for (name, id) in &self.names {
            names[*id as usize].clone_from(name);
        }
        (
            NavGraph {
                nodes: self.nodes,
                links: self.links,
            },
            names,
            self.problems,
        )
    }
}

/// Largest free radius worth knowing about.
const MAX_FREE: f32 = 20.0;

/// How far a car may stray from a place in any direction before it meets a wall or an edge.
fn free_radius(world: &StaticWorld, at: Vec3) -> f32 {
    let mut free = 0.0;
    let mut r = 3.0;
    while r <= MAX_FREE {
        let level_all_round = (0..16).all(|i| {
            let angle = i as f32 / 16.0 * std::f32::consts::TAU;
            let p = at + Vec3::new(angle.cos(), 0.0, angle.sin()) * r;
            world
                .ground(p.x, p.z, at.y + 3.0)
                .is_some_and(|(y, _)| (y - at.y).abs() < 0.6 + 0.35 * r)
        });
        if !level_all_round || world.blocked(at, r) {
            break;
        }
        free = r;
        r += 1.5;
    }
    free
}

/// A regular grid of nodes over a rectangle of the room.
#[derive(Clone, Debug)]
pub struct Grid {
    pub prefix: &'static str,
    pub min: Vec2,
    pub max: Vec2,
    pub step: f32,
    /// Height of the ground the nodes stand on.
    pub level: f32,
    /// How far from `level` the ground may be (hills, bumps).
    pub tolerance: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two spots between a scarf and a basket know each other and nobody else.
    #[test]
    fn pockets_of_a_grid_are_forgotten() {
        let mut nav = NavBuilder::default();
        let names = ["f_5_5", "f_0_0", "home", "f_9_9", "f_1_0", "f_5_6"];
        for (i, name) in names.into_iter().enumerate() {
            nav.node(name, Vec3::X * 10.0 * i as f32, NavZone::Floor);
        }
        nav.drive("home", "f_0_0", WIDE);
        nav.drive("f_0_0", "f_1_0", WIDE);
        nav.drive("f_5_5", "f_5_6", WIDE);
        nav.forget_lonely("f");
        let left: Vec<&String> = nav.names.keys().collect();
        assert_eq!(left, ["f_0_0", "f_1_0", "home"]);
        assert_eq!(nav.nodes.len(), 3);
        // Whoever stays keeps the place, although the numbers have moved up.
        assert_eq!(nav.position("f_1_0"), Some(Vec3::X * 40.0));
        assert_eq!(nav.position("home"), Some(Vec3::X * 20.0));
        nav.connect();
        assert_eq!(nav.problems, Vec::<String>::new());
        assert_eq!(nav.links.len(), 4);
    }
}
