//! Goals that are about a place: a vantage point, a hiding place, a bottleneck, somewhere new.

use super::options::Goal;
use super::situation::{Situation, wall_between};
use crate::field::Passage;
use crate::guns;
use crate::roads::zone_index;
use crate::utility::{Curve, Score};
use avian3d::prelude::SpatialQuery;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;

/// Nearer than this a target is no work for a gun with reach, but trouble.
const TOO_NEAR: f32 = 30.0;
/// Of the places that look good on paper, this many are looked at closely, by this many views.
const VISITED: usize = 4;
const VIEWS: usize = 8;
/// Height of a gun, and of what it shoots at, above the ground.
const GUN: f32 = 4.0;
const PREY: f32 = 1.5;
/// Points a place to hide gets for being the one the bot is already on the way to, so that it does
/// not turn round halfway.
const ON_THE_WAY: f32 = 25.0;

/// A place a few seconds away that is far from a threat.
pub fn away_from(s: &Situation, threat: Vec3) -> Option<NodeId> {
    let map = s.world.map;
    (0..map.nodes.len() as NodeId)
        .filter_map(|id| {
            let seconds = s.reach.seconds(id);
            if !(0.4..6.0).contains(&seconds) {
                return None;
            }
            let place = map.node(id);
            let far = place.position.distance(threat).min(140.0);
            Some((id, far * (0.7 + 0.5 * place.cover) - seconds * 9.0))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(id, _)| id)
}

/// Share of the places in range where somebody passed lately that a gun at `from` can see.
fn view_of(space: &SpatialQuery, from: Vec3, passed: &[Vec3], range: std::ops::Range<f32>) -> f32 {
    let eye = from + Vec3::Y * GUN;
    let near: Vec<Vec3> = passed
        .iter()
        .filter(|p| range.contains(&p.distance(from)))
        .copied()
        .collect();
    let looks = near.len().min(VIEWS);
    if looks == 0 {
        return 0.0;
    }
    // Spread over the whole time that is remembered.
    let seen = (0..looks)
        .map(|i| near[i * near.len() / looks] + Vec3::Y * PREY)
        .filter(|spot| {
            let Ok((way, distance)) = Dir3::new_and_length(*spot - eye) else {
                return true;
            };
            space
                .cast_ray(eye, way, (distance - 1.0).max(0.0), true, &sight_filter())
                .is_none()
        })
        .count();
    seen as f32 / looks as f32
}

/// Guns with reach like to sit where they can see everything, and where somebody comes by.
pub fn hold(s: &Situation, current: Goal) -> Option<(NodeId, Score)> {
    // Tanks shoot on the way there anyway, so nothing speaks against the better place.
    let tank = s.me.class() == VehicleClass::Tank;
    let liking = match (s.me.class(), s.me.primary) {
        _ if tank => 1.4,
        (_, PrimaryWeapon::RailZapper) => 0.8,
        (VehicleClass::BigRig | VehicleClass::Crawler, PrimaryWeapon::Mortar) => 0.6,
        _ => return None,
    };
    let map = s.world.map;
    let field = s.world.field;
    let range = TOO_NEAR..guns::reach(s.me.primary, s.me.shell).far * 0.8;
    // Where enemies are, and where they came by in the last half minute.
    let mut passed: Vec<Vec3> = s.foes().map(|f| f.contact.position).collect();
    if passed.is_empty() {
        return None;
    }
    let enemy = |p: &&Passage| field.was_enemy(p, s.me);
    passed.extend(field.traffic.iter().filter(enemy).map(|p| p.position));
    let patience = if tank { 20.0 } else { 14.0 };
    let value = |id: NodeId| {
        let place = map.node(id);
        let seconds = s.reach.seconds(id);
        // A long car needs a place it can stand on with all its wheels.
        let fits = place.radius >= s.mobility.length * 0.5;
        if seconds > patience || place.vantage < 0.25 || !fits {
            return 0.0;
        }
        let near = passed
            .iter()
            .filter(|p| range.contains(&p.distance(place.position)))
            .count() as f32;
        // Half of all the traffic in range is as good as it gets.
        let busy = (2.0 * near / passed.len() as f32).min(1.0);
        place.vantage * (1.0 - seconds / (patience + 4.0)) * (0.4 + 0.6 * busy)
    };
    let mut places: Vec<(NodeId, f32)> = (0..map.nodes.len() as NodeId)
        .map(|id| {
            let loyal = if current == Goal::Hold(id) { 1.25 } else { 1.0 };
            (id, value(id) * loyal)
        })
        .filter(|(_, worth)| *worth > 0.0)
        .collect();
    places.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // What the map says about the view is general. Whether these enemies can be seen is what counts.
    let best = places
        .into_iter()
        .take(VISITED)
        .map(|(id, worth)| {
            let view = view_of(s.world.space, map.node(id).position, &passed, range.clone());
            (id, worth * (0.4 + 0.6 * view))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let score = Score::new(1.25)
        .favour(liking * (0.6 + 0.4 * s.character.care))
        .times(best.1)
        .times(1.0 - s.bored);
    Some((best.0, score))
}

pub fn retreat(s: &Situation, current: Goal) -> Option<(NodeId, Score)> {
    if s.me.shielded || s.me.health > 0.55 && !s.motion.overheated {
        return None;
    }
    let pressure = s.pressure();
    if pressure < 0.2 && s.senses.since_hurt > 4.0 {
        return None;
    }
    let threats: Vec<Vec3> = s
        .foes()
        .filter(|f| f.contact.fresh())
        .map(|f| f.contact.position)
        .collect();
    let map = s.world.map;
    let best = (0..map.nodes.len() as NodeId)
        .filter_map(|id| {
            let seconds = s.reach.seconds(id);
            if !(0.5..7.0).contains(&seconds) {
                return None;
            }
            let place = map.node(id);
            let nearest = threats
                .iter()
                .map(|t| t.distance(place.position))
                .fold(150.0, f32::min);
            let loyal = if current == Goal::Retreat(id) {
                ON_THE_WAY
            } else {
                0.0
            };
            Some((
                id,
                place.cover * 60.0 + nearest * 0.5 - seconds * 8.0 + loyal,
            ))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let score = Score::new(1.0)
        .favour(s.character.care * s.skill.caution)
        .when(
            s.me.health,
            Curve::Bent {
                from: 0.5,
                to: 0.1,
                power: 0.8,
            },
        )
        .when(pressure, Curve::Line { from: 0.0, to: 0.9 })
        .when(s.senses.since_hurt, Curve::Line { from: 6.0, to: 1.0 });
    Some((best.0, score))
}

/// Mines and puddles belong where everybody has to pass.
pub fn trap(s: &Situation, current: Goal) -> Option<(NodeId, Score)> {
    let lays = matches!(
        s.me.secondary,
        SecondaryWeapon::CapMines | SecondaryWeapon::GlueDispenser | SecondaryWeapon::OilDispenser
    );
    if !lays || s.item.ammo < 2 || s.pressure() > 0.7 {
        return None;
    }
    let map = s.world.map;
    let already = |at: Vec3| {
        s.world
            .field
            .shots
            .iter()
            .any(|m| m.kind == ProjectileKind::Mine && m.position.distance(at) < 14.0)
            || s.world
                .field
                .puddles
                .iter()
                .any(|p| p.position.distance(at) < 14.0)
    };
    let best = (0..map.nodes.len() as NodeId)
        .filter_map(|id| {
            let seconds = s.reach.seconds(id);
            let chosen = current == Goal::Trap(id);
            // A place that has been chosen stays one until the car has got there. The nearest ones
            // are left out only for a start, or a slow car would shuttle between two of them.
            let nearest = if chosen { 0.0 } else { 0.6 };
            if !(nearest..6.0).contains(&seconds) || already(map.node(id).position) {
                return None;
            }
            // Few but narrow ways through: a bottleneck.
            let (mut ways, mut narrowest) = (0, f32::INFINITY);
            for road in map.leaving(id) {
                ways += 1;
                narrowest = narrowest.min(map.roads[road].width);
            }
            let neck = Curve::Line {
                from: 26.0,
                to: 9.0,
            }
            .at(narrowest);
            let through = if (2..=4).contains(&ways) { 1.0 } else { 0.3 };
            let loyal = if chosen { 1.6 } else { 1.0 };
            Some((id, neck * through * loyal * (1.0 - seconds / 9.0)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let liking = if s.me.class() == VehicleClass::BigRig {
        1.3
    } else {
        0.9
    };
    let score = Score::new(0.6)
        .favour(liking * s.skill.tactical)
        .times(best.1)
        .times(1.0 - s.bored)
        .when(f32::from(s.item.ammo), Curve::Line { from: 0.0, to: 4.0 });
    Some((best.0, score))
}

/// Somewhere this bot has not been for a while, preferably near other people.
pub fn roam(s: &Situation, current: Goal, rng: &mut SimRng) -> Option<(NodeId, Score)> {
    let map = s.world.map;
    if map.nodes.is_empty() {
        return None;
    }
    if let Goal::Roam(node) = current
        && s.reach.seconds(node) > 1.0
        && s.reach.seconds(node).is_finite()
    {
        return Some((node, Score::new(0.2)));
    }
    let foes: Vec<Vec3> = s.foes().map(|f| f.contact.position).collect();
    let mut best: Option<(NodeId, f32)> = None;
    for _ in 0..12 {
        let id = rng.index(map.nodes.len()) as NodeId;
        let seconds = s.reach.seconds(id);
        if !(2.0..20.0).contains(&seconds) {
            continue;
        }
        let place = map.node(id);
        let fresh = (s.since_visit[zone_index(place.zone)] / 60.0).clamp(0.0, 1.0);
        let company = foes
            .iter()
            .map(|f| 1.0 - (f.distance(place.position) / 150.0).min(1.0))
            .fold(0.0, f32::max);
        let worth = 0.3 + fresh + company * 0.8 - seconds * 0.03;
        if best.is_none_or(|(_, top)| worth > top) {
            best = Some((id, worth));
        }
    }
    best.map(|(id, _)| (id, Score::new(0.2)))
}

/// Out of sight for a moment, while the gun cools down or because the last hits hurt.
pub fn cover(s: &Situation, current: Goal) -> Option<(NodeId, Score)> {
    /// Places looked at: the nearest ones.
    const CHECKED: usize = 7;
    let hurt = s.me.health < 0.6 && s.senses.since_hurt < 1.5;
    if !(s.cooling || hurt) || s.me.shielded || s.me.class() == VehicleClass::Tank {
        return None;
    }
    let threat = s
        .foes()
        .filter(|f| f.contact.clear)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
    let eye = threat.car.middle() + Vec3::Y * 1.5;
    let map = s.world.map;
    let mut near: Vec<(NodeId, f32)> = (0..map.nodes.len() as NodeId)
        .map(|id| (id, s.reach.seconds(id)))
        .filter(|(_, seconds)| *seconds < 2.6)
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let (node, seconds) = near.into_iter().take(CHECKED).find(|(id, _)| {
        current == Goal::Cover(*id)
            || wall_between(s.world.space, eye, map.node(*id).position + Vec3::Y * 2.0)
    })?;
    let score = Score::new(1.25)
        .favour(s.skill.tactical * s.character.care.sqrt())
        .when(seconds, Curve::Line { from: 3.4, to: 0.4 })
        .when(
            threat.distance,
            Curve::Line {
                from: 8.0,
                to: 35.0,
            },
        );
    Some((node, score))
}
