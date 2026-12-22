//! A whole belt: links hung on the line around the wheels.

use super::link::{BeltSpec, LinkMeshes, link};
use super::path::{BeltPath, Support};
use crate::mesh::MeshData;
use crate::wheels::BELT_PHASES;
use crate::wheels::store::{LEVELS, Shape, shape_with_levels};
use bevy::prelude::*;
use rayon::prelude::*;
use std::f32::consts::TAU;

/// A belt laid around its wheels, with a whole number of links.
pub struct Belt {
    spec: BeltSpec,
    path: BeltPath,
    /// Where the pins are when the belt has not moved.
    start: f32,
    pub links: u32,
    /// Real length of a link.
    pub pitch: f32,
}

/// The wheel that drives a belt.
#[derive(Clone, Copy, Debug)]
pub struct Sprocket {
    /// Its place in the list of supports.
    pub index: usize,
    pub teeth: u32,
}

impl Belt {
    /// `supports` in the order the belt meets them, their radii measured to the pins. The sprocket
    /// gets the radius on which its teeth fit the links.
    pub fn new(spec: BeltSpec, supports: &[Support], sprocket: Sprocket) -> Self {
        let mut supports = supports.to_vec();
        let mut pitch = spec.pitch;
        let mut links = 0;
        let mut path = BeltPath::around(&supports);
        // The length depends on the sprocket and the sprocket on the length of a link. The change
        // gets ten times smaller with every round.
        for round in 0..6 {
            supports[sprocket.index].radius = sprocket.teeth as f32 * pitch / TAU;
            path = BeltPath::around(&supports);
            if round == 0 {
                links = (path.length() / spec.pitch).round().max(6.0) as u32;
            }
            pitch = path.length() / links as f32;
        }
        let radius = sprocket.teeth as f32 * pitch / TAU;
        let start = path.in_step_with(sprocket.index, radius, TAU / sprocket.teeth as f32);
        Self {
            spec,
            path,
            start,
            links,
            pitch,
        }
    }

    /// Radius on which the pins go around the sprocket.
    pub fn sprocket_radius(&self, teeth: u32) -> f32 {
        teeth as f32 * self.pitch / TAU
    }

    /// Pin positions with the belt moved on by a share of a link.
    fn pins(&self, phase: f32) -> Vec<Vec2> {
        (0..self.links)
            .map(|i| self.path.at(self.start + (i as f32 + phase) * self.pitch))
            .collect()
    }

    /// The belt as (steel, rubber).
    fn mesh(&self, level: usize, phase: f32) -> (MeshData, MeshData) {
        let LinkMeshes {
            steel,
            rubber,
            joint,
        } = link(&self.spec, self.pitch, level);
        let pins = self.pins(phase);
        let n = pins.len();
        let mut out = (MeshData::default(), MeshData::default());
        for i in 0..n {
            let (here, next, after) = (pins[i], pins[(i + 1) % n], pins[(i + 2) % n]);
            let along = next - here;
            let at = place((here + next) * 0.5, along);
            out.0.append(&steel, at);
            out.1.append(&rubber, at);
            if !joint.positions.is_empty() {
                // Joints are drawn half a link ahead of the middle, on the pin itself.
                let turned = place(
                    next,
                    along.normalize_or_zero() + (after - next).normalize_or_zero(),
                );
                let back = Transform::from_xyz(0.0, 0.0, -self.pitch * 0.5);
                out.0.append(&joint, turned * back);
            }
        }
        out
    }

    /// The shapes of the belt: steel and rubber, [`BELT_PHASES`] of each. `key` names everything this
    /// belt depends on.
    pub fn shapes(&self, key: &str) -> [Vec<Shape>; 2] {
        let both: Vec<[Shape; 2]> = (0..BELT_PHASES)
            .into_par_iter()
            .map(|k| {
                let phase = k as f32 / BELT_PHASES as f32;
                let mut levels: Option<[Vec<MeshData>; 2]> = None;
                [0, 1].map(|pick| {
                    let name = ["steel", "rubber"][pick];
                    shape_with_levels(format!("belt_{name}:{k}:{key}"), || {
                        let made = levels.get_or_insert_with(|| {
                            let (steel, rubber) =
                                (0..LEVELS).map(|level| self.mesh(level, phase)).unzip();
                            [steel, rubber]
                        });
                        std::mem::take(&mut made[pick])
                    })
                })
            })
            .collect();
        let mut out = [Vec::new(), Vec::new()];
        for [steel, rubber] in both {
            out[0].push(steel);
            out[1].push(rubber);
        }
        out
    }

    /// Lowest and highest point, and the furthest to the front and the rear, of the finest level.
    #[cfg(test)]
    pub fn reach(&self) -> (Vec3, Vec3) {
        let (steel, rubber) = self.mesh(0, 0.0);
        let (a, b) = (steel.bounds(), rubber.bounds());
        let ((lo, hi), (l, h)) = (a.unwrap_or_default(), b.unwrap_or_default());
        (lo.min(l), hi.max(h))
    }
}

/// Puts something drawn along `+Z` with its inside up onto the belt line. `at` and `along` are in side
/// view: `x` towards the rear, `y` up.
fn place(at: Vec2, along: Vec2) -> Transform {
    Transform::from_xyz(0.0, at.y, at.x)
        .with_rotation(Quat::from_rotation_x(-along.y.atan2(along.x)))
}
