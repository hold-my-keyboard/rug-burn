//! Pictures and posters. What they show is built from flat layers of coloured paper, like a collage, so
//! it stays sharp when a car stops in front of it.

use super::hardware::BRASS;
use super::kit::Build;
use super::motif::{LAYER, Motif};
use super::shapes::{arc, extrude, moulding, rect, sheet, turned};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

const MAT: Surface = Surface::tinted(SurfaceKind::PaperSheet, [255, 253, 246]);
const TAPE: Surface = Surface::tinted(SurfaceKind::PaperSheet, [226, 206, 150]);
const PIN: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [214, 52, 44]);

#[derive(Clone, Copy, Debug)]
pub struct PictureSpec {
    /// Outer size of the frame.
    pub size: Vec2,
    pub frame: Surface,
    pub motif: Motif,
}

impl Default for PictureSpec {
    fn default() -> Self {
        Self {
            size: Vec2::new(32.0, 42.0),
            frame: Surface::new(SurfaceKind::OakVarnish),
            motif: Motif::Rocket,
        }
    }
}

/// A picture behind a mat in a moulded frame. The origin is on the wall in the middle.
pub fn picture(spec: &PictureSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x91C7);
    let half = spec.size / 2.0;
    b.solid(
        Vec3::new(-half.x, -half.y, -2.0),
        half.extend(0.0),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return b.finish();
    }
    let wide = 2.6;
    frame(&mut b, spec.size, spec.frame, wide);
    let clear = half - Vec2::splat(wide - 0.4);
    b.board_with(
        "frame",
        spec.frame,
        Vec3::new(-clear.x, -clear.y, -0.4),
        clear.extend(0.0),
        0.0,
        1,
        0,
    );
    // The mat has a window with a sloped cut, whose core shows as a bright line.
    let border = (clear.min_element() * 0.24).max(1.6);
    let view = clear - Vec2::splat(border);
    let cut = rect(-view, view);
    b.sawn(
        "mat",
        MAT,
        &rect(-clear, clear),
        &[cut],
        0.26,
        0.1,
        1,
        Transform::from_xyz(0.0, 0.0, -0.62),
    );
    let back = extrude(&rect(-view - 0.3, view + 0.3), LAYER, 0.0, 1, Vec2::ZERO);
    let at = Transform::from_xyz(0.0, 0.0, -0.43);
    b.mesh("picture", spec.motif.background(), &back, at);
    b.within(at, |b| spec.motif.draw(b, view));
    // The nail it hangs from, just visible over the frame.
    let nail = turned(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(0.3, 0.0),
            Vec2::new(0.3, 0.12),
            Vec2::new(0.0, 0.2),
        ],
        12,
    );
    let above = Transform::from_xyz(0.0, half.y + 0.6, -0.9) * super::hardware::out_of_front();
    b.mesh("brass", BRASS, &nail, above);
    b.wire(
        "brass",
        BRASS,
        &[
            Vec3::new(0.0, half.y + 0.6, 0.0),
            Vec3::new(0.0, half.y + 0.6, -0.95),
        ],
        0.12,
        8,
    );
    b.finish()
}

/// A moulded frame around something of `size`, `wide` broad, on the wall.
pub(super) fn frame(b: &mut Build, size: Vec2, wood: Surface, wide: f32) {
    let half = size / 2.0;
    // Profile from the outer edge inwards: a round outside, a hollow, a thin gold lip.
    let mut profile = vec![Vec2::new(0.0, -0.05), Vec2::new(0.0, 1.1)];
    profile.extend(arc(Vec2::new(0.7, 1.2), 0.7, PI, FRAC_PI_2 * 0.6, 6));
    profile.extend([
        Vec2::new(1.7, 1.25),
        Vec2::new(2.2, 1.3),
        Vec2::new(2.6, 1.05),
        Vec2::new(2.6, 0.55),
        Vec2::new(2.1, -0.05),
    ]);
    let corners = [
        Vec3::new(half.x, -half.y, 0.0),
        Vec3::new(half.x, half.y, 0.0),
        Vec3::new(-half.x, half.y, 0.0),
        Vec3::new(-half.x, -half.y, 0.0),
    ];
    let offset = b.grain_offset();
    // Drawn 2.6 wide.
    let inward: Vec<Vec2> = profile
        .iter()
        .map(|p| Vec2::new(-p.x * wide / 2.6, p.y))
        .collect();
    let frame = moulding(&inward, &corners, Vec3::NEG_Z, true, offset);
    b.mesh("frame", wood, &frame, Transform::IDENTITY);
}

#[derive(Clone, Copy, Debug)]
pub struct PosterSpec {
    pub size: Vec2,
    pub motif: Motif,
    /// How far each corner has come off the wall: upper left, upper right, lower left, lower right as
    /// you look at it.
    pub curl: [f32; 4],
}

impl Default for PosterSpec {
    fn default() -> Self {
        Self {
            size: Vec2::new(50.0, 70.0),
            motif: Motif::Planets,
            curl: [0.0, 0.7, 1.6, 3.2],
        }
    }
}

/// How far a point of the paper stands off the wall: a corner rolls up along its diagonal.
fn lift(spec: &PosterSpec, p: Vec2) -> f32 {
    let half = spec.size / 2.0;
    let reach = half.min_element() * 0.42;
    let mut z = 0.1 + 0.05 * (p.x * 0.31).sin() * (p.y * 0.17).cos();
    let corners = [
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, 1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(-1.0, -1.0),
    ];
    for (corner, curl) in corners.into_iter().zip(spec.curl) {
        let away = (half * corner - p).abs();
        let into = (1.0 - (away.x + away.y) / reach).max(0.0);
        z += curl * into * into;
    }
    z
}

/// The paper with its drawing. Returns how far its upper edge stands off the wall in the middle.
pub(super) fn leaf(b: &mut Build, spec: &PosterSpec) -> f32 {
    let half = spec.size / 2.0;
    let lift = |p: Vec2| lift(spec, p);
    let page = |inset: f32, surface: Surface, out: f32, b: &mut Build| {
        let inner = half - Vec2::splat(inset);
        // Up is the first direction and right-to-left the second, so the front looks into the room.
        let mesh = sheet(36, 28, 0.04, Vec2::new(inner.y, inner.x) * 2.0, |u, v| {
            let p = Vec2::new((v - 0.5) * 2.0 * inner.x, (u - 0.5) * 2.0 * inner.y);
            Vec3::new(p.x, p.y, -lift(p) - out)
        });
        b.mesh("poster", surface, &mesh, Transform::IDENTITY);
    };
    page(0.0, MAT, 0.0, b);
    if let Some(ground) = spec.motif.ground() {
        page(1.8, ground, 0.045, b);
    }
    // Nothing in the drawings comes near a corner, where the paper is curled.
    let view = half - Vec2::splat(1.8);
    b.within(Transform::from_xyz(0.0, 0.0, -0.22), |b| {
        spec.motif.draw(b, view)
    });
    lift(Vec2::new(0.0, half.y))
}

/// A push pin standing on `y = 0`.
pub(super) fn push_pin() -> MeshData {
    turned(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(0.42, 0.0),
            Vec2::new(0.42, 0.14),
            Vec2::new(0.2, 0.24),
            Vec2::new(0.17, 0.75),
            Vec2::new(0.36, 0.95),
            Vec2::new(0.3, 1.1),
            Vec2::new(0.0, 1.14),
        ],
        14,
    )
}

/// A poster on the wall with curled corners, held by pins and tape. The origin is on the wall in the
/// middle. It has no solid: it is paper.
pub fn poster(spec: &PosterSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x9057);
    if !b.visuals() {
        return b.finish();
    }
    leaf(&mut b, spec);
    let half = spec.size / 2.0;
    let reach = half.min_element() * 0.42;
    let lift = |p: Vec2| lift(spec, p);
    // Pins where it is flat, tape where somebody gave up.
    let pin = push_pin();
    for (index, sign) in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let inset = if index == 0 { 1.0 } else { reach * 0.45 };
        let p = sign * (half - Vec2::splat(inset));
        let at = Transform::from_translation(p.extend(-lift(p) - 0.05))
            * super::hardware::out_of_front();
        b.mesh("pins", PIN, &pin, at);
    }
    let strip = extrude(
        &rect(Vec2::new(-2.4, -0.95), Vec2::new(2.4, 0.95)),
        0.04,
        0.0,
        0,
        Vec2::ZERO,
    );
    let p = Vec2::new(half.x - reach * 0.3, -half.y + reach * 0.3) * 0.98;
    let at = Transform::from_translation(p.extend(-lift(p) - 0.08))
        .with_rotation(Quat::from_rotation_z(0.72));
    b.mesh("tape", TAPE, &strip, at);
    b.finish()
}
