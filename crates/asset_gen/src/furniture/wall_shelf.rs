//! A small shelf on iron brackets, and the trophy that belongs on it.

use super::hardware::{BRASS, STEEL, on_surface, screw};
use super::kit::Build;
use super::shapes::{arc_path, extrude, rounded_rect, smooth, spline, tube, turned};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, TAU};

const PINE: Surface = Surface::tinted(SurfaceKind::PineRaw, [250, 226, 188]);
const IRON: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [58, 62, 74]);
const WALNUT: Surface = Surface::new(SurfaceKind::WalnutDark);

const BOARD: f32 = 2.2;

/// A shelf `size.x` long and `size.y` deep. The origin is on the wall at the middle of its top face, so
/// what stands on it has `y = 0`.
pub fn wall_shelf(size: Vec2, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x5E1F);
    let half = size.x / 2.0;
    let v = Vec3::new;
    b.block(
        "shelf",
        PINE,
        v(-half, -BOARD, -size.y),
        v(half, 0.0, -0.05),
        0.3,
        GroundSurface::Hardwood,
    );
    for x in [-half + 9.0, half - 9.0] {
        let low = -size.y * 0.8;
        b.solid(
            v(x - 0.5, low, -1.0),
            v(x + 0.5, -BOARD, 0.0),
            GroundSurface::Metal,
        );
        if !b.visuals() {
            continue;
        }
        b.board(
            "iron",
            IRON,
            v(x - 1.2, low - 1.0, -0.4),
            v(x + 1.2, -BOARD, 0.0),
            0.12,
        );
        b.board(
            "iron",
            IRON,
            v(x - 1.2, -BOARD - 0.4, -size.y + 1.6),
            v(x + 1.2, -BOARD + 0.02, 0.0),
            0.12,
        );
        // A scroll between the two arms.
        let mut path: Vec<Vec3> = arc_path(Vec3::ZERO, 1.7, -0.4, TAU * 0.8, 18);
        for (k, p) in path.iter_mut().enumerate() {
            *p *= 0.45 + 0.55 * k as f32 / 18.0;
        }
        let turn = Transform::from_xyz(x, -BOARD - 2.7, -3.0)
            .with_rotation(Quat::from_rotation_y(FRAC_PI_2));
        b.mesh("iron", IRON, &tube(&path, &[0.26], 8, true), turn);
        let brace = [
            v(x, low, -0.4),
            v(x, low * 0.72, -2.6),
            v(x, -BOARD - 2.6, -size.y * 0.62),
            v(x, -BOARD - 0.3, -size.y + 2.4),
        ];
        b.wire("iron", IRON, &spline(&brace, 7), 0.36, 9);
        for y in [low + 0.4, -BOARD - 1.6] {
            screw(
                &mut b,
                "steel",
                STEEL,
                on_surface(v(x, y, -0.4), Vec3::NEG_Z),
                0.45,
            );
        }
    }
    b.finish()
}

/// A gold cup with two handles on a walnut base, 21 high.
pub fn trophy(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x7807);
    let metal = GroundSurface::Metal;
    b.solid(
        Vec3::new(-4.2, 0.0, -4.2),
        Vec3::new(4.2, 5.0, 4.2),
        GroundSurface::Hardwood,
    );
    b.solid_cylinder(Vec3::Y * 5.0, 1.6, 5.0, metal);
    b.solid_cylinder(Vec3::Y * 10.0, 4.8, 11.0, metal);
    if !b.visuals() {
        return b.finish();
    }
    b.board(
        "base",
        WALNUT,
        Vec3::new(-4.2, 0.0, -4.2),
        Vec3::new(4.2, 1.6, 4.2),
        0.35,
    );
    b.board(
        "base",
        WALNUT,
        Vec3::new(-3.4, 1.5, -3.4),
        Vec3::new(3.4, 5.0, 3.4),
        0.3,
    );
    let plate = extrude(
        &rounded_rect(Vec2::new(2.4, 0.95), 0.2, 3),
        0.16,
        0.05,
        0,
        Vec2::ZERO,
    );
    b.mesh("gold", BRASS, &plate, Transform::from_xyz(0.0, 3.2, -3.45));
    for x in [-2.05f32, 2.05] {
        screw(
            &mut b,
            "gold",
            BRASS,
            Transform::from_xyz(x, 3.2, -3.52),
            0.16,
        );
    }
    // The cup is hollow: its profile runs from the inside bottom over the lip and down to the foot,
    // which makes it closed with the inside facing in.
    let outside = [
        Vec2::new(2.7, 5.0),
        Vec2::new(2.7, 5.0),
        Vec2::new(2.5, 5.6),
        Vec2::new(1.1, 6.4),
        Vec2::new(0.62, 7.6),
        Vec2::new(0.62, 7.6),
        Vec2::new(1.25, 8.1),
        Vec2::new(0.62, 8.6),
        Vec2::new(0.62, 8.6),
        Vec2::new(0.7, 9.4),
        Vec2::new(2.6, 10.6),
        Vec2::new(4.0, 13.2),
        Vec2::new(4.35, 16.6),
        Vec2::new(4.7, 20.2),
        Vec2::new(5.05, 20.9),
        Vec2::new(4.95, 21.1),
    ];
    let inside = [
        Vec2::new(4.6, 20.7),
        Vec2::new(4.15, 16.6),
        Vec2::new(3.8, 13.3),
        Vec2::new(2.4, 10.95),
        Vec2::new(0.0, 10.4),
    ];
    let mut profile = vec![Vec2::new(0.0, 5.0)];
    profile.extend(smooth(&outside, 4));
    profile.extend(smooth(&inside, 4));
    b.mesh("gold", BRASS, &turned(&profile, 56), Transform::IDENTITY);
    for side in [-1.0f32, 1.0] {
        let handle = [
            Vec3::new(side * 4.45, 18.6, 0.0),
            Vec3::new(side * 6.6, 19.4, 0.0),
            Vec3::new(side * 7.7, 17.2, 0.0),
            Vec3::new(side * 6.6, 14.4, 0.0),
            Vec3::new(side * 3.7, 12.6, 0.0),
        ];
        let path = spline(&handle, 8);
        let last = (path.len() - 1) as f32;
        let radii: Vec<f32> = (0..path.len())
            .map(|k| 0.26 + 0.2 * (k as f32 / last * std::f32::consts::PI).sin().max(0.0))
            .collect();
        b.mesh(
            "gold",
            BRASS,
            &tube(&path, &radii, 10, true),
            Transform::IDENTITY,
        );
    }
    let star: Vec<Vec2> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 1.7 } else { 0.72 };
            Vec2::from_angle(FRAC_PI_2 + TAU * i as f32 / 10.0) * r
        })
        .collect();
    let badge = extrude(&star, 0.7, 0.2, 0, Vec2::ZERO);
    b.mesh(
        "gold",
        BRASS,
        &badge,
        Transform::from_xyz(0.0, 16.4, -4.35).with_rotation(Quat::from_rotation_x(-0.1)),
    );
    b.finish()
}
