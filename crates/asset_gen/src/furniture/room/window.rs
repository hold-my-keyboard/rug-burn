//! A double-hung window: lining, casing, stool and apron, two sashes with muntins and glass, a brass
//! latch and lifts.

use super::OVERLAP;
use super::trim::{CASING, CASING_THICK, PAINTED, casing_profile};
use crate::furniture::hardware::{BRASS, on_surface, screw};
use crate::furniture::kit::Build;
use crate::furniture::shapes::{arc, cylinder, moulding, rect, rounded_rect, smooth, turned};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::PI;

const SASH: Surface = Surface::tinted(SurfaceKind::PaintedWood, [240, 238, 231]);
const GLASS: Surface = Surface::new(SurfaceKind::WindowGlass);

/// Boards that line the hole in the wall.
const LINING: f32 = 2.0;
/// Top of the inner sill over the lower edge of the hole.
const STOOL_TOP: f32 = 1.6;
const STOOL_THICK: f32 = 2.8;
/// How far the sill stands out into the room.
const STOOL_REACH: f32 = 7.0;
/// Height of the board below it.
const APRON: f32 = 8.0;
const SASH_THICK: f32 = 3.0;
/// Depth of the inner sash behind the wall's face.
const INNER_SASH: f32 = 5.4;

/// A window for a hole of `size` in a wall `wall` thick. The origin is the middle of the hole on the
/// wall's inner face. The sill can be driven on.
pub fn window(size: Vec2, wall: f32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x71D0_0033);
    let half = size / 2.0;
    let v = Vec3::new;
    let deep = wall + 0.6;
    // Lining, sunk into the wall so no light gets past it.
    let (sunk, inner) = (
        half + Vec2::splat(OVERLAP / 4.0),
        half - Vec2::splat(LINING),
    );
    for side in [-1.0f32, 1.0] {
        let (x0, x1) = (
            (side * inner.x).min(side * sunk.x),
            (side * inner.x).max(side * sunk.x),
        );
        b.board(
            "trim",
            PAINTED,
            v(x0, -sunk.y, -0.15),
            v(x1, sunk.y, deep),
            0.12,
        );
    }
    b.board(
        "trim",
        PAINTED,
        v(-sunk.x, inner.y, -0.12),
        v(sunk.x, sunk.y, deep - 0.05),
        0.12,
    );

    stool(&mut b, half, deep);
    casing(&mut b, half);
    sashes(&mut b, inner, -half.y + STOOL_TOP, wall);

    // The stops that keep the inner sash in its track.
    for side in [-1.0f32, 1.0] {
        let x = side * (inner.x - 0.55);
        b.board(
            "trim",
            PAINTED,
            v(x - 0.65, -half.y + STOOL_TOP - 0.1, INNER_SASH - 1.35),
            v(x + 0.65, inner.y + 0.1, INNER_SASH - 0.12),
            0.3,
        );
    }
    // Closed window: a wall for everything that moves.
    b.solid(
        v(-half.x, -half.y, INNER_SASH),
        v(half.x, half.y, wall),
        GroundSurface::Glass,
    );
    frame(&mut b, half);
    b.finish()
}

/// What of the lining, the casing and the apron stands out stops cars too: they drive on the sill and fly
/// past below it.
fn frame(b: &mut Build, half: Vec2) {
    let v = Vec3::new;
    let wood = GroundSurface::Hardwood;
    let top = -half.y + STOOL_TOP;
    let (inner, reach) = (half.x - LINING, half.x + CASING);
    for side in [-1.0f32, 1.0] {
        // The lining inside the hole and the casing around it.
        for (far, near_room, deep) in [(half.x, 0.0, INNER_SASH), (reach - 1.3, -CASING_THICK, 0.0)]
        {
            let (a, c) = (side * inner, side * far);
            b.solid(v(a.min(c), top, near_room), v(a.max(c), half.y, deep), wood);
        }
    }
    let below = top - STOOL_THICK;
    b.solid(v(-reach, below - APRON, -1.4), v(reach, below, 0.0), wood);
}

/// The inner sill with its round nose, running past the casing, and the apron below it.
fn stool(b: &mut Build, half: Vec2, deep: f32) {
    let top = -half.y + STOOL_TOP;
    let wide = half.x + CASING + 3.0;
    let v = Vec3::new;
    // The nose: one long board in front of the wall, cut around the lining.
    let nose = (v(-wide, top - STOOL_THICK, -STOOL_REACH), v(wide, top, 0.2));
    b.board("trim", PAINTED, nose.0, nose.1, 1.1);
    b.board_with(
        "trim",
        PAINTED,
        v(-half.x - 1.0, top - STOOL_THICK + 0.02, -1.6),
        v(half.x + 1.0, top - 0.01, deep + 3.0),
        0.2,
        0,
        0,
    );
    b.solid(nose.0, nose.1, GroundSurface::Hardwood);
    b.solid(
        v(-half.x, top - STOOL_THICK, 0.0),
        v(half.x, top, INNER_SASH + 1.0),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return;
    }
    // Apron: a flat board with a bead along its lower edge.
    let mut profile = vec![
        Vec2::new(-0.3, 0.2),
        Vec2::new(-0.3, -APRON),
        Vec2::new(0.8, -APRON),
    ];
    profile.extend(arc(Vec2::new(0.9, -7.3), 0.6, -PI / 2.0, PI / 2.0, 6));
    profile.push(Vec2::new(1.3, -6.5));
    profile.push(Vec2::new(1.3, 0.2));
    let y = top - STOOL_THICK;
    let reach = half.x + CASING;
    // Seen from the room the path runs from right to left, so the profile points at the viewer.
    let path = [v(-reach, y, 0.0), v(reach, y, 0.0)];
    let mesh = moulding(
        &mirror(&profile),
        &path,
        Vec3::Y,
        false,
        Vec2::new(0.0, 31.0),
    );
    b.mesh("trim", PAINTED, &mesh, Transform::IDENTITY);
}

fn mirror(profile: &[Vec2]) -> Vec<Vec2> {
    profile.iter().map(|p| Vec2::new(-p.x, p.y)).collect()
}

/// The moulded frame on the wall: up one side, across, and down the other.
fn casing(b: &mut Build, half: Vec2) {
    let reveal = 0.7 - LINING;
    let (x, y) = (half.x + reveal, half.y + reveal);
    let foot = -half.y + STOOL_TOP - 0.05;
    let path = [
        Vec3::new(x, foot, 0.0),
        Vec3::new(x, y, 0.0),
        Vec3::new(-x, y, 0.0),
        Vec3::new(-x, foot, 0.0),
    ];
    b.trim(
        "trim",
        PAINTED,
        &casing_profile(),
        &path,
        Vec3::NEG_Z,
        false,
    );
}

/// Two sashes that overlap in the middle: the lower one inside, the upper one outside.
fn sashes(b: &mut Build, inner: Vec2, low: f32, wall: f32) {
    let gap = 0.08;
    let half_width = inner.x - gap;
    let middle = (low + inner.y) / 2.0;
    let outer_sash = INNER_SASH + SASH_THICK + 0.12;
    debug_assert!(
        outer_sash + SASH_THICK < wall,
        "the wall is too thin for two sashes"
    );
    for (y0, y1, z, rails) in [
        (low + 0.05, middle + 1.7, INNER_SASH, (7.6, 3.4)),
        (middle - 1.7, inner.y - gap, outer_sash, (3.4, 5.2)),
    ] {
        let height = y1 - y0;
        let at = Transform::from_xyz(0.0, y0, z + SASH_THICK / 2.0);
        let stile = 5.0;
        let bar = 2.0;
        let (columns, rows) = (3, 2);
        let clear = Vec2::new(
            2.0 * half_width - 2.0 * stile - (columns - 1) as f32 * bar,
            height - rails.0 - rails.1 - (rows - 1) as f32 * bar,
        ) / Vec2::new(columns as f32, rows as f32);
        let mut panes = Vec::new();
        for i in 0..columns {
            for j in 0..rows {
                let corner = Vec2::new(
                    -half_width + stile + i as f32 * (clear.x + bar),
                    rails.0 + j as f32 * (clear.y + bar),
                );
                panes.push(rect(corner, corner + clear));
            }
        }
        let frame = rect(Vec2::new(-half_width, 0.0), Vec2::new(half_width, height));
        b.sawn("sashes", SASH, &frame, &panes, SASH_THICK, 0.55, 1, at);
        b.board_with(
            "glass",
            GLASS,
            Vec3::new(-half_width + stile - 0.4, y0 + rails.0 - 0.4, z + 1.35),
            Vec3::new(half_width - stile + 0.4, y1 - rails.1 + 0.4, z + 1.65),
            0.0,
            1,
            0,
        );
    }
    latch(b, middle + 1.7);
    // Two finger lifts on the lower rail.
    for x in [-half_width * 0.45, half_width * 0.45] {
        lift(b, Vec3::new(x, low + 4.2, INNER_SASH));
    }
}

/// The crescent latch on top of the meeting rail.
fn latch(b: &mut Build, top: f32) {
    if !b.visuals() {
        return;
    }
    let z = INNER_SASH + SASH_THICK / 2.0;
    let base =
        Transform::from_xyz(0.0, top + 0.12, z).with_rotation(Quat::from_rotation_x(-PI / 2.0));
    let outline = rounded_rect(Vec2::new(3.4, 1.15), 0.7, 4);
    b.sawn("brass", BRASS, &outline, &[], 0.26, 0.08, 0, base);
    for x in [-2.7f32, 2.7] {
        let at = on_surface(Vec3::new(x, top + 0.24, z), Vec3::Y);
        screw(b, "brass", BRASS, at, 0.34);
    }
    b.mesh(
        "brass",
        BRASS,
        &cylinder(0.95, 0.8, 0.12, 20),
        Transform::from_xyz(0.0, top + 0.2, z),
    );
    // The cam: a crescent that reaches over to the outer sash, and the thumb lever.
    let mut cam = arc(Vec2::ZERO, 2.3, -0.2, PI + 0.2, 14);
    cam.extend(arc(Vec2::new(0.0, -0.5), 1.35, PI, 0.0, 10));
    let turn = Transform::from_xyz(0.0, top + 0.62, z)
        .with_rotation(Quat::from_rotation_x(PI / 2.0) * Quat::from_rotation_z(0.3));
    b.sawn("brass", BRASS, &cam, &[], 0.34, 0.1, 0, turn);
    let lever = smooth(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(0.42, 0.1),
            Vec2::new(0.3, 1.0),
            Vec2::new(0.34, 2.0),
            Vec2::new(0.52, 2.7),
            Vec2::new(0.3, 3.1),
            Vec2::new(0.0, 3.15),
        ],
        2,
    );
    let point = Transform::from_xyz(0.4, top + 0.8, z)
        .with_rotation(Quat::from_rotation_z(-PI / 2.0 + 0.35));
    b.mesh("brass", BRASS, &turned(&lever, 12), point);
}

/// A hooked finger lift, screwed to the front of the lower rail.
fn lift(b: &mut Build, at: Vec3) {
    let front = Transform::from_translation(at);
    let plate = rounded_rect(Vec2::new(2.6, 1.0), 0.45, 4);
    let on = front * Transform::from_xyz(0.0, 0.0, -0.1);
    b.sawn("brass", BRASS, &plate, &[], 0.24, 0.07, 0, on);
    let hook = front * Transform::from_xyz(0.0, 0.75, -0.75);
    b.within(hook, |b| {
        b.board(
            "brass",
            BRASS,
            Vec3::new(-1.5, -0.14, -0.7),
            Vec3::new(1.5, 0.14, 0.7),
            0.13,
        );
        b.board(
            "brass",
            BRASS,
            Vec3::new(-1.5, 0.0, -0.72),
            Vec3::new(1.5, 0.75, -0.46),
            0.12,
        );
    });
    for x in [-2.0f32, 2.0] {
        screw(
            b,
            "brass",
            BRASS,
            front * Transform::from_xyz(x, -0.3, -0.21),
            0.3,
        );
    }
}
