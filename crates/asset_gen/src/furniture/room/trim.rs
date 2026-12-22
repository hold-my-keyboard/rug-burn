//! Skirting boards with a quarter round at their foot, the cornice under the ceiling, and the profile
//! of the casings around window, door and closet.

use super::RoomSpec;
use crate::furniture::kit::Build;
use crate::furniture::shapes::arc;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

pub const PAINTED: Surface = Surface::new(SurfaceKind::Baseboard);
const PLASTER: Surface = Surface::new(SurfaceKind::CeilingPlaster);

const SKIRTING_HEIGHT: f32 = 11.0;
const SKIRTING_THICK: f32 = 1.5;
const QUARTER_ROUND: f32 = 1.3;
/// Width of the casing around doors and windows.
pub const CASING: f32 = 8.0;
pub const CASING_THICK: f32 = 1.9;
/// How far mouldings are sunk into the wall behind them.
const SUNK: f32 = 0.3;

/// The moulded board, as (out of the wall, up).
fn skirting() -> Vec<Vec2> {
    let (t, h) = (SKIRTING_THICK, SKIRTING_HEIGHT);
    let mut out = vec![
        Vec2::new(-SUNK, 0.0),
        Vec2::new(t, 0.0),
        Vec2::new(t, h - 3.2),
        Vec2::new(t - 0.12, h - 3.05),
    ];
    // A hollow, a step, and a round nose at the top.
    out.extend(arc(Vec2::new(t - 0.12, h - 1.95), 0.85, -FRAC_PI_2, -PI, 5));
    out.push(Vec2::new(t - 0.97, h - 1.3));
    out.push(Vec2::new(t - 0.72, h - 1.3));
    out.extend(arc(Vec2::new(t - 1.12, h - 0.42), 0.4, 0.0, FRAC_PI_2, 4));
    out.push(Vec2::new(-SUNK, h));
    out
}

fn quarter_round() -> Vec<Vec2> {
    let (x, r) = (SKIRTING_THICK - 0.1, QUARTER_ROUND);
    let mut out = vec![Vec2::new(x, 0.0)];
    out.extend(arc(Vec2::new(x, 0.0), r + 0.1, 0.0, FRAC_PI_2, 7));
    out
}

/// Hangs under the ceiling: `y` is measured down from it.
fn cornice() -> Vec<Vec2> {
    let mut out = vec![
        Vec2::new(-SUNK, SUNK),
        Vec2::new(-SUNK, -10.0),
        Vec2::new(0.9, -10.0),
        Vec2::new(0.9, -9.2),
        Vec2::new(1.3, -8.9),
    ];
    out.extend(arc(Vec2::new(8.6, -8.7), 7.3, PI, FRAC_PI_2, 10));
    out.extend([
        Vec2::new(8.9, -1.0),
        Vec2::new(9.8, -1.0),
        Vec2::new(9.8, SUNK),
    ]);
    out
}

/// A casing board: `x` runs from the opening outwards, `y` out of the wall.
pub fn casing_profile() -> Vec<Vec2> {
    let (w, t) = (CASING, CASING_THICK);
    let mut out = vec![Vec2::new(-0.6, -SUNK), Vec2::new(w, -SUNK), Vec2::new(w, t)];
    out.push(Vec2::new(w - 0.35, t + 0.3));
    out.push(Vec2::new(w - 1.3, t + 0.3));
    out.push(Vec2::new(w - 1.65, t));
    out.push(Vec2::new(w - 1.9, t - 0.25));
    out.push(Vec2::new(3.1, t - 0.55));
    out.push(Vec2::new(2.8, t - 0.8));
    out.push(Vec2::new(2.5, t - 0.55));
    out.push(Vec2::new(0.6, t - 0.7));
    out.extend(arc(Vec2::new(-0.2, t - 1.1), 0.4, FRAC_PI_2, PI, 3));
    out
}

pub fn build(b: &mut Build, spec: &RoomSpec) {
    let (lo, hi) = (spec.min, spec.max);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    // Counter-clockwise seen from above, so the room is on the left of the path.
    let long = [
        at(spec.closet.max.x + CASING, 0.0, hi.z),
        at(hi.x, 0.0, hi.z),
        at(hi.x, 0.0, lo.z),
        at(lo.x, 0.0, lo.z),
        at(lo.x, 0.0, hi.z),
        at(spec.door.min.x - CASING, 0.0, hi.z),
    ];
    let short = [
        at(spec.door.max.x + CASING, 0.0, hi.z),
        at(spec.closet.min.x - CASING, 0.0, hi.z),
    ];
    for path in [&long[..], &short[..]] {
        b.trim("skirting", PAINTED, &skirting(), path, Vec3::Y, false);
        b.trim("skirting", PAINTED, &quarter_round(), path, Vec3::Y, false);
        for (from, to) in path.iter().zip(&path[1..]) {
            skirting_solid(b, *from, *to);
        }
    }
    let y = hi.y;
    let ring = [
        at(hi.x, y, hi.z),
        at(hi.x, y, lo.z),
        at(lo.x, y, lo.z),
        at(lo.x, y, hi.z),
    ];
    b.trim("cornice", PLASTER, &cornice(), &ring, Vec3::Y, true);
}

/// A box for the board and a low one for the quarter round.
fn skirting_solid(b: &mut Build, from: Vec3, to: Vec3) {
    let left = Vec3::Y.cross((to - from).normalize_or(Vec3::X));
    let wood = GroundSurface::Hardwood;
    for (out, height) in [
        (SKIRTING_THICK, SKIRTING_HEIGHT),
        (SKIRTING_THICK + QUARTER_ROUND * 0.8, QUARTER_ROUND * 0.8),
    ] {
        let corners = [from, to, from + left * out, to + left * out];
        let min = corners.iter().copied().fold(from, Vec3::min);
        let max = corners.iter().copied().fold(from, Vec3::max);
        b.solid(min, max.with_y(height), wood);
    }
}
