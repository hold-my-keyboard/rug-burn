//! What a kid hangs up: a pinboard full of papers, a chart of how tall everybody was, hooks with
//! medals and a skipping rope. The origin of all of them is on the wall, the front looks to `-Z`.

use super::hardware::{BRASS, STEEL, out_of_front, screw};
use super::kit::Build;
use super::motif::{Motif, lettering, paper, rocket};
use super::shapes::{arc, circle, cylinder, extrude, rect, rounded_rect, smooth, spline, turned};
use super::wall_art::{PosterSpec, frame, leaf, push_pin};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{PI, TAU};

const CORK: Surface = Surface::tinted(SurfaceKind::Cardboard, [255, 214, 170]);
const OAK: Surface = Surface::new(SurfaceKind::OakVarnish);
const CREAM: Surface = Surface::tinted(SurfaceKind::PaintedWood, [248, 238, 212]);
const RED: Surface = Surface::tinted(SurfaceKind::PaintedWood, [206, 64, 50]);
const TEAL: Surface = Surface::tinted(SurfaceKind::PaintedWood, [52, 140, 142]);
const INK: Surface = Surface::tinted(SurfaceKind::PaintedWood, [44, 50, 74]);
const CRAYON: Surface = Surface::tinted(SurfaceKind::PaperSheet, [58, 66, 120]);
const ROPE: Surface = Surface::tinted(SurfaceKind::Canvas, [232, 228, 216]);

/// Flips a place as you look at it (`x` to the right) into the frame of the wall.
fn seen(x: f32, y: f32, out: f32, tilt: f32) -> Transform {
    Transform::from_xyz(-x, y, -out).with_rotation(Quat::from_rotation_z(-tilt))
}

/// A cork board in a frame, full of drawings, notes and a rosette. Made for 52 x 64; the papers keep
/// their places when it is larger.
pub fn pinboard(size: Vec2, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xB0A2);
    let half = size / 2.0;
    b.solid(
        Vec3::new(-half.x, -half.y, -1.6),
        half.extend(0.0),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return b.finish();
    }
    let cork = half - Vec2::splat(1.0);
    b.board("cork", CORK, -cork.extend(0.8), cork.extend(0.0), 0.0);
    frame(&mut b, size, OAK, 1.9);

    let page = |size: Vec2, motif: Motif, curl: [f32; 4]| PosterSpec { size, motif, curl };
    let sheets = [
        (
            seen(-10.5, 13.5, 0.85, 0.05),
            // The rosette holds its lower left corner.
            page(Vec2::new(21.0, 29.7), Motif::House, [0.0, 0.9, 0.0, 2.6]),
        ),
        (
            seen(7.0, -13.5, 1.0, -0.06),
            page(Vec2::new(29.7, 21.0), Motif::Drawing, [0.5, 0.0, 0.8, 2.2]),
        ),
        (
            seen(14.5, 19.0, 0.9, 0.09),
            page(
                Vec2::new(12.0, 14.5),
                Motif::Mountains,
                [0.0, 0.0, 0.4, 0.7],
            ),
        ),
        (
            seen(13.0, 4.0, 1.35, -0.1),
            page(Vec2::new(13.0, 10.0), Motif::Racer, [0.2, 0.0, 0.5, 0.2]),
        ),
    ];
    let pin = push_pin();
    let colors = [[214, 52, 44], [48, 120, 200], [246, 190, 40], [70, 166, 90]];
    for ((at, spec), color) in sheets.iter().zip(colors) {
        let surface = Surface::tinted(SurfaceKind::ColorPlastic, color);
        b.within(*at, |b| {
            let lift = leaf(b, spec);
            let p = Vec2::new(0.4, spec.size.y / 2.0 - 1.2);
            let at = Transform::from_translation(p.extend(-lift - 0.05)) * out_of_front();
            b.mesh("pins", surface, &pin, at);
        });
    }
    for (x, y, tilt, color, line) in [
        (-18.5, -10.5, 0.12, [250, 226, 92], "WIN!"),
        (-16.0, -21.5, -0.08, [250, 150, 172], "64"),
    ] {
        b.within(seen(x, y, 1.0, tilt), |b| {
            note(b, 7.6, color, line);
        });
    }
    b.within(seen(-19.5, 1.5, 1.6, 0.1), |b| {
        rosette(b, [44, 98, 176], "1");
    });
    b.finish()
}

/// A square note that sticks at its upper edge and lifts off below.
fn note(b: &mut Build, size: f32, color: [u8; 3], line: &str) {
    let half = size / 2.0;
    let mesh = super::shapes::sheet(10, 4, 0.03, Vec2::splat(size), |u, v| {
        let y = (u - 0.5) * size;
        Vec3::new((v - 0.5) * size, y, -0.05 - 0.9 * (1.0 - u).powi(3))
    });
    b.mesh("notes", paper(color), &mesh, Transform::IDENTITY);
    let at =
        Transform::from_xyz(0.0, -half * 0.1, -0.24).with_rotation(Quat::from_rotation_x(0.04));
    lettering(b, "ink", CRAYON, line, size * 0.3, 0.03, at);
}

/// A pleated ribbon with a gold middle, for the winner. The origin is behind its middle.
fn rosette(b: &mut Build, color: [u8; 3], line: &str) {
    let cloth = Surface::tinted(SurfaceKind::Canvas, color);
    let pleats: Vec<Vec2> = (0..44)
        .map(|i| {
            let r = if i % 2 == 0 { 4.3 } else { 3.75 };
            Vec2::from_angle(i as f32 / 44.0 * TAU) * r
        })
        .collect();
    b.sawn(
        "ribbon",
        cloth,
        &pleats,
        &[],
        0.3,
        0.1,
        0,
        seen(0.0, 0.0, 0.3, 0.0),
    );
    for (tilt, long) in [(0.24f32, 12.0f32), (-0.2, 10.5)] {
        let tail = [
            Vec2::new(-1.3, 0.0),
            Vec2::new(1.3, 0.0),
            Vec2::new(1.3, -long),
            Vec2::new(0.0, -long + 1.3),
            Vec2::new(-1.3, -long),
        ];
        let out = 0.12 + tilt.max(0.0) * 0.3;
        b.sawn(
            "ribbon",
            cloth,
            &tail,
            &[],
            0.07,
            0.0,
            1,
            seen(0.0, 0.0, out, tilt),
        );
    }
    let disc = cylinder(2.5, 0.35, 0.12, 28);
    b.mesh(
        "gold",
        BRASS,
        &disc,
        seen(0.0, 0.0, 0.4, 0.0) * out_of_front(),
    );
    lettering(b, "ink", INK, line, 2.6, 0.05, seen(0.0, -1.3, 0.77, 0.0));
}

/// Pencil marks on the height chart: the height, and who it was at which age.
const GROWN: [(f32, &str); 6] = [
    (96.5, "MIA 3"),
    (103.8, "MIA 4"),
    (108.0, "TOM 5"),
    (110.6, "MIA 5"),
    (117.4, "MIA 6"),
    (121.9, "TOM 7"),
];

/// A painted board with a scale, true to size when the origin is at the height of the floor. It shows
/// the heights from `low` to `high`.
pub fn height_chart(low: u32, high: u32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x6EA1);
    const HALF: f32 = 7.5;
    const THICK: f32 = 0.9;
    let (y0, y1) = (low as f32 - 4.0, high as f32 + 15.0);
    b.solid(
        Vec3::new(-HALF, y0, -THICK),
        Vec3::new(HALF, y1, 0.0),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return b.finish();
    }
    let middle = (y0 + y1) / 2.0;
    let outline = rounded_rect(Vec2::new(HALF, (y1 - y0) / 2.0), 2.2, 5);
    let at = Transform::from_xyz(0.0, middle, -THICK / 2.0);
    b.sawn("chart", CREAM, &outline, &[], THICK, 0.18, 1, at);
    // Paint lies a hair on the wood.
    let paint = |b: &mut Build, surface: Surface, min: Vec2, max: Vec2| {
        // As you look at it, so left and right change places.
        let shape = rect(Vec2::new(-max.x, min.y), Vec2::new(-min.x, max.y));
        let mesh = extrude(&shape, 0.06, 0.0, 0, Vec2::ZERO);
        let at = Transform::from_xyz(0.0, 0.0, -THICK - 0.01);
        b.mesh("scale", surface, &mesh, at);
    };
    for cm in low..=high {
        let (long, thick, color) = match cm % 10 {
            0 => (5.2, 0.16, RED),
            5 => (3.6, 0.12, INK),
            _ => (2.2, 0.08, INK),
        };
        let y = cm as f32;
        let left = -HALF + 0.5;
        paint(
            &mut b,
            color,
            Vec2::new(left, y - thick),
            Vec2::new(left + long, y + thick),
        );
        if cm % 10 == 0 {
            let at = seen(0.9, y - 1.1, THICK + 0.01, 0.0);
            lettering(&mut b, "scale", RED, &cm.to_string(), 2.2, 0.06, at);
        }
    }
    for (y, who) in GROWN {
        // A pencil line along the ruler that lay on somebody's head.
        let tilt = b.dice.around_zero(0.02);
        let line = extrude(
            &rect(Vec2::new(-1.7, -0.07), Vec2::new(1.7, 0.07)),
            0.05,
            0.0,
            0,
            Vec2::ZERO,
        );
        b.mesh("pencil", CRAYON, &line, seen(5.5, y, THICK + 0.05, tilt));
        let at = seen(5.45, y + 0.3, THICK + 0.05, tilt);
        lettering(&mut b, "pencil", CRAYON, who, 0.85, 0.05, at);
    }
    // The rocket everybody wants to reach.
    let up = Transform::from_xyz(0.0, high as f32 + 7.6, -THICK - 0.02);
    for (layer, color, shape) in rocket() {
        let shape: Vec<Vec2> = shape.iter().map(|p| *p * 4.8).collect();
        let mesh = extrude(&shape, 0.06, 0.0, 0, Vec2::ZERO);
        let paint = Surface::tinted(SurfaceKind::PaintedWood, color);
        let at = up * Transform::from_xyz(0.0, 0.0, -0.03 * layer as f32);
        b.mesh("rocket", paint, &mesh, at);
    }
    for y in [y0 + 2.0, y1 - 1.6] {
        screw(
            &mut b,
            "steel",
            STEEL,
            Transform::from_xyz(0.0, y, -THICK),
            0.42,
        );
    }
    b.finish()
}

/// A board with painted pegs, `width` long. Medals and a skipping rope hang on it.
pub fn coat_rack(width: f32, pegs: u32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xC0A7);
    const THICK: f32 = 1.8;
    let half = Vec2::new(width / 2.0, 4.6);
    b.solid(
        Vec3::new(-half.x, -half.y, -THICK - 5.0),
        half.extend(0.0),
        GroundSurface::Hardwood,
    );
    if !b.visuals() {
        return b.finish();
    }
    let at = Transform::from_xyz(0.0, 0.0, -THICK / 2.0);
    b.sawn(
        "board",
        OAK,
        &rounded_rect(half, 3.6, 8),
        &[],
        THICK,
        0.35,
        0,
        at,
    );
    let peg = turned(
        &smooth(
            &[
                Vec2::new(0.0, -0.2),
                Vec2::new(1.5, -0.2),
                Vec2::new(1.5, -0.2),
                Vec2::new(1.45, 0.3),
                Vec2::new(0.85, 0.8),
                Vec2::new(0.8, 3.2),
                Vec2::new(1.3, 4.3),
                Vec2::new(1.75, 5.2),
                Vec2::new(1.4, 6.1),
                Vec2::new(0.0, 6.4),
            ],
            3,
        ),
        20,
    );
    let paints = [RED, CREAM, TEAL];
    let place = |k: u32| (k as f32 + 0.5) / pegs as f32 * width - width / 2.0;
    for k in 0..pegs {
        // Tipped up a little, so nothing slides off.
        let at = Transform::from_xyz(-place(k), 0.4, -THICK) * out_of_front();
        let tip = Transform::from_rotation(Quat::from_rotation_x(0.18));
        b.mesh("pegs", paints[k as usize % 3], &peg, at * tip);
    }
    for x in [-half.x + 3.0, half.x - 3.0] {
        let at = Transform::from_xyz(x, -2.2, -THICK);
        screw(&mut b, "steel", STEEL, at, 0.5);
    }
    // The middle of the peg at the place where things hang.
    let hang = |k: u32| seen(place(k), 1.0, THICK + 3.2, 0.0);
    b.within(hang(0), |b| medal(b, [40, 92, 178], 24.0, "1"));
    // The second one hangs further out, where the peg gets thicker.
    b.within(hang(0) * seen(0.2, 0.3, 0.5, 0.06), |b| {
        medal(b, [196, 48, 44], 20.0, "3");
    });
    if pegs > 2 {
        b.within(hang(pegs - 1), skipping_rope);
    }
    b.finish()
}

/// A medal on a ribbon that hangs over a peg at the origin.
fn medal(b: &mut Build, color: [u8; 3], drop: f32, line: &str) {
    let cloth = Surface::tinted(SurfaceKind::Canvas, color);
    for side in [-1.0f32, 1.0] {
        // Both ends of the ribbon meet at the ring. At the peg one looks at its edge.
        let (top, low) = (Vec2::new(side * 1.02, 0.0), Vec2::new(side * 0.2, -drop));
        let strip = [
            top + Vec2::new(-0.3, 0.0),
            top + Vec2::new(0.3, 0.0),
            low + Vec2::new(0.9, 0.0),
            low + Vec2::new(-0.9, 0.0),
        ];
        let out = 0.1 + side * 0.05;
        b.sawn(
            "ribbon",
            cloth,
            &strip,
            &[],
            0.06,
            0.0,
            1,
            seen(0.0, 0.0, out, 0.0),
        );
    }
    let over = arc(Vec2::ZERO, 1.02, 0.0, PI, 10);
    let over: Vec<Vec3> = over.iter().map(|p| p.extend(-0.1)).collect();
    b.wire("ribbon", cloth, &over, 0.22, 6);
    b.within(seen(0.0, -drop - 3.0, 0.1, 0.0), |b| {
        let ring: Vec<Vec3> = circle(Vec2::new(0.0, 3.1), 0.7, 16)
            .iter()
            .map(|p| p.extend(0.0))
            .collect();
        let mut closed = ring;
        closed.push(closed[0]);
        b.wire("gold", BRASS, &closed, 0.14, 6);
        let disc = turned(
            &[
                Vec2::new(0.0, -0.25),
                Vec2::new(2.9, -0.25),
                Vec2::new(3.1, 0.0),
                Vec2::new(2.9, 0.3),
                Vec2::new(2.55, 0.3),
                Vec2::new(2.4, 0.16),
                Vec2::new(0.0, 0.16),
            ],
            32,
        );
        b.mesh("gold", BRASS, &disc, out_of_front());
        lettering(b, "gold", BRASS, line, 2.6, 0.24, seen(0.0, -1.3, 0.2, 0.0));
    });
}

/// A skipping rope hung over a peg at the origin in two loops, with its handles.
fn skipping_rope(b: &mut Build) {
    let grip = turned(
        &smooth(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.2, 0.5),
                Vec2::new(0.95, 4.0),
                Vec2::new(1.05, 7.0),
                Vec2::new(1.25, 9.0),
                Vec2::new(0.9, 10.4),
                Vec2::new(0.0, 10.6),
            ],
            3,
        ),
        16,
    );
    // Closed loops over the peg, which gets thicker further out. They start and end where they hang
    // straight: at the joint the curve has a corner, and on top of the peg the rope would fold there.
    let loops = [
        [
            (4.2, -29.0),
            (3.4, -11.0),
            (1.4, -1.2),
            (0.95, 0.67),
            (0.0, 1.16),
            (-0.95, 0.67),
            (-1.4, -1.2),
            (-3.6, -12.0),
            (-3.0, -30.0),
            (0.6, -39.0),
            (4.2, -29.0),
        ],
        [
            (3.0, -24.0),
            (2.6, -9.0),
            (1.75, -1.0),
            (1.33, 0.93),
            (0.0, 1.62),
            (-1.33, 0.93),
            (-1.85, -1.0),
            (-5.0, -9.0),
            (-6.2, -22.0),
            (-1.4, -33.0),
            (3.0, -24.0),
        ],
    ];
    for (k, path) in loops.iter().enumerate() {
        let out = -0.75 * k as f32;
        let points: Vec<Vec3> = path.iter().map(|&(x, y)| Vec3::new(x, y, out)).collect();
        b.wire("rope", ROPE, &spline(&points, 7), 0.36, 8);
    }
    // The rest of it lies over the peg in front of the loops, a handle at each end.
    let (left, right, out) = (Vec2::new(-2.2, -16.6), Vec2::new(1.6, -20.1), -1.5);
    let ends: Vec<Vec3> = [
        left,
        Vec2::new(-2.3, -6.0),
        Vec2::new(-1.85, 0.3),
        Vec2::new(0.0, 2.1),
        Vec2::new(1.85, 0.3),
        Vec2::new(1.9, -7.0),
        right,
    ]
    .iter()
    .map(|p| p.extend(out))
    .collect();
    b.wire("rope", ROPE, &spline(&ends, 7), 0.36, 8);
    for (end, tilt, paint) in [(left, 0.03, RED), (right, -0.03, TEAL)] {
        // Upside down, with the end of the rope in it.
        let turn = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(PI);
        let at = Transform::from_translation((end + Vec2::Y * 0.2).extend(out)).with_rotation(turn);
        b.mesh("grips", paint, &grip, at);
    }
}
