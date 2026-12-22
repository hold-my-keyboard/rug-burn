//! A board game somebody left on the floor: "Around the House", a folding board with a winding path of coloured
//! squares, big enough to drive on, and its pile of cards.

use super::games::playing_card;
use super::geom::carve::{self, wrap};
use super::geom::glyph::fit;
use super::geom::poly::{rounded_rect, signed_area};
use super::geom::{Face, Profile, Rng, Shape2, text};
use super::pictures::Picture;
use super::toy::{Group, Toy};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

/// Thickness of the board.
pub const BOARD: f32 = 0.55;

/// How far print stands above the paper: too little to see, enough to never flicker.
const INK: f32 = 0.02;

/// Colours of the squares along the path.
const SQUARES: [[u8; 3]; 5] = [
    [214, 58, 52],
    [246, 190, 52],
    [64, 140, 196],
    [84, 164, 88],
    [160, 92, 162],
];

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// The way the path winds over a board of size 1, corner to corner.
fn path_point(t: f32) -> Vec2 {
    // Four lanes joined by half circles.
    const LANES: usize = 4;
    const REACH: f32 = 0.255;
    let pitch = 0.215;
    let bow = std::f32::consts::PI * pitch / 2.0;
    let lane = 2.0 * REACH;
    let total = LANES as f32 * lane + (LANES - 1) as f32 * bow;
    let mut s = t.clamp(0.0, 1.0) * total;
    for i in 0..LANES {
        let y = (i as f32 - (LANES - 1) as f32 / 2.0) * pitch;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        if s <= lane {
            return v(side * (s - REACH), y);
        }
        s -= lane;
        if i + 1 < LANES && s <= bow {
            let a = s / (pitch / 2.0) - FRAC_PI_2;
            return v(side * REACH, y + pitch / 2.0) + v(side * a.cos(), a.sin()) * pitch / 2.0;
        }
        s -= bow;
    }
    v(-REACH, ((LANES - 1) as f32 / 2.0) * pitch)
}

/// The board, `size` along both edges, lying open on the origin. It is too heavy to be pushed around: make it part
/// of the room.
pub fn game_board(size: f32, seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Cardboard, size * size * BOARD * 0.09);
    // Sloped edges for the physics, so that wheels roll onto it.
    let ring = |half: f32, y: f32| {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec3::new(x * half, y, z * half))
    };
    let mut points = ring(size / 2.0 + 0.35, 0.0).to_vec();
    points.extend(ring(size / 2.0 - 0.45, BOARD));
    toy.solid(
        SolidShape::Hull { points },
        Transform::IDENTITY,
        GroundSurface::Paper,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xB0A6);
    let half = size / 2.0;
    let gap = 0.05;
    let count = 42;
    let wide = size * 0.062;
    let point = |t: f32| path_point(t) * size;
    // Pictures stay inside their square, along the path and across it.
    let mark = (wide * 0.62).min(point(0.0).distance(point(1.0 / count as f32)) * 0.36);
    // One square: a piece of the path between two cuts.
    let square = |i: usize| -> Vec<Vec2> {
        let rows = 5;
        let at = |k: usize| (i as f32 + 0.04 + 0.92 * k as f32 / rows as f32) / count as f32;
        let edge = |k: usize, side: f32| {
            let t = at(k);
            let d = (point(t + 1e-3) - point(t - 1e-3)).normalize_or(Vec2::X);
            point(t) + v(-d.y, d.x) * side * wide
        };
        let right = (0..=rows).map(|k| edge(k, -1.0));
        let left = (0..=rows).rev().map(|k| edge(k, 1.0));
        right.chain(left).collect()
    };
    // Shapes by colour. The first and the last square carry words, some others a picture.
    let mut prints: Vec<(usize, Shape2)> = Vec::new();
    let mut marks: Vec<Shape2> = Vec::new();
    let start = (0..count).step_by(count - 1);
    for i in 0..count {
        let ring = square(i);
        let center = ring.iter().sum::<Vec2>() / ring.len() as f32;
        let color = if i == 0 || i == count - 1 {
            3
        } else {
            i % SQUARES.len()
        };
        let mut shape = Shape2::solid(ring);
        if i % 6 == 4 {
            let picture = rng.pick(&[Picture::Star, Picture::Heart, Picture::Moon, Picture::Sun]);
            let small: Vec<Shape2> = fit(&picture.shapes(), mark)
                .iter()
                .map(|s| s.map(|p| p + center))
                .filter(|s| s.holes.is_empty() && signed_area(&s.outer).abs() > 0.02)
                .collect();
            shape.holes.extend(small.iter().map(|s| s.outer.clone()));
            marks.extend(small);
        }
        prints.push((color, shape));
    }
    let word = |line: &str, at: Vec2, height: f32| -> Vec<Shape2> {
        text(line, Face::Serif, height)
            .iter()
            .map(|s| s.map(|p| p + at))
            .collect()
    };
    let mut ink = word("AROUND THE HOUSE", v(0.0, -half * 0.915), size * 0.044);
    for (i, line) in start.zip(["GO", "HOME"]) {
        let at = point((i as f32 + 0.5) / count as f32);
        let out = if i == 0 {
            v(-size * 0.105, 0.0)
        } else {
            v(-size * 0.115, 0.0)
        };
        ink.extend(word(line, at + out - v(0.0, size * 0.014), size * 0.028));
    }
    for (picture, x) in [(Picture::House, 0.80), (Picture::Key, -0.80)] {
        let shapes = fit(&picture.shapes(), size * 0.050);
        let at = v(half * x, half * 0.80);
        ink.extend(shapes.iter().map(|s| s.map(|p| p + at)));
    }
    // A frame line around everything.
    let line = |inset: f32| {
        rounded_rect(
            Vec2::splat(-half + inset),
            Vec2::splat(half - inset),
            0.6,
            4,
        )
    };
    let frame = Shape2::with_holes(line(size * 0.018), vec![line(size * 0.026)]);

    let outline = rounded_rect(Vec2::splat(-half), Vec2::splat(half), 0.35, 4);
    let flat = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    // The board folds along the middle: two halves with a dark cloth hinge between them.
    let mut paper = MeshData::default();
    carve::face(&mut paper, &outline, &[], BOARD, true);
    toy.part(
        "paper",
        paper.transformed(flat),
        Surface::tinted(SurfaceKind::CardStock, [246, 238, 214]),
    );
    let print = |shapes: &[Shape2]| -> MeshData {
        carve::stamped(shapes, BOARD - INK, BOARD + INK).transformed(flat)
    };
    for (i, color) in SQUARES.iter().enumerate() {
        let of_color = prints.iter().filter(|(c, _)| *c == i);
        let shapes: Vec<Shape2> = of_color.map(|(_, s)| s.clone()).collect();
        toy.part(
            "squares",
            print(&shapes),
            Surface::tinted(SurfaceKind::CardStock, *color),
        );
    }
    let white = print(&marks);
    toy.part(
        "marks",
        white,
        Surface::tinted(SurfaceKind::CardStock, [252, 250, 240]),
    );
    ink.push(frame);
    let dark = print(&ink);
    toy.part(
        "words",
        dark,
        Surface::tinted(SurfaceKind::CardStock, [40, 52, 76]),
    );
    // Edge and underside in blue cloth.
    let bevel = 0.06;
    let section = Profile::line_with(
        &[
            v(-bevel, 0.0),
            v(0.0, bevel),
            v(0.0, BOARD - bevel * 0.5),
            v(0.0, BOARD),
        ],
        1.0,
    );
    let mut cloth = MeshData::default();
    wrap(&mut cloth, &outline, &section);
    let under = super::geom::poly::offset_left(&outline, bevel);
    carve::face(&mut cloth, &under, &[], 0.0, false);
    let mut cloth = cloth.transformed(flat);
    let strip = crate::mesh::rounded_box(v(gap * 3.0, 0.05).extend(half + 0.02), 0.03, 1);
    cloth.append(&strip, Transform::from_xyz(0.0, BOARD - 0.035, 0.0));
    toy.part(
        "cloth",
        cloth,
        Surface::tinted(SurfaceKind::BookCover, [44, 66, 112]),
    );
    toy
}

/// A pile of cards, the upper ones slipped: loose, one body each.
pub fn card_pile(count: u32, seed: u32, detail: Detail) -> Group {
    let mut out = Group::default();
    let mut rng = Rng::new(seed ^ 0xCA2D);
    let mut y = 0.0;
    for i in 0..count {
        let card = playing_card(v(8.0, 11.5), 0.0, seed + i, detail);
        let slip = i as f32 / count.max(1) as f32;
        let at = Vec3::new(rng.bell(1.4) * slip, y, rng.bell(1.4) * slip);
        let turn = Quat::from_rotation_y(rng.bell(0.5) * slip);
        let id = out.add(card);
        out.places
            .push((id, Transform::from_translation(at).with_rotation(turn)));
        y += 0.115;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn the_board_is_closed_and_flat() {
        let toy = game_board(42.0, 1, Detail::Full);
        let mut body = MeshData::default();
        for part in &toy.piece.parts {
            let report = analyze(&part.mesh);
            println!("board {}: {report:?}", part.name);
            assert_eq!((report.flipped, report.bad_numbers), (0, 0), "{report:?}");
            assert!(report.max.y < BOARD + 0.05, "{report:?}");
            if ["paper", "cloth"].contains(&part.name) {
                body.append(&part.mesh, part.transform);
            }
        }
        let report = analyze(&body);
        assert_eq!(report.open_edges, 0, "{report:?}");
        let triangles = |p: &crate::piece::PiecePart| p.mesh.triangle_count();
        assert!(toy.piece.parts.iter().map(triangles).sum::<usize>() < 9_000);
    }

    #[test]
    fn the_path_is_evenly_spaced_and_stays_on_the_board() {
        let points: Vec<Vec2> = (0..=200).map(|i| path_point(i as f32 / 200.0)).collect();
        let step = points[0].distance(points[1]);
        for pair in points.windows(2) {
            assert!((pair[0].distance(pair[1]) - step).abs() < step * 0.05);
        }
        assert!(points.iter().all(|p| p.abs().max_element() < 0.42));
    }
}
