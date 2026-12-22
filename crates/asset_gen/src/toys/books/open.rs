//! Books that lie open: a ramp on its face and a notebook with a wire binding.

use super::{COVERS, FOIL, OVERHANG, TITLES};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::carve::stamped;
use crate::toys::geom::glyph::fit;
use crate::toys::geom::poly::{circle, rounded_rect};
use crate::toys::geom::shapes::extrude;
use crate::toys::geom::{Face, Rng, Shape2, rounded_corners, text};
use crate::toys::pictures::Picture;
use crate::toys::stationery::wire;
use crate::toys::toy::{Toy, density};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// An open book lying on its face, spine up: a ramp from both sides. `width` is along the spine (`x`), `reach`
/// the length of each ramp (along `z`), `height` the top of the spine.
pub fn open_book(width: f32, reach: f32, height: f32, seed: u32, detail: Detail) -> Toy {
    let mass = width * reach * 1.6 * 2.0 * density::PAPER;
    let mut toy = Toy::new(PropKind::Book, mass);
    let v = Vec2::new;
    let slope = height / reach;
    // A rounded ridge instead of a sharp one.
    let ridge = |inside: f32| -> Vec<Vec2> {
        (0..=12)
            .map(|k| {
                let x = -1.6 + 3.2 * k as f32 / 12.0;
                let fall = slope * (x * x / 3.2 + 0.8);
                v(x, height - fall + slope * 0.8 - inside)
            })
            .collect()
    };
    let outer = ridge(0.0);
    let half = width / 2.0;
    let mut points = Vec::new();
    for x in [-half, half] {
        points.extend(outer.iter().map(|p| Vec3::new(x, p.y, p.x)));
        points.extend([-reach, reach].map(|z| Vec3::new(x, 0.0, z)));
        points.extend([-reach, reach].map(|z| Vec3::new(x, 0.16, z)));
    }
    toy.solid(
        SolidShape::Hull { points },
        Transform::IDENTITY,
        GroundSurface::Paper,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x0BE2);
    let [cover, print, second] = COVERS[rng.below(COVERS.len() as u32) as usize];
    let title = TITLES[rng.below(TITLES.len() as u32) as usize];
    let t = 0.26;
    // Cover: seen from the side, `x` of the drawing is `z`.
    let mut ring: Vec<(Vec2, f32)> = vec![(v(reach, 0.0), 0.05), (v(reach, 0.17), 0.05)];
    ring.extend(outer.iter().rev().map(|p| (*p, 0.0)));
    ring.extend([(v(-reach, 0.17), 0.05), (v(-reach, 0.0), 0.05)]);
    let inner = ridge(t);
    let foot = reach - t / slope * 0.9;
    ring.push((v(-foot, 0.0), 0.0));
    ring.extend(inner.iter().map(|p| (*p, 0.0)));
    ring.push((v(foot, 0.0), 0.0));
    let outline = rounded_corners(&ring, true, 2);
    // `X` of the drawing to `Z`, its thickness to `-X`.
    let side = Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2));
    let case = extrude(&outline, &[], -half, half, 0.035, 0.035, 2).transformed(side);
    let colored = |c| Surface::tinted(SurfaceKind::BookCover, c);
    toy.part("cover", case, colored(cover));

    // Two blocks of pages that follow the boards and hang through a little, and some loose sheets.
    let roof = |x: f32| height - slope * x.abs().max(0.8) - t - 0.02;
    let mut pages = MeshData::default();
    let block = |out: &mut MeshData, side_sign: f32, from: f32, to: f32, sag: f32| {
        let steps = 12;
        let end = foot - 0.9;
        let mut ring = Vec::new();
        for k in 0..=steps {
            let x = 0.25 + (end - 0.25) * k as f32 / steps as f32;
            let droop = sag * (x / end * PI * 0.5).sin().powi(2);
            ring.push(v(x * side_sign, (roof(x) - from - droop * 0.4).max(0.03)));
        }
        for k in (0..=steps).rev() {
            let x = 0.25 + (end - 0.25) * k as f32 / steps as f32;
            let droop = sag * (x / end * PI * 0.5).sin().powi(2);
            ring.push(v(x * side_sign, (roof(x) - to - droop).max(0.02)));
        }
        ring.dedup_by(|a, b| a.distance(*b) < 0.015);
        let half = half - OVERHANG;
        out.append(&extrude(&ring, &[], -half, half, 0.0, 0.0, 1), side);
    };
    let thick = (height * 0.30).min(1.4);
    block(&mut pages, 1.0, 0.0, thick, 0.25);
    block(&mut pages, -1.0, 0.0, thick * 0.7, 0.35);
    for ((uv, p), n) in pages
        .uvs
        .iter_mut()
        .zip(&pages.positions)
        .zip(&pages.normals)
    {
        *uv = if n.x.abs() > 0.7 {
            v(p.z, p.y)
        } else {
            v(p.x, p.y)
        };
    }
    toy.part("pages", pages, SurfaceKind::PaperEdge);

    // Title on the front half, so that it reads when driving up from `+Z`.
    // The boards are flat between the end of the ridge and the foot.
    let (upper, lower) = (outer[outer.len() - 1], v(reach, 0.17));
    let (middle, fall) = ((upper + lower) / 2.0, lower - upper);
    let lean = (-fall.y / fall.x).atan();
    let plane = |sign: f32| {
        Transform::from_xyz(0.0, middle.y, middle.x * sign).with_rotation(
            Quat::from_rotation_y(if sign > 0.0 { 0.0 } else { PI })
                * Quat::from_rotation_x(-FRAC_PI_2 + lean),
        )
    };
    let run = fall.length() / 2.0;
    let letter = (width * 0.13).min(run * 0.5);
    let mut ink = MeshData::default();
    let mut picture = MeshData::default();
    for (words, y) in [(title.0, letter * 0.25), (title.1, -letter * 1.2)] {
        let shapes: Vec<Shape2> = text(words, Face::Serif, letter)
            .iter()
            .map(|s| s.map(|p| p + Vec2::Y * y))
            .collect();
        ink.append(&stamped(&shapes, -0.05, FOIL), plane(1.0));
    }
    let shapes = fit(&title.2.shapes(), run * 0.72);
    picture.append(&stamped(&shapes, -0.05, FOIL), plane(-1.0));
    toy.part("print", ink, colored(print));
    toy.part("print", picture, colored(second));
    toy
}

/// A notebook with a wire binding along its left edge, lying on its back; `size` as for [`book`].
pub fn notebook(size: Vec3, seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(
        PropKind::Book,
        size.element_product() * density::PAPER * 0.8,
    );
    toy.standing_box(size, GroundSurface::Paper);
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x207E);
    let [cover, print, second] = COVERS[rng.below(COVERS.len() as u32) as usize];
    let half = Vec2::new(size.x, size.z) / 2.0;
    let pitch = 0.95;
    let holes = ((size.z - 1.6) / pitch) as i32;
    let hole_x = -half.x + 0.55;
    let place = |i: i32| (i as f32 - (holes - 1) as f32 / 2.0) * pitch;
    let punched = |radius: f32, sides: u32| -> Vec<Vec<Vec2>> {
        (0..holes)
            .map(|i| circle(Vec2::new(hole_x, place(i)), radius, sides))
            .collect()
    };
    let sheet = |inset: f32, y0: f32, y1: f32, bevel: f32| {
        let outline = rounded_rect(
            -half + Vec2::splat(inset),
            half - Vec2::splat(inset),
            0.55,
            4,
        );
        extrude(&outline, &punched(0.17, 8), y0, y1, bevel, bevel, 1)
            .transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)))
    };
    let card = 0.10;
    let mut covers = sheet(0.0, 0.0, card, 0.02);
    covers.append(
        &sheet(0.0, size.y - card, size.y, 0.02),
        Transform::IDENTITY,
    );
    toy.part(
        "cover",
        covers,
        Surface::tinted(SurfaceKind::BookCover, cover),
    );
    let mut pages = sheet(0.12, card + 0.01, size.y - card - 0.01, 0.0);
    for ((uv, p), n) in pages
        .uvs
        .iter_mut()
        .zip(&pages.positions)
        .zip(&pages.normals)
    {
        if n.y.abs() < 0.5 {
            *uv = Vec2::new(if n.z.abs() > n.x.abs() { p.x } else { p.z }, p.y);
        }
    }
    toy.part("pages", pages, SurfaceKind::PaperEdge);
    // Double wire: two strands run through every hole.
    let mut binding = MeshData::default();
    let ring = size.y / 2.0 + 0.26;
    for i in 0..holes {
        for strand in [-0.07, 0.07] {
            let points: Vec<Vec3> = (0..=14)
                .map(|k| {
                    let a = TAU * k as f32 / 14.0;
                    Vec3::new(
                        hole_x - 0.12 + ring * 0.62 * a.cos(),
                        size.y / 2.0 + ring * a.sin(),
                        place(i) + strand,
                    )
                })
                .collect();
            binding.append(&wire(&points, 0.05, 5), Transform::IDENTITY);
        }
    }
    toy.part("wire", binding, SurfaceKind::BrushedSteel);
    let front =
        Transform::from_xyz(0.4, size.y, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let picture = rng.pick(&Picture::ALL);
    let label_half = Vec2::new(size.x * 0.30, size.z * 0.11);
    let label = Shape2::with_holes(
        rounded_rect(-label_half, label_half, 0.3, 3),
        vec![rounded_rect(
            -label_half + Vec2::splat(0.12),
            label_half - Vec2::splat(0.12),
            0.2,
            3,
        )],
    );
    let up = Vec2::Y * size.z * 0.22;
    let words: Vec<Shape2> = fit(&text("NOTES", Face::Sans, 1.0), label_half.x * 0.7);
    let mut ink = MeshData::default();
    let title: Vec<Shape2> = words
        .iter()
        .chain([&label])
        .map(|s| s.map(|p| p + up))
        .collect();
    ink.append(&stamped(&title, -0.03, FOIL), front);
    let drawing: Vec<Shape2> = fit(&picture.shapes(), size.x * 0.24)
        .iter()
        .map(|s| s.map(|p| p - Vec2::Y * size.z * 0.18))
        .collect();
    let colored = |c| Surface::tinted(SurfaceKind::BookCover, c);
    toy.part("print", ink, colored(print));
    toy.part(
        "print",
        stamped(&drawing, -0.03, FOIL).transformed(front),
        colored(second),
    );
    toy
}
