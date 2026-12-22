//! Electricity on the floor: the power strip, cables that cars roll over, and plugs.

use super::hardware::{STEEL, on_surface, screw};
use super::kit::Build;
use super::room::fittings::{socket, socket_outline};
use super::shapes::{cylinder, extrude_with_holes, rounded_rect, shifted, spline};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

const WHITE: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [232, 230, 222]);
const DARK: Surface = Surface::new(SurfaceKind::InteriorDark);
const LIT: Surface = Surface::tinted(SurfaceKind::ColorGlow, [255, 60, 24]);

/// Distance between two sockets of the strip.
const PITCH: f32 = 5.4;
const STRIP: Vec2 = Vec2::new(5.6, 3.4);
/// Radius of every cable.
pub const CABLE: f32 = 0.36;

/// A power strip lying on the floor along X with `sockets` sockets on top and a lit switch at the
/// `-X` end. Its cable leaves at the `+X` end, see [`strip_cable`].
pub fn power_strip(sockets: usize, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x57A1);
    let half = strip_half(sockets);
    b.solid(
        Vec3::new(-half, 0.0, -STRIP.x / 2.0),
        Vec3::new(half, STRIP.y, STRIP.x / 2.0),
        GroundSurface::HardPlastic,
    );
    if !b.visuals() {
        return b.finish();
    }
    // Things are laid out in the plane of the strip and then laid down: local `-Z` becomes up.
    let lay =
        Transform::from_xyz(0.0, STRIP.y, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    let places: Vec<f32> = (0..sockets)
        .map(|k| -half + 8.4 + k as f32 * PITCH)
        .collect();
    let mut holes: Vec<Vec<Vec2>> = places
        .iter()
        .map(|x| shifted(&turned_outline(), Vec2::new(*x, 0.0)))
        .collect();
    let switch = Vec2::new(-half + 3.4, 0.0);
    holes.push(shifted(&rounded_rect(Vec2::new(1.0, 1.5), 0.2, 2), switch));
    let shell = extrude_with_holes(
        &rounded_rect(Vec2::new(half, STRIP.x / 2.0), 1.2, 6),
        &holes,
        1.6,
        0.4,
        0,
        Vec2::ZERO,
    );
    b.mesh(
        "strip",
        WHITE,
        &shell,
        lay * Transform::from_xyz(0.0, 0.0, 0.8),
    );
    // The lower shell with a seam, and darkness behind the holes.
    b.board(
        "strip",
        WHITE,
        Vec3::new(-half + 0.08, 0.0, -STRIP.x / 2.0 + 0.08),
        Vec3::new(half - 0.08, STRIP.y - 1.68, STRIP.x / 2.0 - 0.08),
        0.35,
    );
    b.board(
        "dark",
        DARK,
        Vec3::new(-half + 1.0, STRIP.y - 1.75, -STRIP.x / 2.0 + 0.6),
        Vec3::new(half - 1.0, STRIP.y - 0.75, STRIP.x / 2.0 - 0.6),
        0.0,
    );
    for x in places {
        // Rotated by a quarter: the cables of flat plugs then leave to the side.
        let at = Transform::from_xyz(x, 0.0, 0.45).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
        socket(&mut b, "strip", WHITE, lay * at);
    }
    let rocker = Transform::from_xyz(switch.x, 0.0, 0.1).with_rotation(Quat::from_rotation_x(0.14));
    b.within(lay * rocker, |b| {
        b.board(
            "switch",
            LIT,
            Vec3::new(-0.92, -1.42, -0.35),
            Vec3::new(0.92, 1.42, 0.5),
            0.14,
        );
    });
    for x in [-half + 1.1, half - 1.1] {
        let at = on_surface(Vec3::new(x, STRIP.y, 0.0), Vec3::Y);
        screw(&mut b, "steel", STEEL, at, 0.3);
    }
    relief(&mut b, Vec3::new(half - 0.1, 1.2, 0.0), Vec3::X);
    b.finish()
}

fn strip_half(sockets: usize) -> f32 {
    (sockets as f32 * PITCH + 8.6) / 2.0
}

fn turned_outline() -> Vec<Vec2> {
    socket_outline(0.06).iter().map(|p| p.perp()).collect()
}

/// Where the cable of a strip starts: at its `+X` end.
pub fn strip_cable(sockets: usize) -> Vec3 {
    Vec3::new(strip_half(sockets) + 1.8, 1.0, 0.0)
}

/// The ribbed sleeve that keeps a cable from breaking where it leaves a housing.
fn relief(b: &mut Build, at: Vec3, along: Vec3) {
    let turn =
        Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Y, along));
    for k in 0..4 {
        let ring = cylinder(0.72 - k as f32 * 0.07, 0.34, 0.08, 14);
        b.mesh(
            "strip",
            WHITE,
            &ring,
            turn * Transform::from_xyz(0.0, k as f32 * 0.46, 0.0),
        );
    }
    let core = cylinder(0.45, 2.0, 0.05, 12);
    b.mesh("strip", WHITE, &core, turn);
}

/// A cable through these points, in world or any other coordinates. Points on the floor should be at
/// [`CABLE`] above it. Where it lies on the floor cars roll over a low ridge.
pub fn cable(points: &[Vec3], detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xCAB1);
    if points.len() < 2 {
        return b.finish();
    }
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let along = (to - from).normalize_or(Vec3::X);
        let low = from.y.max(to.y) < CABLE * 3.0;
        if !low || from.distance(to) < 0.01 {
            continue;
        }
        let side = Vec3::Y.cross(along).normalize_or(Vec3::Z);
        let ends = [from - along * CABLE, to + along * CABLE];
        let ridge = ends
            .into_iter()
            .flat_map(|p| {
                let floor = p.with_y(p.y - CABLE);
                let top = floor + Vec3::Y * CABLE * 1.9;
                [
                    floor - side * CABLE * 4.0,
                    floor + side * CABLE * 4.0,
                    top - side * CABLE,
                    top + side * CABLE,
                ]
            })
            .collect();
        b.hull(ridge, GroundSurface::Rubber);
    }
    b.wire("cable", WHITE, &spline(points, 6), CABLE, 10);
    b.finish()
}

/// The plug at the end of a cable, in a wall outlet. The origin is on the wall at the middle of the
/// socket; the cable leaves downward from [`PLUG_CABLE`].
pub fn wall_plug(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x9106);
    b.solid(
        Vec3::new(-1.2, -1.6, -3.0),
        Vec3::new(1.2, 1.3, 0.0),
        GroundSurface::HardPlastic,
    );
    b.board(
        "strip",
        WHITE,
        Vec3::new(-1.2, -1.3, -2.8),
        Vec3::new(1.2, 1.3, -0.3),
        0.5,
    );
    b.board(
        "strip",
        WHITE,
        Vec3::new(-0.95, -1.05, -0.8),
        Vec3::new(0.95, 1.05, 0.1),
        0.2,
    );
    if b.visuals() {
        relief(&mut b, Vec3::new(0.0, -1.2, -1.7), Vec3::NEG_Y);
    }
    b.finish()
}

/// Where the cable leaves a [`wall_plug`].
pub const PLUG_CABLE: Vec3 = Vec3::new(0.0, -3.0, -1.7);
