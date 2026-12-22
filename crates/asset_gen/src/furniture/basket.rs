//! The waste basket of black wire mesh, and paper balls that missed it.

use super::kit::{Build, Dice};
use super::shapes::{arc_path, cylinder, torus, tube};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::TAU;

const WIRE: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [44, 46, 52]);
const PAPER: Surface = Surface::new(SurfaceKind::PaperSheet);
const YELLOW: Surface = Surface::tinted(SurfaceKind::PaperSheet, [255, 226, 130]);

/// Wires in each of the two directions of the mesh.
const WIRES: usize = 34;
/// Staves of the collision ring.
const STAVES: usize = 14;

#[derive(Clone, Copy, Debug)]
pub struct BasketSpec {
    /// Radius of the rim; the foot is smaller.
    pub radius: f32,
    pub height: f32,
    /// Paper balls inside.
    pub balls: usize,
}

impl Default for BasketSpec {
    fn default() -> Self {
        Self {
            radius: 12.5,
            height: 28.0,
            balls: 5,
        }
    }
}

impl BasketSpec {
    fn radius_at(&self, y: f32) -> f32 {
        self.radius * (0.8 + 0.2 * y / self.height)
    }
}

/// An open wire basket. Tip it over with the transform of the piece: it is hollow for cars too.
pub fn waste_basket(spec: &BasketSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xBA5E);
    let metal = GroundSurface::Metal;
    b.solid_cylinder(Vec3::ZERO, spec.radius_at(0.0), 0.7, metal);
    for k in 0..STAVES {
        let (a, c) = (k as f32, k as f32 + 1.0);
        let points = [(a, 0.0), (c, 0.0), (a, spec.height), (c, spec.height)]
            .into_iter()
            .flat_map(|(side, y)| {
                let out = Quat::from_rotation_y(side / STAVES as f32 * TAU) * Vec3::X;
                let r = spec.radius_at(y);
                [out * r + Vec3::Y * y, out * (r - 0.6) + Vec3::Y * y]
            })
            .collect();
        b.hull(points, metal);
    }
    if !b.visuals() {
        return b.finish();
    }
    for hand in [-1.0f32, 1.0] {
        for k in 0..WIRES {
            let start = k as f32 / WIRES as f32 * TAU;
            let path: Vec<Vec3> = (0..=10)
                .map(|i| {
                    let y = i as f32 / 10.0 * spec.height;
                    // One set runs outside of the other.
                    let r = spec.radius_at(y) - 0.25 + hand * 0.07;
                    let angle = start + hand * y * 0.045;
                    Vec3::new(angle.cos() * r, y, angle.sin() * r)
                })
                .collect();
            b.mesh(
                "wire",
                WIRE,
                &tube(&path, &[0.085], 4, false),
                Transform::IDENTITY,
            );
        }
    }
    for (y, minor) in [(0.35, 0.35), (spec.height, 0.42)] {
        let ring = torus(spec.radius_at(y) - 0.25, minor, 10, 64);
        b.mesh("wire", WIRE, &ring, Transform::from_xyz(0.0, y, 0.0));
    }
    for share in [0.33, 0.66] {
        let y = spec.height * share;
        let ring = arc_path(Vec3::ZERO, spec.radius_at(y) - 0.25, 0.0, TAU, 48);
        let flat = Transform::from_xyz(0.0, y, 0.0)
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        b.mesh("wire", WIRE, &tube(&ring, &[0.16], 6, false), flat);
    }
    let floor = cylinder(spec.radius_at(0.0) - 0.4, 0.4, 0.05, 40);
    b.mesh("wire", WIRE, &floor, Transform::from_xyz(0.0, 0.3, 0.0));
    let mut dice = Dice::new(77);
    for k in 0..spec.balls {
        let r = dice.range(3.0, 3.9);
        let angle = k as f32 * 2.4;
        let away = if k == 0 { 0.0 } else { spec.radius * 0.36 };
        let y = 0.7 + r * 0.9 + (k / 3) as f32 * 5.0;
        let at = Transform::from_xyz(angle.cos() * away, y, angle.sin() * away);
        let surface = if k == 1 { YELLOW } else { PAPER };
        b.mesh("paper", surface, &crumpled(r, k as u64 + 5), at);
    }
    b.finish()
}

/// A sheet of paper crumpled into a ball. The origin is its middle; put it at `radius * 0.9` above
/// the ground.
pub fn paper_ball(radius: f32, seed: u64, detail: Detail) -> Piece {
    let mut b = Build::new(detail, seed);
    if b.visuals() {
        let surface = if seed.is_multiple_of(3) {
            YELLOW
        } else {
            PAPER
        };
        b.mesh(
            "paper",
            surface,
            &crumpled(radius, seed),
            Transform::IDENTITY,
        );
    }
    let mut piece = b.finish();
    piece.solids.push(crate::piece::Solid {
        shape: crate::piece::SolidShape::Sphere {
            radius: radius * 0.93,
        },
        transform: Transform::IDENTITY,
        ground: GroundSurface::Paper,
    });
    piece
}

/// A ball of flat facets with sharp creases: the distance of every point follows the nearest of a few
/// dozen random planes, like a crystal, which is what crumpled paper looks like from outside.
fn crumpled(radius: f32, seed: u64) -> MeshData {
    let mut dice = Dice::new(seed.wrapping_mul(31).wrapping_add(9));
    let planes: Vec<(Vec3, f32)> = (0..34)
        .map(|_| {
            let y = dice.range(-1.0, 1.0);
            let angle = dice.range(0.0, TAU);
            let r = (1.0 - y * y).max(0.0).sqrt();
            let normal = Vec3::new(angle.cos() * r, y, angle.sin() * r);
            (normal, radius * dice.range(0.78, 0.98))
        })
        .collect();
    let folds: Vec<(Vec3, f32)> = (0..9)
        .map(|_| {
            let axis = Vec3::new(
                dice.range(-1.0, 1.0),
                dice.range(-1.0, 1.0),
                dice.range(-1.0, 1.0),
            );
            (axis.normalize_or(Vec3::Y), dice.range(-0.5, 0.5))
        })
        .collect();
    let reach = |d: Vec3| {
        let mut r = radius * 1.04;
        for (normal, far) in &planes {
            let toward = d.dot(*normal);
            if toward > 0.05 {
                r = r.min(far / toward);
            }
        }
        // Folds that go in like a crack.
        for (axis, at) in &folds {
            let crack = 1.0 - ((d.dot(*axis) - at).abs() * 16.0).min(1.0);
            r -= crack * radius * 0.13;
        }
        r
    };
    let (rings, sides) = (22u32, 30u32);
    let point = |i: u32, j: u32| {
        let polar = std::f32::consts::PI * j as f32 / rings as f32;
        let angle = TAU * (i % sides) as f32 / sides as f32;
        let d = Vec3::new(
            polar.sin() * angle.cos(),
            polar.cos(),
            polar.sin() * angle.sin(),
        );
        d * reach(d)
    };
    let mut mesh = MeshData::default();
    for j in 0..rings {
        for i in 0..sides {
            let (a, c) = (point(i, j), point(i + 1, j));
            let (d, e) = (point(i, j + 1), point(i + 1, j + 1));
            for t in [[a, c, d], [c, e, d]] {
                let normal = (t[1] - t[0]).cross(t[2] - t[0]);
                if normal.length() < 1e-6 {
                    continue;
                }
                let normal = normal.normalize_or(Vec3::Y);
                let u = normal.any_orthonormal_vector();
                let v = normal.cross(u);
                let corner = t.map(|p| mesh.vertex(p, normal, Vec2::new(p.dot(u), p.dot(v))));
                mesh.triangle(corner[0], corner[1], corner[2]);
            }
        }
    }
    mesh
}
