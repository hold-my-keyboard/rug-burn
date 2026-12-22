//! The road map of an arena: places and the ways between them. Written by the arena crate, read by
//! the bots.

use crate::shells::VehicleClass;
use bevy::prelude::*;

/// Index into [`NavGraph::nodes`].
pub type NodeId = u16;

#[derive(Clone, Debug, Default)]
pub struct NavGraph {
    pub nodes: Vec<NavNode>,
    pub links: Vec<NavLink>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavNode {
    pub position: Vec3,
    /// Close enough counts as arrived.
    pub radius: f32,
    pub zone: NavZone,
    /// How much this place overlooks, 0..1. Tanks like high numbers.
    pub vantage: f32,
    /// How well it hides, 0..1. Hurt bots like high numbers.
    pub cover: f32,
}

/// Part of the room a node belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NavZone {
    #[default]
    Floor,
    Rug,
    UnderBed,
    Closet,
    Drawers,
    DresserTop,
    BedTop,
    Track,
    Desk,
    Bookshelf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavLink {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: LinkKind,
    /// Width of the way in units; wider vehicles stay off.
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinkKind {
    /// Drive there. Works in both directions if both links exist.
    Drive,
    /// Drive up something steep. Heavy and weak vehicles slow down.
    Ramp,
    /// Take off at `from` with at least this speed to land at `to`.
    Jump { min_speed: f32 },
    /// Fall off an edge.
    Drop,
    /// A booster pad does the work.
    Boost,
}

impl NavLink {
    /// Whether a class can use this way at all.
    pub fn passable(&self, class: VehicleClass, vehicle_width: f32) -> bool {
        if vehicle_width + 1.0 > self.width {
            return false;
        }
        match self.kind {
            LinkKind::Jump { min_speed } => match class {
                VehicleClass::Tank => false,
                VehicleClass::BigRig => min_speed < 60.0,
                VehicleClass::Crawler | VehicleClass::Loader => min_speed < 68.0,
                VehicleClass::Buggy | VehicleClass::Muscle => true,
            },
            _ => true,
        }
    }
}

impl NavGraph {
    pub fn node(&self, id: NodeId) -> &NavNode {
        &self.nodes[id as usize]
    }

    /// The node closest to a point, counting height differences double.
    pub fn nearest(&self, point: Vec3) -> Option<NodeId> {
        let cost = |n: &NavNode| {
            let d = n.position - point;
            Vec3::new(d.x, d.y * 2.0, d.z).length_squared()
        };
        self.nodes
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| cost(a).total_cmp(&cost(b)))
            .map(|(i, _)| i as NodeId)
    }

    pub fn links_from(&self, id: NodeId) -> impl Iterator<Item = &NavLink> {
        self.links.iter().filter(move |l| l.from == id)
    }
}
