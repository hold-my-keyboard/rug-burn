//! Shoeboxes, their lids and the paper inside.

use super::{INK, flat};
use crate::mesh::MeshData;
use crate::piece::Detail;
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::carve::{face, stamped, wrap};
use crate::toys::geom::glyph::fit;
use crate::toys::geom::poly::{offset_left, rounded_rect};
use crate::toys::geom::{Face, Profile, Rng, Shape2, text};
use crate::toys::pictures::Picture;
use crate::toys::toy::Toy;
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A shoebox without its lid, standing on the origin. `size` is length (`x`), height and depth (`z`).
pub fn shoebox(size: Vec3, seed: u32, paper: bool, detail: Detail) -> Toy {
    let t = BOX_CARD;
    let surface = 2.0 * (size.x + size.z) * size.y + size.x * size.z;
    let mut toy = Toy::new(PropKind::Cardboard, surface * t * 0.05).tough(70.0);
    let ground = GroundSurface::Cardboard;
    let half = size / 2.0;
    toy.piece.add_box(
        Vec3::Y * t / 2.0,
        Vec3::new(half.x, t / 2.0, half.z),
        ground,
    );
    for side in [-1.0, 1.0] {
        toy.piece.add_box(
            Vec3::new(side * (half.x - t / 2.0), half.y, 0.0),
            Vec3::new(t / 2.0, half.y, half.z),
            ground,
        );
        toy.piece.add_box(
            Vec3::new(0.0, half.y, side * (half.z - t / 2.0)),
            Vec3::new(half.x, half.y, t / 2.0),
            ground,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x5B0E);
    let [color, print, _] = shoe_colors(seed);
    let (outside, inside) = hollow_box(Vec2::new(half.x, half.z), size.y, t);
    toy.part(
        "box",
        outside,
        Surface::tinted(SurfaceKind::BookCover, color),
    );
    toy.part("lining", inside, SurfaceKind::Cardboard);
    // A label on the short side and a sign on the long ones.
    let mut label = MeshData::default();
    let mut ink = MeshData::default();
    let end =
        Transform::from_xyz(half.x, half.y, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    let plate = Vec2::new(half.z * 0.62, half.y * 0.56);
    label.append(
        &stamped(
            &[Shape2::solid(rounded_rect(-plate, plate, 0.15, 2))],
            -0.03,
            0.035,
        ),
        end,
    );
    let mut lines: Vec<Shape2> = Vec::new();
    let number = format!("{}", 2 + rng.below(7));
    lines.extend(
        fit(&text(&number, Face::Sans, 1.0), plate.y * 0.62)
            .iter()
            .map(|s| s.map(|p| p + Vec2::new(plate.x * 0.55, 0.0))),
    );
    // A bar code: thick and thin lines.
    let mut x = -plate.x * 0.82;
    while x < plate.x * 0.12 {
        let w = rng.range(0.05, 0.16);
        lines.push(Shape2::solid(vec![
            Vec2::new(x, -plate.y * 0.62),
            Vec2::new(x + w, -plate.y * 0.62),
            Vec2::new(x + w, plate.y * 0.62),
            Vec2::new(x, plate.y * 0.62),
        ]));
        x += w + rng.range(0.07, 0.18);
    }
    ink.append(&stamped(&lines, 0.02, 0.06), end);
    let mut sign = MeshData::default();
    for side in [0.0, PI] {
        let turn = Quat::from_rotation_y(side);
        let at = Transform::from_translation(turn * Vec3::new(0.0, half.y * 0.9, half.z))
            .with_rotation(turn);
        sign.append(&stamped(&shoe_sign(seed, half.y * 0.5), -0.03, 0.03), at);
    }
    toy.part(
        "label",
        label,
        Surface::tinted(SurfaceKind::BookCover, [246, 246, 242]),
    );
    toy.part("ink", ink, INK);
    toy.part("sign", sign, Surface::tinted(SurfaceKind::BookCover, print));
    if paper {
        let tissue = tissue_paper(Vec2::new(half.x - t, half.z - t), size.y, seed);
        toy.part(
            "tissue",
            tissue,
            Surface::tinted(SurfaceKind::PaperSheet, [250, 250, 250]),
        );
    }
    toy
}

/// Thickness of the card that boxes for shoes are made of.
const BOX_CARD: f32 = 0.24;
/// Height of the rim of a lid.
const LID_RIM: f32 = 3.0;

/// The lid of a [`shoebox`] of the same size and seed, lying open side down on the origin.
pub fn shoebox_lid(size: Vec3, seed: u32, detail: Detail) -> Toy {
    let t = BOX_CARD;
    let half = Vec3::new(
        size.x / 2.0 + t + 0.08,
        LID_RIM / 2.0,
        size.z / 2.0 + t + 0.08,
    );
    let area = 4.0 * half.x * half.z + 4.0 * (half.x + half.z) * LID_RIM;
    let mut toy = Toy::new(PropKind::Cardboard, area * t * 0.05).tough(45.0);
    let ground = GroundSurface::Cardboard;
    toy.piece.add_box(
        Vec3::Y * (LID_RIM - t / 2.0),
        Vec3::new(half.x, t / 2.0, half.z),
        ground,
    );
    for side in [-1.0, 1.0] {
        toy.piece.add_box(
            Vec3::new(side * (half.x - t / 2.0), half.y, 0.0),
            Vec3::new(t / 2.0, half.y, half.z),
            ground,
        );
        toy.piece.add_box(
            Vec3::new(0.0, half.y, side * (half.z - t / 2.0)),
            Vec3::new(half.x, half.y, t / 2.0),
            ground,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let [side, print, lid] = shoe_colors(seed);
    let print = if print == lid { side } else { print };
    let (outside, inside) = hollow_box(Vec2::new(half.x, half.z), LID_RIM, t);
    // The box is built open side up.
    let over = Transform::from_xyz(0.0, LID_RIM, 0.0).with_rotation(Quat::from_rotation_x(PI));
    toy.part(
        "lid",
        outside.transformed(over),
        Surface::tinted(SurfaceKind::BookCover, lid),
    );
    toy.part("lining", inside.transformed(over), SurfaceKind::Cardboard);
    let top = Transform::from_xyz(0.0, LID_RIM, 0.0) * flat();
    let sign = stamped(&shoe_sign(seed, half.z * 0.5), -0.03, 0.03);
    toy.part(
        "sign",
        sign.transformed(top),
        Surface::tinted(SurfaceKind::BookCover, print),
    );
    toy
}

/// Box, print and lid.
fn shoe_colors(seed: u32) -> [[u8; 3]; 3] {
    const SETS: [[[u8; 3]; 3]; 4] = [
        [[222, 104, 40], [250, 244, 230], [40, 44, 54]],
        [[34, 96, 122], [246, 226, 150], [232, 226, 210]],
        [[232, 226, 212], [184, 40, 44], [184, 40, 44]],
        [[62, 60, 68], [180, 226, 70], [62, 60, 68]],
    ];
    SETS[seed as usize % SETS.len()]
}

/// The invented mark of a shoe maker: a picture and a name.
fn shoe_sign(seed: u32, height: f32) -> Vec<Shape2> {
    let (picture, name) = [
        (Picture::Zigzag, "SPROING"),
        (Picture::Leaf, "PUDDLES"),
        (Picture::Star, "HOPPER"),
        (Picture::Moon, "TIPTOE"),
    ][seed as usize % 4];
    let mut out: Vec<Shape2> = fit(&picture.shapes(), height * 0.55)
        .iter()
        .map(|s| s.map(|p| p - Vec2::new(height * 2.6, 0.0)))
        .collect();
    out.extend(
        text(name, Face::Sans, height * 0.8)
            .iter()
            .map(|s| s.map(|p| p + Vec2::new(height * 0.7, -height * 0.4))),
    );
    out
}

/// A box open at the top, standing on `y = 0`: outside with the rim, and inside.
fn hollow_box(half: Vec2, height: f32, wall: f32) -> (MeshData, MeshData) {
    let outline = rounded_rect(-half, half, wall * 1.15, 2);
    let edge = 0.05;
    let outer = Profile::line_with(
        &[
            Vec2::new(-edge, 0.0),
            Vec2::new(0.0, edge),
            Vec2::new(0.0, height - edge),
            Vec2::new(-edge, height),
            Vec2::new(-wall + edge, height),
            Vec2::new(-wall, height - edge),
        ],
        1.0,
    );
    let inner = Profile::line_with(
        &[Vec2::new(-wall, height - edge), Vec2::new(-wall, wall)],
        1.0,
    );
    let (mut outside, mut inside) = (MeshData::default(), MeshData::default());
    wrap(&mut outside, &outline, &outer);
    face(&mut outside, &offset_left(&outline, edge), &[], 0.0, false);
    wrap(&mut inside, &outline, &inner);
    face(&mut inside, &offset_left(&outline, wall), &[], wall, true);
    let up = flat();
    (outside.transformed(up), inside.transformed(up))
}

/// Crumpled paper that fills the lower half of a box and hangs over one side.
fn tissue_paper(half: Vec2, height: f32, seed: u32) -> MeshData {
    let mut rng = Rng::new(seed ^ 0x7155);
    let folds: Vec<(Vec2, f32, f32)> = (0..16)
        .map(|_| {
            let d = Vec2::from_angle(rng.range(0.0, TAU));
            (
                d * rng.range(0.4, 1.5),
                rng.range(0.0, TAU),
                rng.range(0.12, 0.6),
            )
        })
        .collect();
    let (columns, rows) = (44u32, 28u32);
    let surface = |i: u32, j: u32| {
        let (u, v) = (
            i as f32 / columns as f32 * 2.0 - 1.0,
            j as f32 / rows as f32 * 2.0 - 1.0,
        );
        let p = Vec2::new(u, v) * half * 0.985;
        // Sharp creases: folded waves.
        let crumple: f32 = folds
            .iter()
            .map(|(k, phase, size)| ((p.dot(*k) + phase).sin().abs() * 2.0 - 1.0) * size)
            .sum();
        // Pressed down in the middle where the shoes were.
        let edge = u.abs().max(v.abs()).powi(4);
        let y = height * (0.22 + 0.42 * edge) + crumple * 0.42;
        Vec3::new(p.x, y.clamp(BOX_CARD + 0.1, height - 0.4), p.y)
    };
    let mut out = MeshData::default();
    for (lift, up) in [(0.05, true), (0.0, false)] {
        let base = out.positions.len() as u32;
        for j in 0..=rows {
            for i in 0..=columns {
                let p = surface(i, j) + Vec3::Y * lift;
                let dx = surface((i + 1).min(columns), j) - surface(i.saturating_sub(1), j);
                let dz = surface(i, (j + 1).min(rows)) - surface(i, j.saturating_sub(1));
                let n = dz.cross(dx).normalize_or(Vec3::Y);
                out.vertex(p, if up { n } else { -n }, Vec2::new(p.x, p.z));
            }
        }
        let row = columns + 1;
        for j in 0..rows {
            for i in 0..columns {
                let a = base + j * row + i;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                if up {
                    out.triangle(a, d, c);
                    out.triangle(a, c, b);
                } else {
                    out.triangle(a, c, d);
                    out.triangle(a, b, c);
                }
            }
        }
    }
    // Close the thin rim between the two layers.
    let row = columns + 1;
    let under = row * (rows + 1);
    let mut rim: Vec<u32> = (0..columns).collect();
    rim.extend((0..rows).map(|j| j * row + columns));
    rim.extend((0..columns).map(|i| rows * row + columns - i));
    rim.extend((0..rows).map(|j| (rows - j) * row));
    for k in 0..rim.len() {
        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
        let corners = [a, b, b + under, a + under].map(|i| out.positions[i as usize]);
        out.quad(corners, corners.map(|p| Vec2::new(p.x + p.z, p.y)));
    }
    out
}
