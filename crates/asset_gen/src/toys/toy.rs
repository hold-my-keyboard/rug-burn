//! What a loose thing is besides its shape: weight, toughness and kind.

use crate::mesh::MeshData;
use crate::piece::{Piece, Solid, SolidShape};
use crate::surface::Surface;
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;

/// Weight per volume of toy materials, tuned so that cars (24 to 290) can shove what looks shovable. Real
/// wood and glass would stop every car dead.
pub mod density {
    pub const WOOD: f32 = 0.075;
    pub const PLASTIC: f32 = 0.05;
    pub const PAPER: f32 = 0.09;
    pub const CARDBOARD: f32 = 0.03;
    pub const GLASS: f32 = 0.45;
    pub const METAL: f32 = 0.6;
    pub const RUBBER: f32 = 0.12;
    /// A full, closed drinks can.
    pub const CAN: f32 = 0.11;
}

/// Something that can be pushed around, thrown and maybe broken.
#[derive(Clone, Debug, Default)]
pub struct Toy {
    /// Looks and collision shapes. The solids are few and convex.
    pub piece: Piece,
    pub kind: PropKind,
    /// On the scale of the cars, which weigh 24 to 290.
    pub mass: f32,
    /// Damage it takes before it breaks. 0 means it never does.
    pub hit_points: f32,
    /// Height of the origin above the ground when it stands as built. 0 for everything with its origin at the
    /// bottom; rolling things have their origin in the middle.
    pub rest: f32,
}

impl Toy {
    pub fn new(kind: PropKind, mass: f32) -> Self {
        Self {
            kind,
            mass,
            ..default()
        }
    }

    pub fn tough(mut self, hit_points: f32) -> Self {
        self.hit_points = hit_points;
        self
    }

    pub fn rest(mut self, height: f32) -> Self {
        self.rest = height;
        self
    }

    /// Adds a visible part where it was built.
    pub(super) fn part(&mut self, name: &'static str, mesh: MeshData, surface: impl Into<Surface>) {
        if !mesh.is_empty() {
            self.piece
                .add_part(name, mesh, surface, Transform::IDENTITY);
        }
    }

    pub(super) fn solid(&mut self, shape: SolidShape, at: Transform, ground: GroundSurface) {
        self.piece.solids.push(Solid {
            shape,
            transform: at,
            ground,
        });
    }

    /// A box solid standing on the origin.
    pub(super) fn standing_box(&mut self, size: Vec3, ground: GroundSurface) {
        self.piece
            .add_box(Vec3::Y * size.y / 2.0, size / 2.0, ground);
    }
}

/// Points on a level ring around `Y`, for hulls.
pub(super) fn ring_points(radius: f32, y: f32, count: u32) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let d = Vec2::from_angle(i as f32 / count as f32 * std::f32::consts::TAU) * radius;
        Vec3::new(d.x, y, d.y)
    })
}

/// Several toys that belong together: a wall of bricks, a stack of books. Equal toys are listed once, so their
/// meshes can be shared.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub toys: Vec<Toy>,
    /// Which toy stands where, relative to the group.
    pub places: Vec<(usize, Transform)>,
}

impl Group {
    pub(super) fn add(&mut self, toy: Toy) -> usize {
        self.toys.push(toy);
        self.toys.len() - 1
    }

    /// Everything as one piece that never moves.
    pub fn frozen(&self) -> Piece {
        let mut out = Piece::default();
        for (toy, at) in &self.places {
            out.place(self.toys[*toy].piece.clone(), *at);
        }
        out
    }
}
