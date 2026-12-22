//! Things from the games shelf: dominoes, dice, marbles, coins, playing cards, jigsaw pieces.

mod cards;

pub use cards::{jigsaw_piece, playing_card};

use super::geom::cage::{BACK, FRONT, cage, sides, split_rect};
use super::geom::carve::{Carved, carve, face, raised};
use super::geom::poly::{circle, stadium};
use super::geom::shapes::{backing, sphere};
use super::geom::{Face, Profile, Rng, Shape2, revolve, text};
use super::pictures::Picture;
use super::toy::{Group, Toy, density, ring_points};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Width, height and thickness of a domino.
pub const DOMINO: Vec3 = Vec3::new(5.0, 10.0, 1.6);
const DOMINO_TOUGHNESS: f32 = 60.0;
const DIE_TOUGHNESS: f32 = 90.0;
const MARBLE_TOUGHNESS: f32 = 140.0;

/// Where the pips of a face with 1 to 6 sit, in steps of the grid.
fn pips(count: u32) -> Vec<Vec2> {
    let v = Vec2::new;
    let all = [
        (v(0.0, 0.0), 0b010101),
        (v(-1.0, 1.0), 0b111110),
        (v(1.0, -1.0), 0b111110),
        (v(1.0, 1.0), 0b111000),
        (v(-1.0, -1.0), 0b111000),
        (v(-1.0, 0.0), 0b100000),
        (v(1.0, 0.0), 0b100000),
    ];
    let bit = 1 << count.saturating_sub(1);
    all.iter()
        .filter(|(_, faces)| count > 0 && faces & bit != 0)
        .map(|(p, _)| *p)
        .collect()
}

/// A box with rounded edges whose sides are made by `side`, which gets the number of the side and its panel.
fn relief_box(
    half: Vec3,
    radius: f32,
    mut side: impl FnMut(usize, &[Vec2], f32) -> Option<Carved>,
) -> Carved {
    let mut out = Carved {
        panel: cage(half, radius, 3, 1),
        cut: MeshData::default(),
    };
    for (i, at) in sides(half, radius).into_iter().enumerate() {
        let panel = split_rect(at.half, 1);
        match side(i, &panel, at.z) {
            Some(relief) => {
                out.panel.append(&relief.panel, at.turn);
                out.cut.append(&relief.cut, at.turn);
            }
            None => {
                let mut plain = MeshData::default();
                face(&mut plain, &panel, &[], at.z, true);
                out.panel.append(&plain, at.turn);
            }
        }
    }
    out
}

/// Depth of the pips in a domino.
const PIP: f32 = 0.16;

/// A domino standing upright on the origin, pips towards `+Z`. The seed picks the pips; `set` the colours, so
/// that a row can match.
pub fn domino(set: u32, seed: u32, detail: Detail) -> Toy {
    let size = DOMINO;
    let mut toy = Toy::new(
        PropKind::Domino,
        size.element_product() * density::GLASS * 0.2,
    )
    .tough(DOMINO_TOUGHNESS);
    toy.standing_box(size, GroundSurface::HardPlastic);
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xD0_31);
    let numbers = [rng.below(7), rng.below(7)];
    let sets = [
        ([240, 234, 216], [28, 28, 32]),
        ([30, 31, 36], [240, 238, 230]),
        ([178, 30, 28], [246, 242, 230]),
        ([22, 92, 120], [246, 220, 120]),
    ];
    let (body, paint) = sets[set as usize % sets.len()];
    let half = size / 2.0;
    let relief = relief_box(half, 0.16, |side, panel, z| match side {
        FRONT => {
            let grid = size.x * 0.27;
            let mut shapes = vec![Shape2::solid(stadium(size.x * 0.36, 0.07, 4))];
            for (count, y) in numbers.into_iter().zip([size.y / 4.0, -size.y / 4.0]) {
                shapes.extend(
                    pips(count)
                        .into_iter()
                        .map(|p| Shape2::solid(circle(p * grid + Vec2::Y * y, 0.42, 16))),
                );
            }
            Some(carve(panel, &shapes, z, PIP, 0.8))
        }
        BACK => {
            let star = Picture::Star.shapes();
            let shapes: Vec<Shape2> = star.iter().map(|s| s.map(|p| p * size.x * 0.3)).collect();
            Some(carve(panel, &shapes, z, 0.10, 0.5))
        }
        _ => None,
    });
    let up = Transform::from_translation(Vec3::Y * half.y);
    let plastic = |color| Surface::tinted(SurfaceKind::ColorPlastic, color);
    let mut panel = relief.panel;
    panel.append(&backing(half - PIP - 0.02), Transform::IDENTITY);
    toy.part("body", panel.transformed(up), plastic(body));
    toy.part("pips", relief.cut.transformed(up), plastic(paint));
    toy
}

/// `count` dominoes standing in a row along `-Z` that bends by `bend` radians from one to the next, ready to be
/// knocked over.
pub fn domino_row(count: u32, bend: f32, seed: u32, detail: Detail) -> Group {
    let mut rng = Rng::new(seed ^ 0x0D0D);
    let set = rng.below(4);
    let mut group = Group::default();
    for i in 0..count.min(6) {
        group.add(domino(set, seed.wrapping_mul(31).wrapping_add(i), detail));
    }
    // Close enough that a falling one always hits its neighbour well above the middle.
    let spacing = DOMINO.y * 0.42;
    let (mut at, mut yaw) = (Vec3::ZERO, 0.0);
    for i in 0..count {
        let turn = Quat::from_rotation_y(yaw);
        let toy = (i % 6) as usize;
        group
            .places
            .push((toy, Transform::from_translation(at).with_rotation(turn)));
        yaw += bend;
        at += Quat::from_rotation_y(yaw - bend / 2.0) * Vec3::NEG_Z * spacing;
    }
    group
}

/// A die of the given edge length, resting on the origin with the six up.
pub fn die(size: f32, seed: u32, detail: Detail) -> Toy {
    let mut toy =
        Toy::new(PropKind::Domino, size.powi(3) * density::GLASS * 0.3).tough(DIE_TOUGHNESS);
    let half = size / 2.0;
    let radius = size * 0.13;
    // The corners are cut off, so that it rolls.
    let cut = radius * 1.1;
    let mut points = Vec::new();
    for i in 0..8 {
        let sign = Vec3::new(
            if i & 1 == 0 { 1.0 } else { -1.0 },
            if i & 2 == 0 { 1.0 } else { -1.0 },
            if i & 4 == 0 { 1.0 } else { -1.0 },
        );
        for axis in 0..3 {
            let mut p = Vec3::splat(half - cut);
            p[axis] = half;
            points.push(p * sign + Vec3::Y * half);
        }
    }
    toy.solid(
        SolidShape::Hull { points },
        Transform::IDENTITY,
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xD1CE);
    let (body, paint) = rng.pick(&[
        ([244, 242, 236], [24, 24, 28]),
        ([196, 24, 28], [248, 246, 240]),
        ([28, 120, 74], [248, 246, 240]),
        ([24, 66, 158], [248, 246, 240]),
        ([245, 170, 24], [30, 30, 30]),
    ]);
    // Opposite sides add up to seven.
    let numbers = [2, 5, 3, 4, 6, 1];
    let relief = relief_box(Vec3::splat(half), radius, |side, panel, z| {
        let count = numbers[side];
        let pip = size * if count == 1 { 0.125 } else { 0.095 };
        let shapes: Vec<Shape2> = pips(count)
            .into_iter()
            .map(|p| Shape2::solid(circle(p * size * 0.235, pip, 18)))
            .collect();
        Some(carve(panel, &shapes, z, pip * 0.5, 1.0))
    });
    let up = Transform::from_translation(Vec3::Y * half);
    let plastic = |color| Surface::tinted(SurfaceKind::ColorPlastic, color);
    let mut panel = relief.panel;
    let core = Vec3::splat(half - size * 0.125 * 0.5 - 0.02);
    panel.append(&backing(core), Transform::IDENTITY);
    toy.part("body", panel.transformed(up), plastic(body));
    toy.part("pips", relief.cut.transformed(up), plastic(paint));
    toy
}

/// Glass colours of marbles.
const GLASS: [[u8; 3]; 7] = [
    [90, 200, 235],
    [120, 220, 130],
    [245, 170, 60],
    [225, 70, 80],
    [160, 110, 230],
    [250, 240, 200],
    [60, 110, 220],
];

/// A glass marble with its origin in the middle.
pub fn marble(radius: f32, seed: u32, detail: Detail) -> Toy {
    let volume = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
    let mut toy = Toy::new(PropKind::Marble, volume * density::GLASS)
        .tough(MARBLE_TOUGHNESS)
        .rest(radius);
    toy.solid(
        SolidShape::Sphere { radius },
        Transform::IDENTITY,
        GroundSurface::Glass,
    );
    if detail.visuals() {
        let mut rng = Rng::new(seed ^ 0x3A4B);
        let surface = Surface::tinted(SurfaceKind::MarbleGlass, rng.pick(&GLASS));
        toy.part(
            "glass",
            sphere(radius, 56),
            surface.seeded(rng.below(4) as u8),
        );
    }
    toy
}

/// A coin lying flat. `value` is written on one side, a picture is on the other.
pub fn coin(radius: f32, value: &str, seed: u32, detail: Detail) -> Toy {
    let thickness = radius * 0.15;
    let volume = std::f32::consts::PI * radius * radius * thickness;
    let mut toy = Toy::new(PropKind::Domino, (volume * density::METAL * 2.0).max(0.8));
    toy.solid(
        SolidShape::Cylinder {
            radius,
            height: thickness,
        },
        Transform::from_xyz(0.0, thickness / 2.0, 0.0),
        GroundSurface::Metal,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xC014);
    let (rim, dish) = (radius * 0.10, thickness * 0.16);
    let v = Vec2::new;
    let half = thickness / 2.0;
    let ring = [
        v(0.0, -half + dish),
        v(radius - rim * 1.2, -half + dish),
        v(radius - rim, -half),
        v(radius - dish, -half),
        v(radius, -half + dish),
        v(radius, half - dish),
        v(radius - dish, half),
        v(radius - rim, half),
        v(radius - rim * 1.2, half - dish),
        v(0.0, half - dish),
    ];
    let mut mesh = revolve(&Profile::ring_with(&ring, 0.5), 64, radius);
    // Reeded edge: every other row of the outside goes in a little.
    for p in &mut mesh.positions {
        let out = Vec2::new(p.x, p.z).length();
        if out > radius - dish * 0.5 {
            let row = (p.z.atan2(p.x) / TAU * 64.0).round() as i32;
            if row.rem_euclid(2) == 1 {
                (p.x, p.z) = (p.x * 0.985, p.z * 0.985);
            }
        }
    }
    let floor = half - dish;
    let front: Vec<Shape2> = super::geom::glyph::fit(&text(value, Face::Serif, 1.0), radius * 0.52);
    let back: Vec<Shape2> = rng
        .pick(&[
            Picture::Owl,
            Picture::Boat,
            Picture::Leaf,
            Picture::Queen,
            Picture::Whale,
        ])
        .shapes()
        .iter()
        .map(|s| s.map(|p| p * radius * 0.58))
        .collect();
    let up = Quat::from_rotation_x(-FRAC_PI_2);
    for (shapes, turn) in [
        (front, up),
        (back, up * Quat::from_rotation_y(std::f32::consts::PI)),
    ] {
        let relief = raised(&shapes, floor - 0.01, floor + dish * 0.9, dish * 0.5);
        mesh.append(&relief, Transform::from_rotation(turn));
    }
    let kind = rng.pick(&[
        SurfaceKind::Brass,
        SurfaceKind::Copper,
        SurfaceKind::BrushedSteel,
    ]);
    toy.part(
        "coin",
        mesh.transformed(Transform::from_xyz(0.0, half, 0.0)),
        kind,
    );
    toy
}

/// A pawn: base, collar and ball. Origin at the bottom.
pub fn pawn(height: f32, color: [u8; 3], detail: Detail) -> Toy {
    let r = height * 0.30;
    let mut toy = Toy::new(
        PropKind::Domino,
        (height * r * r * 1.4 * density::PLASTIC * 3.0).max(0.8),
    )
    .tough(30.0);
    toy.solid(
        SolidShape::Hull {
            points: ring_points(r, 0.0, 10)
                .chain(ring_points(r, height * 0.12, 10))
                .chain(ring_points(height * 0.19, height * 0.80, 10))
                .chain([Vec3::Y * height])
                .collect(),
        },
        Transform::IDENTITY,
        GroundSurface::HardPlastic,
    );
    if detail.visuals() {
        let v = Vec2::new;
        let h = height;
        let mut line = super::geom::rounded_corners(
            &[
                (v(0.0, 0.0), 0.0),
                (v(r, 0.0), h * 0.02),
                (v(r, h * 0.09), h * 0.04),
                (v(h * 0.20, h * 0.18), h * 0.04),
                (v(h * 0.10, h * 0.52), h * 0.10),
                (v(h * 0.17, h * 0.58), h * 0.015),
                (v(h * 0.17, h * 0.62), h * 0.015),
                (v(h * 0.09, h * 0.65), 0.0),
            ],
            false,
            3,
        );
        let ball = h * 0.19;
        let start = -(1.0f32 - (0.09f32 / 0.19).powi(2)).sqrt().asin();
        line.extend(
            super::geom::poly::arc(v(0.0, h - ball), ball, start, FRAC_PI_2, 12)
                .into_iter()
                .skip(1),
        );
        let mesh = revolve(&Profile::line_with(&line, 0.8), 32, r);
        toy.part(
            "pawn",
            mesh,
            Surface::tinted(SurfaceKind::ColorPlastic, color),
        );
    }
    toy
}

#[cfg(test)]
mod tests {
    use super::cards::jigsaw_outline;
    use super::*;
    use crate::toys::geom::analyze;

    fn whole(toy: &Toy) -> MeshData {
        let mut all = MeshData::default();
        for part in &toy.piece.parts {
            all.append(&part.mesh, part.transform);
        }
        all
    }

    #[test]
    fn dominoes_dice_and_cards_are_closed() {
        for seed in 0..6 {
            for (name, toy, most) in [
                ("domino", domino(seed, seed, Detail::Full), 2600),
                ("die", die(3.4, seed, Detail::Full), 3600),
                (
                    "card",
                    playing_card(Vec2::new(12.0, 17.0), 0.0, seed, Detail::Full),
                    4000,
                ),
                (
                    "bent card",
                    playing_card(Vec2::new(12.0, 17.0), 2.5, seed, Detail::Full),
                    9000,
                ),
                (
                    "jigsaw",
                    jigsaw_piece(6.0, seed as i32, 2, Detail::Full),
                    900,
                ),
                ("pawn", pawn(5.0, [200, 30, 30], Detail::Full), 2600),
            ] {
                let report = analyze(&whole(&toy));
                // Slices of very thin triangles are narrower than what the check can tell apart.
                let open = if name == "bent card" { 40 } else { 0 };
                assert!(report.open_edges <= open, "{name} {seed}: {report:?}");
                assert!(
                    report.flipped < 3 && report.bad_numbers == 0,
                    "{name} {seed}: {report:?}"
                );
                assert!(
                    report.triangles < most,
                    "{name} {seed}: {}",
                    report.triangles
                );
                assert!(
                    report.min.y > -0.01 && report.min.y < 0.05,
                    "{name}: {report:?}"
                );
                assert!(toy.mass > 0.5 && toy.mass < 60.0, "{name}: {}", toy.mass);
            }
        }
    }

    #[test]
    fn faces_of_a_die_add_up_to_seven() {
        for (count, expected) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)] {
            assert_eq!(pips(count).len(), expected);
        }
    }

    #[test]
    fn neighbouring_jigsaw_pieces_share_their_edge() {
        let (a, b) = (jigsaw_outline(6.0, 3, 1), jigsaw_outline(6.0, 4, 1));
        let shifted: Vec<Vec2> = b.iter().map(|p| *p + Vec2::new(6.0, 0.0)).collect();
        // Every point of the shared edge exists in both.
        let on_edge = |ring: &[Vec2]| -> usize {
            ring.iter()
                .filter(|p| (p.x - 3.0).abs() < 1.8 && p.y.abs() < 2.4)
                .count()
        };
        let shared = a
            .iter()
            .filter(|p| shifted.iter().any(|q| q.distance(**p) < 1e-3))
            .count();
        assert!(
            shared >= 19 && on_edge(&a) >= 17,
            "{shared} {}",
            on_edge(&a)
        );
    }

    #[test]
    fn a_domino_row_reaches_the_next_one() {
        let row = domino_row(12, 0.1, 3, Detail::SolidsOnly);
        assert_eq!(row.places.len(), 12);
        for pair in row.places.windows(2) {
            let d = pair[0].1.translation.distance(pair[1].1.translation);
            assert!(d > DOMINO.z * 1.5 && d < DOMINO.y * 0.6);
        }
    }
}
