//! Finding ways: A* to one place, or a flood that tells how long it takes to get everywhere.

use super::{Mobility, RoadMap};
use bevy::prelude::*;
use core_sim::prelude::*;
use smallvec::SmallVec;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Marks "no road" in [`Reach::via`].
const NONE: u32 = u32::MAX;
/// Seconds a road costs extra while a bot remembers failing on it.
const FAILURE: f32 = 13.0;

/// How one bot sees the map at the moment.
#[derive(Clone, Debug)]
pub struct Taste {
    pub mobility: Mobility,
    /// Seconds for every road, infinite where this car cannot go, and the state of the map they
    /// were worked out for.
    seconds: Vec<f32>,
    learned: Option<(u32, usize)>,
    /// Factor on the time of roads by zone: makes bots of the same class take different ways.
    pub whims: [f32; ZONES],
    /// Dislike of jumps and long drops, in extra seconds.
    pub fear: f32,
    /// Roads that went wrong lately, and until when that is remembered.
    pub failures: SmallVec<[(u32, f32); 6]>,
    /// Extra seconds per node: enemies, mines. Empty when all is quiet.
    pub danger: Vec<f32>,
}

/// Number of [`NavZone`]s.
pub const ZONES: usize = 10;

pub fn zone_index(zone: NavZone) -> usize {
    match zone {
        NavZone::Floor => 0,
        NavZone::Rug => 1,
        NavZone::UnderBed => 2,
        NavZone::Closet => 3,
        NavZone::Drawers => 4,
        NavZone::DresserTop => 5,
        NavZone::BedTop => 6,
        NavZone::Track => 7,
        NavZone::Desk => 8,
        NavZone::Bookshelf => 9,
    }
}

impl Taste {
    pub fn plain(mobility: Mobility) -> Self {
        Self {
            mobility,
            seconds: Vec::new(),
            learned: None,
            whims: [1.0; ZONES],
            fear: 0.0,
            failures: SmallVec::new(),
            danger: Vec::new(),
        }
    }

    /// The car drives differently from now on: every road is worked out again.
    pub fn refit(&mut self, mobility: Mobility) {
        self.mobility = mobility;
        self.learned = None;
    }

    /// Works out what every road costs this car, if that has not been done for this map yet.
    pub fn learn(&mut self, map: &RoadMap) {
        let state = (map.edition, map.surveyed());
        if self.learned == Some(state) {
            return;
        }
        // While the survey is still looking at the roads, one update now and then is enough.
        if let Some((edition, seen)) = self.learned
            && edition == map.edition
            && state.1 < map.roads.len()
            && state.1 < seen + 400
        {
            return;
        }
        self.learned = Some(state);
        let mobility = self.mobility;
        self.seconds.clear();
        self.seconds.extend(
            map.roads
                .iter()
                .map(|road| mobility.seconds(road).unwrap_or(f32::INFINITY)),
        );
    }

    /// Remembers that a road did not work out. After a while it gets another chance.
    pub fn blame(&mut self, road: u32, until: f32) {
        self.failures.retain(|f| f.0 != road);
        if self.failures.len() >= 6 {
            self.failures.remove(0);
        }
        self.failures.push((road, until));
    }

    /// Seconds for one road as this bot counts them.
    pub fn price(&self, map: &RoadMap, index: usize, now: f32) -> Option<f32> {
        let road = &map.roads[index];
        let mut seconds = match self.seconds.get(index) {
            Some(known) if known.is_finite() => *known,
            Some(_) => return None,
            None => self.mobility.seconds(road)?,
        };
        seconds *= self.whims[zone_index(map.node(road.to).zone)];
        if matches!(road.kind, LinkKind::Jump { .. }) {
            seconds += self.fear;
        } else if road.kind == LinkKind::Drop && road.rise < -30.0 {
            seconds += self.fear * 0.5;
        }
        if let Some(danger) = self.danger.get(road.to as usize) {
            seconds += danger;
        }
        for &(bad, until) in &self.failures {
            if bad as usize == index && until > now {
                seconds += FAILURE;
            }
        }
        Some(seconds)
    }
}

/// Result of a search: the time to every node that was reached and the road that leads there.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    seconds: Vec<f32>,
    via: Vec<u32>,
}

impl Reach {
    /// Seconds to a node, infinite if there is no way.
    pub fn seconds(&self, node: NodeId) -> f32 {
        self.seconds
            .get(node as usize)
            .copied()
            .unwrap_or(f32::INFINITY)
    }

    /// The roads to a node, in driving order. Nothing if it cannot be reached.
    pub fn roads_to(&self, map: &RoadMap, node: NodeId) -> Option<Vec<u32>> {
        if !self.seconds(node).is_finite() {
            return None;
        }
        let mut roads = Vec::new();
        let mut at = node;
        while let Some(&via) = self.via.get(at as usize)
            && via != NONE
        {
            roads.push(via);
            at = map.roads[via as usize].from;
            if roads.len() > map.nodes.len() {
                return None;
            }
        }
        roads.reverse();
        Some(roads)
    }
}

struct Open {
    /// Seconds so far plus the least it can still take.
    total: f32,
    node: NodeId,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    /// The heap gives the largest first, so the cheapest has to be the largest. Ties go by node
    /// number to keep matches repeatable.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .total
            .total_cmp(&self.total)
            .then(other.node.cmp(&self.node))
    }
}

/// How long it takes to get everywhere, from one or more starting nodes with a head start each.
pub fn reach(map: &RoadMap, starts: &[(NodeId, f32)], taste: &Taste, now: f32) -> Reach {
    search(map, starts, None, taste, now)
}

/// The quickest roads to one node.
pub fn route_to(
    map: &RoadMap,
    starts: &[(NodeId, f32)],
    goal: NodeId,
    taste: &Taste,
    now: f32,
) -> Option<Vec<u32>> {
    search(map, starts, Some(goal), taste, now).roads_to(map, goal)
}

fn search(
    map: &RoadMap,
    starts: &[(NodeId, f32)],
    goal: Option<NodeId>,
    taste: &Taste,
    now: f32,
) -> Reach {
    let count = map.nodes.len();
    let mut result = Reach {
        seconds: vec![f32::INFINITY; count],
        via: vec![NONE; count],
    };
    // Boosters are the fastest thing in the room and whims can make a road cheaper; the estimate
    // must never be more than the truth.
    let quickest = taste.mobility.top_speed.max(65.0) * 1.35;
    let target = goal.map(|g| map.node(g).position);
    let guess =
        |node: NodeId| target.map_or(0.0, |t| map.node(node).position.distance(t) / quickest);
    let mut open = BinaryHeap::new();
    for &(node, head_start) in starts {
        if (node as usize) < count && head_start < result.seconds[node as usize] {
            result.seconds[node as usize] = head_start;
            open.push(Open {
                total: head_start + guess(node),
                node,
            });
        }
    }
    while let Some(Open { total, node }) = open.pop() {
        let so_far = result.seconds[node as usize];
        if total > so_far + guess(node) + 1e-4 {
            continue;
        }
        if Some(node) == goal {
            break;
        }
        for road in map.leaving(node) {
            let Some(price) = taste.price(map, road, now) else {
                continue;
            };
            let to = map.roads[road].to;
            let seconds = so_far + price;
            if seconds + 1e-5 < result.seconds[to as usize] {
                result.seconds[to as usize] = seconds;
                result.via[to as usize] = road as u32;
                open.push(Open {
                    total: seconds + guess(to),
                    node: to,
                });
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::super::tests::{link, node, square};
    use super::*;

    fn taste(shell: Shell) -> Taste {
        let build = Loadout::stock(shell);
        Taste::plain(Mobility::of(
            shell,
            build.drivetrain,
            &VehicleStats::from_loadout(&build),
        ))
    }

    fn way(map: &RoadMap, roads: &[u32]) -> Vec<NodeId> {
        roads.iter().map(|r| map.roads[*r as usize].to).collect()
    }

    #[test]
    fn light_cars_jump_and_tanks_drive_around() {
        let map = RoadMap::compile(&square(), 1);
        let buggy = route_to(&map, &[(5, 0.0)], 2, &taste(Shell::Zipline), 0.0).unwrap();
        assert_eq!(way(&map, &buggy), vec![0, 1, 2]);
        let tank = route_to(&map, &[(5, 0.0)], 2, &taste(Shell::Bulwark), 0.0).unwrap();
        assert_eq!(way(&map, &tank), vec![0, 3, 4, 2]);
    }

    #[test]
    fn failures_and_danger_change_the_way() {
        let map = RoadMap::compile(&square(), 1);
        let mut buggy = taste(Shell::Zipline);
        let jump = map.roads.iter().position(|r| r.is_special()).unwrap() as u32;
        buggy.blame(jump, 10.0);
        let detour = route_to(&map, &[(5, 0.0)], 2, &buggy, 0.0).unwrap();
        assert_eq!(way(&map, &detour), vec![0, 3, 4, 2]);
        // Forgotten later on.
        let again = route_to(&map, &[(5, 0.0)], 2, &buggy, 11.0).unwrap();
        assert_eq!(way(&map, &again), vec![0, 1, 2]);

        buggy.failures.clear();
        buggy.danger = vec![0.0, 30.0, 0.0, 0.0, 0.0, 0.0];
        let careful = route_to(&map, &[(5, 0.0)], 2, &buggy, 0.0).unwrap();
        assert_eq!(way(&map, &careful), vec![0, 3, 4, 2]);
    }

    #[test]
    fn unreachable_places_are_reported() {
        let mut graph = square();
        graph.nodes.push(node(500.0, 0.0, 0.0));
        let map = RoadMap::compile(&graph, 1);
        let taste = taste(Shell::Zipline);
        assert!(route_to(&map, &[(5, 0.0)], 6, &taste, 0.0).is_none());
        assert!(
            reach(&map, &[(5, 0.0)], &taste, 0.0)
                .seconds(6)
                .is_infinite()
        );
        assert_eq!(
            route_to(&map, &[(5, 0.0)], 5, &taste, 0.0),
            Some(Vec::new())
        );
    }

    /// Both searches must agree on a big random map, or the estimate of A* is too high.
    #[test]
    fn the_estimate_never_hides_the_best_way() {
        let mut rng = SimRng::seeded(5);
        let mut graph = NavGraph::default();
        for _ in 0..300 {
            graph.nodes.push(node(
                rng.range(-240.0, 240.0),
                rng.range(0.0, 80.0),
                rng.range(-210.0, 210.0),
            ));
        }
        for a in 0..300_u16 {
            for b in 0..300_u16 {
                let d = graph.node(a).position.distance(graph.node(b).position);
                if a != b && d < 60.0 && rng.unit() < 0.4 {
                    let kind = match rng.index(6) {
                        0 => LinkKind::Boost,
                        1 => LinkKind::Drop,
                        2 => LinkKind::Jump { min_speed: 35.0 },
                        _ => LinkKind::Drive,
                    };
                    graph.links.push(link(a, b, kind, 14.0));
                }
            }
        }
        let map = RoadMap::compile(&graph, 1);
        let taste = taste(Shell::Dustmite);
        let all = reach(&map, &[(0, 0.0)], &taste, 0.0);
        let cost = |roads: &[u32]| {
            roads
                .iter()
                .map(|r| taste.price(&map, *r as usize, 0.0).unwrap())
                .sum::<f32>()
        };
        for goal in 1..300_u16 {
            match route_to(&map, &[(0, 0.0)], goal, &taste, 0.0) {
                Some(roads) => {
                    assert!((cost(&roads) - all.seconds(goal)).abs() < 0.01, "to {goal}");
                }
                None => assert!(all.seconds(goal).is_infinite()),
            }
        }
    }
}
