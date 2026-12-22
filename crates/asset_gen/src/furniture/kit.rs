//! What every furniture generator shares: orientation, small random numbers, and the builder that
//! collects meshes and collision shapes from the same numbers.

use super::shapes::{self, extrude_with_holes, longest_axis, moulding, slab, tube, turned};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::Surface;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

/// The way the front of a piece looks, in plan. `+X` is east, `+Z` is south, so north is `-Z`.
///
/// Generators build with the front toward `-Z` and turn the finished piece, so the layout only has
/// to say where the piece stands and which way it looks. Seen from the front, left is local `+X`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    #[default]
    North,
    East,
    South,
    West,
}

impl Facing {
    /// Turn around `+Y` that takes a piece built facing north to this direction.
    pub fn yaw(self) -> f32 {
        match self {
            Self::North => 0.0,
            Self::West => std::f32::consts::FRAC_PI_2,
            Self::South => std::f32::consts::PI,
            Self::East => -std::f32::consts::FRAC_PI_2,
        }
    }

    /// Width across the front, height and depth, from the size along the world axes.
    pub fn local(self, world: Vec3) -> Vec3 {
        match self {
            Self::North | Self::South => world,
            Self::East | Self::West => Vec3::new(world.z, world.y, world.x),
        }
    }

    /// Turns a piece built facing north.
    pub fn apply(self, piece: Piece) -> Piece {
        if self == Self::North {
            return piece;
        }
        let mut out = Piece::default();
        out.place(piece, self.transform());
        out
    }

    /// Turns a point of a piece built facing north.
    pub fn point(self, local: Vec3) -> Vec3 {
        self.transform().transform_point(local)
    }

    fn transform(self) -> Transform {
        Transform::from_rotation(Quat::from_rotation_y(self.yaw()))
    }
}

/// Small deterministic random numbers: the same piece always comes out the same.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// A number between `-by` and `by`.
    pub fn around_zero(&mut self, by: f32) -> f32 {
        self.range(-by, by)
    }

    pub fn index(&mut self, count: usize) -> usize {
        (self.next_u64() % count.max(1) as u64) as usize
    }
}

/// Collects the parts and solids of one piece.
///
/// With `Detail::SolidsOnly` every call that only draws returns at once, so a generator written once
/// gives the server exactly the same solids without the cost of the meshes. Meshes with the same
/// name and surface are merged into one part.
#[derive(Debug)]
pub struct Build {
    detail: Detail,
    parts: Vec<(&'static str, Surface, MeshData)>,
    solids: Vec<Solid>,
    /// Where the local frame of [`Build::within`] sits in the piece.
    frame: Transform,
    /// For looks only. Never use it for anything a solid depends on: it is not rolled the same
    /// number of times with and without visuals.
    pub dice: Dice,
}

impl Build {
    pub fn new(detail: Detail, seed: u64) -> Self {
        Self {
            detail,
            parts: Vec::new(),
            solids: Vec::new(),
            frame: Transform::IDENTITY,
            dice: Dice::new(seed),
        }
    }

    /// Whether anything is drawn. Wrap expensive mesh work in `if build.visuals()`.
    pub fn visuals(&self) -> bool {
        self.detail.visuals()
    }

    /// Runs `f` in a frame of its own: everything it adds is moved by `at`.
    pub fn within(&mut self, at: Transform, f: impl FnOnce(&mut Self)) {
        let outer = self.frame;
        self.frame = outer * at;
        f(self);
        self.frame = outer;
    }

    /// A random shift of the UVs, so no two boards of one wood show the same grain.
    pub fn grain_offset(&mut self) -> Vec2 {
        Vec2::new(self.dice.range(0.0, 192.0), self.dice.range(0.0, 192.0))
    }

    /// One of a few slightly different shades of a wood. Few, because each is a material.
    pub fn shade(&mut self, wood: impl Into<Surface>) -> Surface {
        const SHADES: [[u16; 3]; 3] = [[255, 255, 255], [240, 234, 226], [226, 216, 204]];
        let wood = wood.into();
        let shade = SHADES[self.dice.index(SHADES.len())];
        let mix = |i: usize| (u16::from(wood.color[i]) * shade[i] / 255) as u8;
        Surface {
            color: [mix(0), mix(1), mix(2)],
            ..wood
        }
    }

    /// Adds a mesh made elsewhere to the part `name` of this surface.
    pub fn mesh(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        mesh: &MeshData,
        at: Transform,
    ) {
        if !self.visuals() {
            return;
        }
        let surface = surface.into();
        let place = self.frame * at;
        let known = self
            .parts
            .iter()
            .position(|(n, s, _)| *n == name && *s == surface);
        let index = known.unwrap_or_else(|| {
            self.parts.push((name, surface, MeshData::default()));
            self.parts.len() - 1
        });
        self.parts[index].2.append(mesh, place);
    }

    /// Like [`mesh`](Self::mesh), with a grain of its own.
    pub fn wood(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        mesh: &MeshData,
        at: Transform,
    ) {
        if self.visuals() {
            let mut copy = mesh.clone();
            let by = self.grain_offset();
            shapes::shift_uv(&mut copy, by);
            self.mesh(name, surface, &copy, at);
        }
    }

    /// A board between two corners, with the grain along its longest side.
    pub fn board(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        min: Vec3,
        max: Vec3,
        radius: f32,
    ) {
        let grain = longest_axis(max - min);
        self.board_with(name, surface, min, max, radius, grain, 0);
    }

    /// A board with the grain along a chosen axis (0 = X, 1 = Y, 2 = Z) and without the faces in
    /// `skip`, which sit against something else.
    pub fn board_with(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        min: Vec3,
        max: Vec3,
        radius: f32,
        grain: usize,
        skip: u8,
    ) {
        if !self.visuals() {
            return;
        }
        let half = (max - min) / 2.0;
        debug_assert!(
            half.min_element() >= 0.0149,
            "{name}: thinner than 0.03: {half}"
        );
        let offset = self.grain_offset();
        let mesh = slab(half, radius, grain, offset, skip);
        self.mesh(
            name,
            surface,
            &mesh,
            Transform::from_translation((min + max) / 2.0),
        );
    }

    /// A board sawn to an outline in the XY plane of `at`, `depth` thick along Z around it.
    pub fn sawn(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        outline: &[Vec2],
        holes: &[Vec<Vec2>],
        depth: f32,
        bevel: f32,
        grain: usize,
        at: Transform,
    ) {
        if self.visuals() {
            let offset = self.grain_offset();
            let mesh = extrude_with_holes(outline, holes, depth, bevel, grain, offset);
            self.mesh(name, surface, &mesh, at);
        }
    }

    /// A moulding along `path`; the profile's `x` points to the left of the path, `y` up.
    pub fn trim(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        profile: &[Vec2],
        path: &[Vec3],
        up: Vec3,
        closed: bool,
    ) {
        if self.visuals() {
            let offset = Vec2::new(0.0, self.dice.range(0.0, 192.0));
            let mesh = moulding(profile, path, up, closed, offset);
            self.mesh(name, surface, &mesh, Transform::IDENTITY);
        }
    }

    /// Something turned on the lathe, standing at `at`.
    pub fn turned(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        profile: &[Vec2],
        sides: u32,
        at: Transform,
    ) {
        if self.visuals() {
            let mesh = turned(profile, sides);
            self.wood(name, surface, &mesh, at);
        }
    }

    /// A wire, rod or cord of one thickness.
    pub fn wire(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        path: &[Vec3],
        radius: f32,
        sides: u32,
    ) {
        if self.visuals() {
            let mesh = tube(path, &[radius], sides, true);
            self.mesh(name, surface, &mesh, Transform::IDENTITY);
        }
    }

    fn add_solid(&mut self, shape: SolidShape, at: Transform, ground: GroundSurface) {
        self.solids.push(Solid {
            shape,
            transform: self.frame * at,
            ground,
        });
    }

    /// A collision box between two corners.
    pub fn solid(&mut self, min: Vec3, max: Vec3, ground: GroundSurface) {
        let half = (max - min) / 2.0;
        debug_assert!(half.min_element() > 0.0, "flat collision box {min} {max}");
        let at = Transform::from_translation((min + max) / 2.0);
        self.add_solid(SolidShape::Box { half }, at, ground);
    }

    /// A collision box turned and moved by `at`.
    pub fn solid_at(&mut self, half: Vec3, at: Transform, ground: GroundSurface) {
        self.add_solid(SolidShape::Box { half }, at, ground);
    }

    /// A collision shape wrapped around these points.
    pub fn hull(&mut self, points: Vec<Vec3>, ground: GroundSurface) {
        self.add_solid(SolidShape::Hull { points }, Transform::IDENTITY, ground);
    }

    /// A standing collision cylinder with its base at `base`.
    pub fn solid_cylinder(&mut self, base: Vec3, radius: f32, height: f32, ground: GroundSurface) {
        let at = Transform::from_translation(base + Vec3::Y * height / 2.0);
        self.add_solid(SolidShape::Cylinder { radius, height }, at, ground);
    }

    /// A collision cylinder around the local Y axis of `at`, with its middle there.
    pub fn solid_rod(&mut self, radius: f32, length: f32, at: Transform, ground: GroundSurface) {
        let shape = SolidShape::Cylinder {
            radius,
            height: length,
        };
        self.add_solid(shape, at, ground);
    }

    /// Exact collision triangles, for hollows. They are open sheets: only use them where nothing can
    /// get behind.
    pub fn solid_mesh(
        &mut self,
        positions: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
        ground: GroundSurface,
    ) {
        let shape = SolidShape::Mesh {
            positions,
            triangles,
        };
        self.add_solid(shape, Transform::IDENTITY, ground);
    }

    /// A board you can see and bump into.
    pub fn block(
        &mut self,
        name: &'static str,
        surface: impl Into<Surface>,
        min: Vec3,
        max: Vec3,
        radius: f32,
        ground: GroundSurface,
    ) {
        self.board(name, surface, min, max, radius);
        self.solid(min, max, ground);
    }

    pub fn finish(self) -> Piece {
        let mut piece = Piece {
            solids: self.solids,
            ..Piece::default()
        };
        for (name, surface, mesh) in self.parts {
            if !mesh.is_empty() {
                piece.add_part(name, mesh, surface, Transform::IDENTITY);
            }
        }
        piece
    }
}

/// Corners of the box around the visible parts of a piece, or around its solids when nothing is
/// drawn.
pub fn bounds(piece: &Piece) -> Option<(Vec3, Vec3)> {
    let points = piece.parts.iter().flat_map(|part| {
        let at = part.transform;
        part.mesh
            .positions
            .iter()
            .map(move |p| at.transform_point(*p))
    });
    around(points).or_else(|| solid_bounds(piece))
}

fn around(mut points: impl Iterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    let first = points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

/// Corners of the box around every collision shape of a piece.
pub fn solid_bounds(piece: &Piece) -> Option<(Vec3, Vec3)> {
    let corners = |half: Vec3| -> Vec<Vec3> {
        let sign = |i: u32, bit: u32| if i & bit == 0 { -1.0 } else { 1.0 };
        (0..8)
            .map(|i| half * Vec3::new(sign(i, 1), sign(i, 2), sign(i, 4)))
            .collect()
    };
    around(piece.solids.iter().flat_map(|solid| {
        let points = match &solid.shape {
            SolidShape::Box { half } => corners(*half),
            SolidShape::Cylinder { radius, height } => {
                corners(Vec3::new(*radius, height / 2.0, *radius))
            }
            SolidShape::Sphere { radius } => corners(Vec3::splat(*radius)),
            SolidShape::Hull { points } => points.clone(),
            SolidShape::Mesh { positions, .. } => positions.clone(),
        };
        let at = solid.transform;
        points.into_iter().map(move |p| at.transform_point(p))
    }))
}
