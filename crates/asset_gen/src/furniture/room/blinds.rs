//! Venetian blinds with real slats, so the sun falls through them in stripes, and the curtain rod.

use crate::furniture::hardware::{STEEL, on_surface, screw};
use crate::furniture::kit::Build;
use crate::furniture::shapes::{
    arc_path, cylinder_along, extrude, sheet, smooth, spline, torus, tube,
};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SLAT: Surface = Surface::new(SurfaceKind::BlindSlat);
const CORD: Surface = Surface::tinted(SurfaceKind::Canvas, [236, 230, 216]);
const TASSEL: Surface = Surface::tinted(SurfaceKind::PineRaw, [226, 196, 150]);
const ROD: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [58, 62, 74]);
const STAR: Surface = Surface::new(SurfaceKind::Brass);

const SLAT_DEPTH: f32 = 5.0;
const SLAT_THICK: f32 = 0.28;
/// How much a slat is arched.
const CROWN: f32 = 0.42;
const PITCH: f32 = 4.3;
/// Distance of the slats that rest on each other at the bottom.
const STACKED: f32 = 0.62;
const HEADER: f32 = 5.0;
/// Middle of the blind behind the wall's face.
const BEHIND_FACE: f32 = 1.5;

#[derive(Clone, Copy, Debug)]
pub struct BlindsSpec {
    /// Size of the hole in the wall, like the window's.
    pub opening: Vec2,
    /// How far they are let down, from 0 to 1.
    pub drop: f32,
    /// Turn of the slats in radians: 0 is level, positive tips the edge on the room's side down. Sun
    /// that comes in at that angle passes, less turned slats cut it into stripes.
    pub tilt: f32,
}

impl Default for BlindsSpec {
    fn default() -> Self {
        Self {
            opening: Vec2::new(124.0, 120.0),
            drop: 0.86,
            tilt: 0.42,
        }
    }
}

/// Blinds inside a window opening. The origin is the same as the window's: the middle of the hole on
/// the wall's inner face. They have no solids; what drives into them passes through.
pub fn blinds(spec: &BlindsSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0B11_4D50);
    if b.visuals() {
        build(&mut b, spec);
    }
    b.finish()
}

fn build(b: &mut Build, spec: &BlindsSpec) {
    let half_width = spec.opening.x / 2.0 - 2.6;
    let top = spec.opening.y / 2.0 - 2.1;
    let (sill, z) = (-spec.opening.y / 2.0 + 1.6, BEHIND_FACE);
    let v = Vec3::new;
    // The header: a steel box behind a moulded front.
    b.board(
        "header",
        SLAT,
        v(-half_width, top - HEADER, z - 2.3),
        v(half_width, top, z + 2.4),
        0.2,
    );
    let front = [
        Vec2::new(0.0, 0.0),
        Vec2::new(0.5, 0.0),
        Vec2::new(0.75, 0.35),
        Vec2::new(0.75, 1.1),
        Vec2::new(0.5, 1.4),
        Vec2::new(0.5, 4.7),
        Vec2::new(0.75, 5.0),
        Vec2::new(0.75, 5.6),
        Vec2::new(0.5, 5.9),
        Vec2::new(0.0, 5.9),
    ];
    let path = [v(half_width, 0.0, 0.0), v(-half_width, 0.0, 0.0)];
    b.within(Transform::from_xyz(0.0, top - 5.95, z - 2.2), |b| {
        b.trim(
            "header",
            SLAT,
            &front.map(|p| Vec2::new(-p.x, p.y)),
            &path,
            Vec3::NEG_Y,
            false,
        );
    });

    let room = top - HEADER - 1.6 - sill;
    let hanging = (room * spec.drop.clamp(0.0, 1.0)).max(PITCH);
    let total = (room / PITCH) as usize;
    let bottom = top - HEADER - 1.0 - hanging;
    // Slats hang a pitch apart until only enough space is left for the rest to lie stacked.
    let mut heights = Vec::new();
    let mut y = top - HEADER - 2.2;
    for k in 0..total {
        let left = (total - k) as f32 * STACKED;
        heights.push(y.max(bottom + 1.2 + left));
        y -= PITCH;
    }
    let free = |k: usize| k + 1 >= total || heights[k] - heights[k + 1] > STACKED * 2.0;
    // Somebody small has looked out of the window here.
    let bent = total * 3 / 5;
    for (k, &y) in heights.iter().enumerate() {
        let tilt = if free(k) {
            spec.tilt + b.dice.around_zero(0.02)
        } else {
            0.05
        };
        let kink = match k {
            _ if k == bent => 1.0,
            _ if k + 1 == bent => 0.35,
            _ => 0.0,
        };
        let mesh = slat(half_width - 0.4, kink);
        let lean = b.dice.around_zero(0.0012);
        let at = Transform::from_xyz(b.dice.around_zero(0.15), y, z)
            .with_rotation(Quat::from_rotation_z(lean) * Quat::from_rotation_x(-tilt));
        b.wood("slats", SLAT, &mesh, at);
    }
    b.board(
        "header",
        SLAT,
        v(-half_width + 0.3, bottom - 0.5, z - 2.5),
        v(half_width - 0.3, bottom + 0.9, z + 2.5),
        0.35,
    );
    cords(b, half_width, top - HEADER, bottom, &heights, spec.tilt);
}

/// One slat along X, arched across, with a bent corner if `kink` is above 0.
fn slat(half: f32, kink: f32) -> crate::mesh::MeshData {
    let columns = if kink > 0.0 { 40 } else { 10 };
    sheet(
        columns,
        6,
        SLAT_THICK,
        Vec2::new(SLAT_DEPTH, 2.0 * half).yx(),
        |u, w| {
            let x = (u * 2.0 - 1.0) * half;
            let across = w * 2.0 - 1.0;
            let mut y = CROWN * (1.0 - across * across);
            // Between the ladders the slat sags a little; the kink folds its front edge down.
            y -= 0.12 * (1.0 - (x / half * 2.6 * PI).cos()) * 0.5;
            let fold = (1.0 - ((x - half * 0.32) / 7.0).powi(2)).max(0.0);
            y -= kink * fold * (0.5 + across * 0.5) * 2.6;
            // The front is the side du x dv points to: along X, then toward the room.
            Vec3::new(x, y, -across * SLAT_DEPTH / 2.0)
        },
    )
}

/// Ladder strings that carry the slats, the lift cords with their tassels, and the tilt wand.
fn cords(b: &mut Build, half: f32, top: f32, bottom: f32, heights: &[f32], tilt: f32) {
    let z = BEHIND_FACE;
    for x in [-half * 0.78, 0.0, half * 0.78] {
        for side in [-1.0f32, 1.0] {
            let depth = side * (SLAT_DEPTH / 2.0 + 0.12) * tilt.cos();
            let path = [
                Vec3::new(x, top + 0.5, z + depth),
                Vec3::new(x, bottom, z + depth),
            ];
            b.wire("cords", CORD, &path, 0.07, 5);
        }
        for &y in heights {
            // The rung under each slat.
            let (s, c) = (tilt.sin(), tilt.cos());
            let reach = SLAT_DEPTH / 2.0 + 0.1;
            let path = [-1.0f32, 0.0, 1.0]
                .map(|t| Vec3::new(x, y - 0.2 + t * reach * s, z + t * reach * c));
            b.wire("cords", CORD, &path, 0.05, 4);
        }
    }
    // Two pull cords hang in front, one longer than the other.
    for (x, length, sway) in [(-half + 5.0, 66.0, 0.8), (-half + 6.4, 71.0, -0.5)] {
        let points = [
            Vec3::new(x, top + 0.4, z - 2.7),
            Vec3::new(x + sway * 0.4, top - length * 0.4, z - 3.6),
            Vec3::new(x + sway, top - length, z - 3.9),
        ];
        b.wire("cords", CORD, &spline(&points, 8), 0.11, 6);
        let acorn = smooth(
            &[
                Vec2::new(0.0, -2.1),
                Vec2::new(0.45, -2.0),
                Vec2::new(0.85, -1.2),
                Vec2::new(0.72, -0.5),
                Vec2::new(0.72, -0.5),
                Vec2::new(0.86, -0.36),
                Vec2::new(0.6, 0.1),
                Vec2::new(0.2, 0.32),
                Vec2::new(0.0, 0.34),
            ],
            3,
        );
        b.turned(
            "tassels",
            TASSEL,
            &acorn,
            18,
            Transform::from_translation(points[2]),
        );
    }
    let wand = Vec3::new(half - 6.0, top - 28.0, z - 3.2);
    let lean = Quat::from_rotation_z(0.012) * Quat::from_rotation_x(0.02);
    let mesh = cylinder_along(1, 0.36, 56.0, 0.1, 6);
    b.mesh(
        "header",
        SLAT,
        &mesh,
        Transform::from_translation(wand).with_rotation(lean),
    );
}

/// A curtain rod of the given length with stars at its ends, two brackets and rings. The origin is
/// on the wall at the height of the rod; the rod runs 7 in front of it.
pub fn curtain_rod(length: f32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0C04_7A15);
    if !b.visuals() {
        return b.finish();
    }
    let out = -ROD_REACH;
    let rod = cylinder_along(0, 0.95, length, 0.05, 20);
    b.mesh("rod", ROD, &rod, Transform::from_xyz(0.0, 0.0, out));
    for side in [-1.0f32, 1.0] {
        let end = side * length / 2.0;
        let collar = cylinder_along(0, 1.35, 1.0, 0.25, 20);
        b.mesh(
            "stars",
            STAR,
            &collar,
            Transform::from_xyz(end + side * 0.3, 0.0, out),
        );
        let star = extrude(&star_outline(4.2), 1.3, 0.4, 0, Vec2::ZERO);
        let turn = Quat::from_rotation_z(side * 0.16);
        let at = Transform::from_xyz(end + side * 4.0, 0.0, out).with_rotation(turn);
        b.mesh("stars", STAR, &star, at);
        bracket(&mut b, Vec3::new(side * (length / 2.0 - 7.0), 0.0, 0.0));
    }
    for k in 0..RINGS {
        // Pushed together at both ends, where the curtains hang.
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let place = length / 2.0 - 11.0 - (k / 2) as f32 * 3.4;
        let tilt = b.dice.around_zero(0.22);
        let turn = Quat::from_rotation_y(tilt) * Quat::from_rotation_z(FRAC_PI_2);
        let at = Transform::from_xyz(side * place, -0.55, out).with_rotation(turn);
        b.mesh("rod", ROD, &torus(1.5, 0.17, 8, 24), at);
    }
    b.finish()
}

/// Distance of the curtain rod's axis from the wall.
pub const ROD_REACH: f32 = 7.0;
const RINGS: usize = 20;

fn star_outline(radius: f32) -> Vec<Vec2> {
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { radius } else { radius * 0.48 };
            Vec2::from_angle(FRAC_PI_2 + TAU * i as f32 / 10.0) * r
        })
        .collect()
}

/// A forged bracket: plate on the wall, an arm, and a cup under the rod.
fn bracket(b: &mut Build, at: Vec3) {
    b.within(Transform::from_translation(at), |b| {
        b.board(
            "rod",
            ROD,
            Vec3::new(-1.3, -5.2, -0.45),
            Vec3::new(1.3, 1.6, 0.1),
            0.2,
        );
        for y in [-4.2f32, 0.6] {
            let place = on_surface(Vec3::new(0.0, y, -0.45), Vec3::NEG_Z);
            screw(b, "steel", STEEL, place, 0.45);
        }
        let points = [
            Vec3::new(0.0, -4.4, -0.3),
            Vec3::new(0.0, -4.0, -2.8),
            Vec3::new(0.0, -2.6, -5.6),
            Vec3::new(0.0, -1.35, -ROD_REACH),
        ];
        b.wire("rod", ROD, &spline(&points, 6), 0.5, 10);
        let cup = arc_path(Vec3::ZERO, 1.25, PI, TAU, 12);
        let turn = Transform::from_xyz(0.0, 0.0, -ROD_REACH)
            .with_rotation(Quat::from_rotation_y(FRAC_PI_2));
        let mesh = tube(&cup, &[0.3], 8, true);
        b.mesh("rod", ROD, &mesh, turn);
    });
}
