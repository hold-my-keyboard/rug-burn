//! The workbench of the garage and everything on it.
//!
//! Bench space: the origin is on the bench top under the middle of the turntable, `+X` is towards
//! the window, `-Z` towards the wall with the pegboard. The camera stands at `+Z`.
//!
//! [`scene`] is the fixed set, merged into one mesh per surface. [`turntable`] and [`core`] are
//! moved by the game. [`portrait`] draws the pictures on the cards.

mod bench;
mod cores;
mod goods;
mod light;
pub mod portrait;
mod props;
pub mod shapes;
mod tools;

pub use bench::{MAT_TOP, NOOK, TABLE_HEIGHT, TABLE_RADIUS, lacquer, turntable};
pub use cores::{CORE_PAD, core};
pub use light::{TO_SUN, WINDOW, WINDOW_OUTSIDE, WindowSpec};
pub use props::{JARS, LAMP_FOOT, LAMP_HEAD, LAMP_TARGET};

use crate::mesh::MeshData;
use crate::piece::{Piece, PiecePart};
use crate::surface::Surface;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// Collects meshes by surface, so a hundred small things become a few dozen draw calls.
#[derive(Default)]
pub struct Kit {
    meshes: HashMap<Surface, MeshData>,
}

impl Kit {
    pub fn add(&mut self, mesh: &MeshData, surface: impl Into<Surface>, at: Transform) {
        self.meshes
            .entry(surface.into())
            .or_default()
            .append(mesh, at);
    }

    /// Everything of another kit, moved into place.
    pub fn place(&mut self, other: &Self, at: Transform) {
        for (surface, mesh) in &other.meshes {
            self.add(mesh, *surface, at);
        }
    }

    pub fn into_piece(self, name: &'static str) -> Piece {
        let mut parts: Vec<PiecePart> = self
            .meshes
            .into_iter()
            .map(|(surface, mesh)| PiecePart {
                name,
                mesh,
                surface,
                transform: Transform::IDENTITY,
            })
            .collect();
        // Always the same order, so two runs draw the same picture.
        parts.sort_by_key(|p| (p.surface.kind as usize, p.surface.color, p.surface.seed));
        Piece {
            parts,
            solids: Vec::new(),
        }
    }
}

/// The bench, the nook around it and all things that lie about. Takes a moment: call it on a
/// background task.
pub fn scene() -> Piece {
    let mut kit = Kit::default();
    bench::add(&mut kit);
    light::add(&mut kit);
    props::add(&mut kit);
    kit.into_piece("Workbench")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_is_well_formed() {
        for piece in [scene(), turntable()] {
            assert!(!piece.parts.is_empty());
            for part in &piece.parts {
                let name = part.surface.kind.name();
                shapes::assert_outward(name, &part.mesh);
                assert!(part.mesh.positions.iter().all(|p| p.is_finite()), "{name}");
                // The ray tracer cannot use a light with more triangles than this.
                if crate::look::look(part.surface).emission > 0.0 {
                    assert!(part.mesh.triangle_count() < 65_535, "{name}");
                }
            }
        }
        let triangles: usize = scene().parts.iter().map(|p| p.mesh.triangle_count()).sum();
        assert!((20_000..900_000).contains(&triangles), "{triangles}");
    }

    #[test]
    fn nothing_stands_on_the_turntable() {
        // Cars are up to 12 long, a towed trailer sticks out further behind them.
        for part in scene().parts {
            for p in &part.mesh.positions {
                let flat = Vec2::new(p.x, p.z).length();
                assert!(
                    flat > 9.3 || p.y < 0.4,
                    "{} at {p}",
                    part.surface.kind.name()
                );
            }
        }
    }
}
