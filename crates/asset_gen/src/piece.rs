//! Things in the room: what they look like and what cars bump into, from the same numbers.
//!
//! A generator returns one [`Piece`]. The client uses both halves, the dedicated server only asks
//! for the solids. Because both come out of one function they cannot disagree.

use crate::mesh::MeshData;
use crate::surface::Surface;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

/// How much of a piece to build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// Meshes and solids.
    #[default]
    Full,
    /// Only what physics needs. Generators must return the same solids as with `Full`.
    SolidsOnly,
}

impl Detail {
    pub fn visuals(self) -> bool {
        self == Self::Full
    }
}

#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub parts: Vec<PiecePart>,
    pub solids: Vec<Solid>,
}

/// One mesh with one material.
#[derive(Clone, Debug)]
pub struct PiecePart {
    pub name: &'static str,
    pub mesh: MeshData,
    pub surface: Surface,
    pub transform: Transform,
}

/// One collision shape.
#[derive(Clone, Debug)]
pub struct Solid {
    pub shape: SolidShape,
    pub transform: Transform,
    pub ground: GroundSurface,
}

#[derive(Clone, Debug)]
pub enum SolidShape {
    /// Full size is twice this.
    Box {
        half: Vec3,
    },
    /// Upright along `+Y`.
    Cylinder {
        radius: f32,
        height: f32,
    },
    Sphere {
        radius: f32,
    },
    /// Convex hull of these points.
    Hull {
        points: Vec<Vec3>,
    },
    /// Exact triangles, for tracks and other hollow or curved things that never move.
    Mesh {
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
    },
}

impl Piece {
    pub fn add_part(
        &mut self,
        name: &'static str,
        mesh: MeshData,
        surface: impl Into<Surface>,
        at: Transform,
    ) {
        self.parts.push(PiecePart {
            name,
            mesh,
            surface: surface.into(),
            transform: at,
        });
    }

    pub fn add_box(&mut self, center: Vec3, half: Vec3, ground: GroundSurface) {
        self.solids.push(Solid {
            shape: SolidShape::Box { half },
            transform: Transform::from_translation(center),
            ground,
        });
    }

    /// A board you can see and drive on: rounded edges for the eye, a plain box for the physics.
    pub fn add_board(
        &mut self,
        detail: Detail,
        name: &'static str,
        center: Vec3,
        half: Vec3,
        surface: impl Into<Surface>,
        ground: GroundSurface,
    ) {
        if detail.visuals() {
            let edge = (half.min_element() * 0.35).min(0.35);
            let mesh = crate::mesh::rounded_box(half, edge, 3);
            self.add_part(name, mesh, surface, Transform::from_translation(center));
        }
        self.add_box(center, half, ground);
    }

    /// Appends another piece, moved into place.
    pub fn place(&mut self, other: Self, at: Transform) {
        self.parts.extend(other.parts.into_iter().map(|mut p| {
            p.transform = at * p.transform;
            p
        }));
        self.solids.extend(other.solids.into_iter().map(|mut s| {
            s.transform = at * s.transform;
            s
        }));
    }
}
