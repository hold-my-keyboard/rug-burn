//! The nightstand: walnut like the bed, one drawer over an open compartment a car can park in, and
//! room to drive below.

use super::hardware::{BRASS, knob, on_surface, plug};
use super::kit::{Build, Facing};
use super::shapes::moulding;
use super::turnery::bun_foot;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const WALNUT: Surface = Surface::new(SurfaceKind::WalnutDark);
const WALNUT_END: Surface = Surface::tinted(SurfaceKind::WalnutDark, [196, 180, 170]);
const PINE: Surface = Surface::tinted(SurfaceKind::PineRaw, [236, 224, 206]);

const TOP: f32 = 2.4;
const OVERHANG: f32 = 1.2;
const BOARD: f32 = 1.6;
const DRAWER: f32 = 12.0;

#[derive(Clone, Copy, Debug)]
pub struct NightstandSpec {
    pub size: Vec3,
    /// The way the drawer pulls out.
    pub facing: Facing,
    /// Top of the board cars park on.
    pub shelf: f32,
    /// How far the drawer is open.
    pub drawer_open: f32,
}

impl Default for NightstandSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(42.0, 50.0, 44.0),
            facing: Facing::East,
            shelf: 13.0,
            drawer_open: 0.0,
        }
    }
}

pub fn nightstand(spec: &NightstandSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0x0165_7A2D);
    let wood = GroundSurface::Hardwood;
    let v = Vec3::new;
    let half = size / 2.0;
    let (w, d) = (half.x - OVERHANG, half.z - OVERHANG);
    let under = size.y - TOP;
    b.block(
        "walnut",
        WALNUT,
        v(-half.x, under, -half.z),
        v(half.x, size.y, half.z),
        0.6,
        wood,
    );
    let foot = spec.shelf - BOARD - 1.4;
    for side in [-1.0f32, 1.0] {
        let (a, c) = (side * w, side * (w - BOARD));
        let (min, max) = (
            v(a.min(c), spec.shelf - BOARD - 1.5, -d),
            v(a.max(c), under + 0.1, d),
        );
        b.board_with("walnut", WALNUT, min, max, 0.25, 1, 0);
        b.solid(min, max, wood);
        for z in [-d + 2.8, d - 2.8] {
            let x = side * (w - 2.6);
            b.turned(
                "walnut",
                WALNUT,
                &bun_foot(foot, 2.3),
                26,
                Transform::from_xyz(x, 0.0, z),
            );
            b.solid(v(x - 1.9, 0.0, z - 1.9), v(x + 1.9, foot, z + 1.9), wood);
        }
        for y in [spec.shelf - BOARD / 2.0, under - 2.0] {
            let at = on_surface(v(side * w, y, -d + 3.0), Vec3::X * side);
            plug(&mut b, "plugs", WALNUT_END, at, 0.45);
        }
    }
    let inner = w - BOARD;
    b.block(
        "walnut",
        WALNUT,
        v(-inner - 0.2, spec.shelf - BOARD, -d + 0.1),
        v(inner + 0.2, spec.shelf, d),
        0.18,
        wood,
    );
    b.block(
        "pine",
        PINE,
        v(-inner - 0.2, spec.shelf - 0.5, d - 1.2),
        v(inner + 0.2, under + 0.05, d - 0.4),
        0.05,
        wood,
    );
    // The frame under the drawer closes the compartment.
    let ledge = under - DRAWER;
    b.board(
        "walnut",
        WALNUT,
        v(-inner - 0.2, ledge - BOARD, -d + 0.1),
        v(inner + 0.2, ledge, -d + 3.0),
        0.18,
    );
    b.board(
        "pine",
        PINE,
        v(-inner - 0.2, ledge - 1.0, -d + 2.8),
        v(inner + 0.2, ledge - 0.2, d - 0.5),
        0.03,
    );
    b.solid(v(-inner, ledge - BOARD, -d), v(inner, under, d), wood);
    let open = spec.drawer_open.clamp(0.0, size.z - 10.0);
    let z = -d + 0.1 - open;
    let front = (
        v(-inner + 0.25, ledge + 0.25, z),
        v(inner - 0.25, under - 0.25, z + 1.8),
    );
    b.block("walnut", WALNUT, front.0, front.1, 0.45, wood);
    knob(
        &mut b,
        "brass",
        BRASS,
        Transform::from_xyz(0.0, ledge + DRAWER / 2.0, z),
        1.5,
    );
    if open > 0.3 {
        let (low, high) = (ledge + 0.8, under - 2.0);
        for side in [-1.0f32, 1.0] {
            let (a, c) = (side * (inner - 0.9), side * (inner - 1.9));
            b.block(
                "pine",
                PINE,
                v(a.min(c), low, z + 1.7),
                v(a.max(c), high, d - 2.0),
                0.12,
                wood,
            );
        }
        b.block(
            "pine",
            PINE,
            v(-inner + 1.0, low + 0.3, z + 1.7),
            v(inner - 1.0, low + 0.9, d - 2.0),
            0.03,
            wood,
        );
    }
    if b.visuals() {
        // A bead below the top, along the front and the sides.
        let bead = super::shapes::circle(Vec2::new(-0.1, 0.0), 0.5, 10);
        let y = under - 0.45;
        let path = [v(w, y, d), v(w, y, -d), v(-w, y, -d), v(-w, y, d)];
        let mesh = moulding(&bead, &path, Vec3::Y, false, Vec2::ZERO);
        b.wood("walnut", WALNUT, &mesh, Transform::IDENTITY);
    }
    spec.facing.apply(b.finish())
}
