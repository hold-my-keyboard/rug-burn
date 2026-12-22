//! Floorboards: real planks with rounded edges, small gaps and steps, laid from wall to wall and on
//! into the closet. The collision shape is one flat box.

use super::{OVERLAP, RoomSpec, WALL_THICK};
use crate::furniture::kit::Build;
use crate::furniture::shapes::NY;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const PLANK: Surface = Surface::new(SurfaceKind::Floorboards);
const PLUG: Surface = Surface::tinted(SurfaceKind::WalnutDark, [230, 214, 200]);
/// What shows in the gaps: dirt on the subfloor.
const SUBFLOOR: Surface = Surface::tinted(SurfaceKind::PineRaw, [74, 58, 44]);

const PLANK_WIDTH: f32 = 9.0;
const PLANK_THICK: f32 = 0.8;
/// Opening between two planks.
const GAP: f32 = 0.09;
/// Rounded edge of a plank.
const EDGE: f32 = 0.16;
/// Planks lie up to this much lower than the floor's height, never higher.
const UNEVEN: f32 = 0.05;
const SHORTEST: f32 = 70.0;
const LONGEST: f32 = 165.0;

pub fn build(b: &mut Build, spec: &RoomSpec) {
    let reach = Vec3::splat(WALL_THICK).with_y(0.0);
    let (lo, hi) = (spec.min - reach, spec.max + reach);
    let back = spec.max.z + spec.closet_depth + WALL_THICK;
    let ground = GroundSurface::Hardwood;
    b.solid(
        Vec3::new(lo.x, -10.0, lo.z),
        Vec3::new(hi.x, 0.0, back),
        ground,
    );
    b.board(
        "subfloor",
        SUBFLOOR,
        Vec3::new(lo.x, -10.0, lo.z),
        Vec3::new(hi.x, -PLANK_THICK * 0.6, back),
        0.0,
    );
    if !b.visuals() {
        return;
    }
    let rows = ((back - lo.z) / PLANK_WIDTH).ceil() as i32;
    let mut last_joints: Vec<f32> = Vec::new();
    for row in 0..rows {
        let z = lo.z + row as f32 * PLANK_WIDTH;
        // In the closet the boards only run from side to side.
        let in_closet = z > spec.max.z;
        let (from, to) = if in_closet {
            (spec.closet.min.x - OVERLAP, spec.closet.max.x + OVERLAP)
        } else {
            (spec.min.x - OVERLAP, spec.max.x + OVERLAP)
        };
        last_joints = plank_row(b, z, from, to, &last_joints);
    }
}

/// One row of planks. Returns where its joints are, so the next row can keep away from them.
fn plank_row(b: &mut Build, z: f32, from: f32, to: f32, neighbours: &[f32]) -> Vec<f32> {
    let mut joints = Vec::new();
    let mut x = from - b.dice.range(0.0, LONGEST * 0.6);
    while x < to {
        let mut end = x + b.dice.range(SHORTEST, LONGEST);
        for _ in 0..6 {
            if neighbours.iter().all(|j| (j - end).abs() > 18.0) {
                break;
            }
            end += 13.0;
        }
        if to - end < SHORTEST * 0.4 {
            end = to + 1.0;
        }
        let (start, stop) = (x.max(from), end.min(to));
        if stop - start > 1.0 {
            let shade = b.shade(PLANK);
            let drop = b.dice.range(0.0, UNEVEN);
            let min = Vec3::new(start + GAP / 2.0, -PLANK_THICK - drop, z + GAP / 2.0);
            let max = Vec3::new(stop - GAP / 2.0, -drop, z + PLANK_WIDTH - GAP / 2.0);
            b.board_with("floorboards", shade, min, max, EDGE, 0, NY);
            for (edge, inward, real) in [(start, 1.0, x >= from), (stop, -1.0, end <= to)] {
                if real {
                    let at = Vec3::new(edge + inward * 1.9, -drop, z);
                    plugs(b, at);
                }
            }
        }
        joints.push(end);
        x = end;
    }
    joints
}

/// Two wooden plugs side by side over the nails at the end of a plank.
fn plugs(b: &mut Build, at: Vec3) {
    use crate::furniture::shapes::turned;
    let r = 0.42;
    // A flat disc with a rounded border, sunk to just above the plank.
    let mesh = turned(
        &[
            Vec2::new(r, -0.02),
            Vec2::new(r * 0.94, 0.012),
            Vec2::new(r * 0.8, 0.018),
            Vec2::new(0.0, 0.018),
        ],
        12,
    );
    for side in [0.26, 0.74] {
        let z = at.z + side * PLANK_WIDTH;
        b.wood("plugs", PLUG, &mesh, Transform::from_xyz(at.x, at.y, z));
    }
}
