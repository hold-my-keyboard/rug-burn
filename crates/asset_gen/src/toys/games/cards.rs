//! Flat things: playing cards and jigsaw pieces.

use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::carve::{face, inlay};
use crate::toys::geom::poly::rounded_rect;
use crate::toys::geom::{Face, Profile, Rng, Shape2, text};
use crate::toys::pictures::Picture;
use crate::toys::toy::{Toy, density};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, TAU};

/// A playing card lying flat with its face up, slightly bent along its length by `bend` (height of the middle
/// above the ends). Cards bent upward make small ramps.
pub fn playing_card(size: Vec2, bend: f32, seed: u32, detail: Detail) -> Toy {
    let thickness = 0.10;
    let mut toy = Toy::new(PropKind::Cardboard, (size.x * size.y * 0.02).max(0.8)).tough(20.0);
    let arch = |z: f32| bend * (1.0 - (z / (size.y / 2.0)).powi(2)).max(0.0);
    let rows = if bend.abs() < 0.05 { 1 } else { 8 };
    for i in 0..rows {
        let edge = |k: u32| size.y * (k as f32 / rows as f32 - 0.5);
        let (z0, z1) = (edge(i), edge(i + 1));
        let mut points = Vec::new();
        for z in [z0, z1] {
            for x in [-size.x / 2.0, size.x / 2.0] {
                points.push(Vec3::new(x, arch(z), z));
                points.push(Vec3::new(x, arch(z) + thickness, z));
            }
        }
        toy.solid(
            SolidShape::Hull { points },
            Transform::IDENTITY,
            GroundSurface::Paper,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xCA4D);
    let red = rng.chance(0.5);
    let value = rng.pick(&["A", "2", "3", "5", "7", "9", "10", "J", "Q", "K"]);
    let picture = if red {
        rng.pick(&[Picture::Heart, Picture::Star, Picture::Fish])
    } else {
        rng.pick(&[Picture::Moon, Picture::Leaf, Picture::Rocket])
    };
    let half = size / 2.0;
    let outline = rounded_rect(-half, half, size.x * 0.05, 4);
    let label = |at: Vec2, half: f32, turned: bool, shapes: Vec<Shape2>| -> Vec<Shape2> {
        let sign = if turned { -1.0 } else { 1.0 };
        crate::toys::geom::glyph::fit(&shapes, half)
            .iter()
            .map(|s| s.map(|p| (p + at) * sign))
            .collect()
    };
    let mut print = label(Vec2::ZERO, size.x * 0.28, false, picture.shapes());
    for turned in [false, true] {
        let corner = Vec2::new(-half.x + size.x * 0.12, half.y - size.x * 0.14);
        print.extend(label(
            corner,
            size.x * 0.085,
            turned,
            text(value, Face::Serif, 1.0),
        ));
        let below = corner - Vec2::Y * size.x * 0.20;
        print.extend(label(below, size.x * 0.065, turned, picture.shapes()));
    }
    let top = inlay(&outline, &print, thickness);
    // The back: a frame and a grid of diamonds.
    let mut back = vec![Shape2::with_holes(
        rounded_rect(-half * 0.93, half * 0.93, size.x * 0.04, 3),
        vec![rounded_rect(-half * 0.86, half * 0.86, size.x * 0.03, 3)],
    )];
    let step = size.x * 0.14;
    let (columns, lines) = (5, (size.y * 0.80 / step) as i32);
    for j in 0..lines {
        for i in 0..columns {
            let at = Vec2::new(
                (i as f32 - (columns - 1) as f32 / 2.0) * step,
                (j as f32 - (lines - 1) as f32 / 2.0) * step,
            );
            let r = step * 0.38;
            back.push(Shape2::solid(vec![
                at + Vec2::new(r, 0.0),
                at + Vec2::new(0.0, r),
                at - Vec2::new(r, 0.0),
                at - Vec2::new(0.0, r),
            ]));
        }
    }
    let under = inlay(&outline, &back, 0.0);
    let mut paper = MeshData::default();
    let mut ink = MeshData::default();
    let mut pattern = MeshData::default();
    let flat = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let turned = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
    paper.append(&top.panel, flat);
    ink.append(&top.cut, flat);
    paper.append(&under.panel, turned);
    pattern.append(&under.cut, turned);
    let edge = Profile::line_with(&[Vec2::ZERO, Vec2::new(0.0, thickness)], 1.0);
    let mut side = MeshData::default();
    crate::toys::geom::carve::wrap(&mut side, &outline, &edge);
    paper.append(&side, flat);
    let mut meshes = [paper, ink, pattern];
    if rows > 1 {
        for mesh in &mut meshes {
            *mesh = crate::toys::geom::bend::along_z(mesh, size.y / 14.0, |z| {
                let slope = -2.0 * bend * z / (size.y / 2.0).powi(2);
                (arch(z), slope)
            });
        }
    }
    let [paper, ink, pattern] = meshes;
    let card = |color| Surface::tinted(SurfaceKind::CardStock, color);
    toy.part("card", paper, card([246, 244, 236]));
    let ink_color = if red { [190, 24, 34] } else { [24, 26, 34] };
    toy.part("print", ink, card(ink_color));
    let back_color = rng.pick(&[[28, 62, 140], [160, 26, 36], [24, 104, 84]]);
    toy.part("back", pattern, card(back_color));
    toy
}

/// One jigsaw piece lying flat, `size` from edge to edge without its tabs. Pieces with neighbouring grid
/// positions fit together and carry one picture.
pub fn jigsaw_piece(size: f32, column: i32, row: i32, detail: Detail) -> Toy {
    // The floor grid of the arena takes everything over 0.32 for a step, and cars drive over these.
    let thickness = size * 0.05;
    let mut toy = Toy::new(
        PropKind::Cardboard,
        (size * size * thickness * density::PAPER).max(0.8),
    )
    .tough(25.0);
    toy.standing_box(Vec3::new(size, thickness, size), GroundSurface::Cardboard);
    if !detail.visuals() {
        return toy;
    }
    let outline = jigsaw_outline(size, column, row);
    let bevel = thickness * 0.22;
    let flat = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let section = Profile::line_with(
        &[
            Vec2::ZERO,
            Vec2::new(0.0, thickness - bevel),
            Vec2::new(-bevel * 0.3, thickness - bevel * 0.3),
            Vec2::new(-bevel, thickness),
        ],
        1.0,
    );
    let mut board = MeshData::default();
    crate::toys::geom::carve::wrap(&mut board, &outline, &section);
    face(&mut board, &outline, &[], 0.0, false);
    let mut print = MeshData::default();
    let top = crate::toys::geom::poly::offset_left(&outline, bevel);
    face(&mut print, &top, &[], thickness, true);
    let shift = Vec2::new(column as f32, row as f32) * size;
    for uv in &mut print.uvs {
        *uv += shift;
    }
    toy.part("board", board.transformed(flat), SurfaceKind::Cardboard);
    let tint = [
        [86, 160, 214],
        [240, 196, 70],
        [96, 176, 96],
        [226, 112, 84],
    ];
    let color = tint[(column + row * 3).rem_euclid(4) as usize];
    toy.part(
        "print",
        print.transformed(flat),
        Surface::tinted(SurfaceKind::CardStock, color),
    );
    toy
}

/// The outline of a piece: every edge has a knob or a hole, the opposite one on the neighbour.
pub(super) fn jigsaw_outline(size: f32, column: i32, row: i32) -> Vec<Vec2> {
    let half = size / 2.0;
    // The same edge must get the same knob from both of its pieces.
    let knob = |c: i32, r: i32, vertical: bool| {
        let mut rng = Rng::new((c * 7919 + r * 104_729 + i32::from(vertical) * 13) as u32);
        (
            rng.sign(),
            rng.range(-0.05, 0.05) * size,
            rng.range(0.9, 1.1),
        )
    };
    let edges = [
        (
            Vec2::new(-half, -half),
            Vec2::X,
            knob(column, row, false),
            1.0,
        ),
        (
            Vec2::new(half, -half),
            Vec2::Y,
            knob(column + 1, row, true),
            1.0,
        ),
        (
            Vec2::new(half, half),
            Vec2::NEG_X,
            knob(column, row + 1, false),
            -1.0,
        ),
        (
            Vec2::new(-half, half),
            Vec2::NEG_Y,
            knob(column, row, true),
            -1.0,
        ),
    ];
    let mut out = Vec::new();
    for (start, along, (sign, shift, scale), way) in edges {
        // `Y` of a knob always points the same way for both pieces: up, or to the right.
        let outward = Vec2::new(along.y, -along.x) * way * -sign;
        let middle = half + shift * way;
        let r = size * 0.115 * scale;
        out.push(start);
        let neck = r * 0.72;
        let place = |x: f32, y: f32| start + along * (middle + x) + outward * y;
        out.push(place(-neck * 1.5, 0.0));
        out.push(place(-neck, r * 0.15));
        let from = 1.5 * std::f32::consts::PI - 0.62;
        for k in 0..=12 {
            let a = from - (TAU - 1.24) * k as f32 / 12.0;
            out.push(place(a.cos() * r, r * 1.28 + a.sin() * r));
        }
        out.push(place(neck, r * 0.15));
        out.push(place(neck * 1.5, 0.0));
    }
    crate::toys::geom::poly::ccw(out)
}
