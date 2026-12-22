//! Wooden letter blocks: chamfered cubes with a painted frame around a recessed panel on every side. Two
//! sides carry a raised letter, the others a carved picture, a digit and another letter.

use super::geom::cage::{cage, split_rect};
use super::geom::carve::{Carved, carve, face, raised, wrap};
use super::geom::glyph::fit;
use super::geom::poly::{cw, rounded_rect};
use super::geom::shapes::backing;
use super::geom::{Face, Profile, Rng, Shape2, smooth_normals, text};
use super::pictures::Picture;
use super::toy::{Toy, density};
use crate::mesh::MeshData;
use crate::piece::Detail;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// Shares of the edge length.
const ROUND: f32 = 0.045;
const FRAME: f32 = 0.085;
const RECESS: f32 = 0.034;
const CARVING: f32 = 0.028;
/// Rows along each edge of the cube, so that it can be dented.
const EDGE_ROWS: u32 = 8;
/// Damage a block takes per unit of edge length.
const TOUGHNESS: f32 = 9.0;

/// Paints of a set of blocks, always used in pairs that stand out from each other.
const PAINTS: [[u8; 3]; 6] = [
    [196, 44, 36],
    [28, 92, 170],
    [236, 176, 32],
    [38, 132, 72],
    [226, 106, 34],
    [112, 62, 142],
];

/// A cube of the given edge length. The seed picks letters, pictures, paints and wear.
pub fn letter_block(size: f32, seed: u32, detail: Detail) -> Toy {
    let mut rng = Rng::new(seed ^ 0xB10C);
    let letter = (b'A' + rng.below(26) as u8) as char;
    block_with_letter(letter, size, seed, detail)
}

/// Like [`letter_block`], showing a given letter: for writing words.
pub fn block_with_letter(letter: char, size: f32, seed: u32, detail: Detail) -> Toy {
    let mass = size.powi(3) * density::WOOD;
    let mut toy = Toy::new(PropKind::LetterBlock, mass).tough(size * TOUGHNESS);
    // A plain cube: with cut corners each side has eight of them, physics keeps four of these for a contact, and
    // the lopsided support lets blocks in a stack creep and turn.
    toy.standing_box(Vec3::splat(size), GroundSurface::Hardwood);
    if detail.visuals() {
        add_visuals(&mut toy, letter, size, &mut Rng::new(seed));
    }
    toy
}

fn add_visuals(toy: &mut Toy, letter: char, size: f32, rng: &mut Rng) {
    let first = rng.below(PAINTS.len() as u32) as usize;
    let second = (first + 1 + rng.below(PAINTS.len() as u32 - 2) as usize) % PAINTS.len();
    let mut wood = MeshData::default();
    let mut paints = [MeshData::default(), MeshData::default()];

    let digit = char::from_digit(rng.below(9) + 1, 10).unwrap_or('1');
    let other = (b'A' + rng.below(26) as u8) as char;
    let glyph = |c: char| fit(&text(&c.to_string(), Face::Serif, 1.0), 1.0);
    let sides = [
        // Turn that carries `+Z` to the side, what is on it, whether it stands out, paint of the frame.
        (Quat::IDENTITY, glyph(letter), true, 0),
        (Quat::from_rotation_y(PI), glyph(letter), true, 0),
        (
            Quat::from_rotation_y(FRAC_PI_2),
            Picture::for_letter(letter).shapes(),
            false,
            1,
        ),
        (Quat::from_rotation_y(-FRAC_PI_2), glyph(digit), false, 1),
        (Quat::from_rotation_x(-FRAC_PI_2), glyph(other), true, 1),
        (
            Quat::from_rotation_x(FRAC_PI_2),
            Picture::for_letter(other).shapes(),
            false,
            0,
        ),
    ];
    let half = size / 2.0;
    for (turn, shapes, stands_out, paint) in sides {
        let side = side(size, &shapes, stands_out);
        let at = Transform::from_translation(Vec3::Y * half).with_rotation(turn);
        wood.append(&side.wood, at);
        paints[paint].append(&side.frame, at);
        paints[1 - paint].append(&side.figure, at);
    }
    let mut cage = cage(Vec3::splat(half), size * ROUND, 3, EDGE_ROWS);
    wear(&mut cage, half, size * 0.045, rng);
    wood.append(&cage, Transform::from_translation(Vec3::Y * half));
    let core = Vec3::splat(half - size * (RECESS + CARVING) - 0.02);
    wood.append(&backing(core), Transform::from_translation(Vec3::Y * half));

    toy.part(
        "wood",
        wood,
        Surface::new(SurfaceKind::PineRaw).seeded(rng.below(3) as u8),
    );
    for (mesh, color) in paints.into_iter().zip([PAINTS[first], PAINTS[second]]) {
        toy.part(
            "paint",
            mesh,
            Surface::tinted(SurfaceKind::PaintedWood, color),
        );
    }
}

struct SideMeshes {
    wood: MeshData,
    frame: MeshData,
    figure: MeshData,
}

/// One face of the cube, facing `+Z`, seen from the middle of the cube.
fn side(size: f32, shapes: &[Shape2], stands_out: bool) -> SideMeshes {
    let half = size / 2.0;
    let edge = half - size * ROUND;
    let inner = edge - size * FRAME;
    let recess = size * RECESS;
    let square = |h: f32, r: f32| rounded_rect(Vec2::splat(-h), Vec2::splat(h), r, 3);
    let opening = square(inner, size * 0.03);

    let mut frame = MeshData::default();
    face(
        &mut frame,
        &split_rect(Vec2::splat(edge), EDGE_ROWS),
        &[cw(opening.clone())],
        half,
        true,
    );
    // The step from the frame down to the panel, rounded at the top.
    let drop = Profile::line_with(
        &[
            Vec2::new(recess * 0.8, half - recess),
            Vec2::new(recess * 0.25, half - recess * 0.25),
            Vec2::new(0.0, half),
        ],
        1.2,
    );
    wrap(&mut frame, &cw(opening.clone()), &drop);
    let panel = super::geom::poly::offset_left(&opening, recess * 0.8);

    let figure_half = inner * 0.72;
    let shapes: Vec<Shape2> = shapes.iter().map(|s| s.map(|p| p * figure_half)).collect();
    let (wood, figure) = if stands_out {
        let mut wood = MeshData::default();
        face(&mut wood, &panel, &[], half - recess, true);
        // Just below the frame, so the block stands on its frame and not on the letter.
        let top = half - size * 0.004;
        let figure = raised(&shapes, half - recess - 0.02, top, size * 0.008);
        (wood, figure)
    } else {
        let Carved { panel, cut } = carve(&panel, &shapes, half - recess, size * CARVING, 0.35);
        (panel, cut)
    };
    SideMeshes {
        wood: upright_grain(wood),
        frame,
        figure,
    }
}

/// Moves the grain a little on every side, so no two panels of a block are the same picture.
fn upright_grain(mut mesh: MeshData) -> MeshData {
    for uv in &mut mesh.uvs {
        *uv = Vec2::new(uv.x + 7.3, uv.y);
    }
    mesh
}

/// Knocks a few dents into edges and corners.
fn wear(mesh: &mut MeshData, half: f32, reach: f32, rng: &mut Rng) {
    for _ in 0..rng.below(5) + 4 {
        let mut spot = Vec3::new(rng.sign(), rng.sign(), rng.sign()) * half;
        if rng.chance(0.7) {
            spot[rng.below(3) as usize] = rng.range(-half, half);
        }
        let (radius, depth) = (rng.range(1.0, 2.6) * reach, rng.range(0.15, 0.4) * reach);
        for p in &mut mesh.positions {
            let near = 1.0 - (p.distance_squared(spot) / (radius * radius)).min(1.0);
            if !on_face(*p, half) {
                *p -= spot.normalize_or_zero() * near * near * depth;
            }
        }
    }
    smooth_normals(mesh, |p| on_face(p, half));
}

/// Whether a vertex of the cage touches a flat side. Those stay where they are, or a gap opens.
fn on_face(p: Vec3, half: f32) -> bool {
    p.abs().max_element() > half - 1e-3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::SolidShape;
    use crate::toys::geom::analyze;

    #[test]
    fn blocks_are_closed_within_budget_and_stand_on_the_floor() {
        for seed in 0..12 {
            let toy = letter_block(8.0, seed, Detail::Full);
            let mut all = MeshData::default();
            for part in &toy.piece.parts {
                all.append(&part.mesh, part.transform);
            }
            let report = analyze(&all);
            assert!(report.triangles < 9_000, "{seed}: {}", report.triangles);
            // One or two slivers in the corners of a serif may lean the wrong way.
            assert!(report.flipped <= 3, "{seed}: {report:?}");
            assert!((report.size() - Vec3::splat(8.0)).abs().max_element() < 0.02);
            assert!(report.min.y.abs() < 1e-3);
            // The carcass has no holes: only the raised letters overlap it.
            assert_eq!(report.open_edges, 0, "{seed}: {report:?}");
        }
    }

    #[test]
    fn different_seeds_look_different_but_weigh_the_same() {
        let (a, b) = (
            letter_block(8.0, 1, Detail::Full),
            letter_block(8.0, 2, Detail::Full),
        );
        assert_eq!(a.mass, b.mass);
        let count =
            |t: &Toy| -> usize { t.piece.parts.iter().map(|p| p.mesh.triangle_count()).sum() };
        assert_ne!(count(&a), count(&b));
        // Four corners below: that is what keeps a stack still.
        let solid = &a.piece.solids[0];
        assert!(matches!(solid.shape, SolidShape::Box { half } if half == Vec3::splat(4.0)));
        assert_eq!(a.piece.solids.len(), 1);
    }
}
