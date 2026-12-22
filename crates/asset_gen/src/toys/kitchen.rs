//! What somebody left behind: a drinks can lying in its puddle, a snack bowl, a paper cup with a straw.

use super::geom::carve::carve;
use super::geom::poly::{circle, offset_left, stadium};
use super::geom::shapes::{dome, extrude, torus};
use super::geom::{Profile, Rng, Shape2, revolve, rounded_corners, smooth_normals};
use super::stationery::wire;
use super::toy::{Toy, density, ring_points};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const CAN_RADIUS: f32 = 3.3;
pub const CAN_HEIGHT: f32 = 12.2;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// An open drinks can lying on its side along `Z`, its lid towards `-Z`, origin in its middle. Some are dented.
pub fn soda_can(seed: u32, detail: Detail) -> Toy {
    let volume = PI * CAN_RADIUS * CAN_RADIUS * CAN_HEIGHT;
    let mut toy = Toy::new(PropKind::SodaCan, volume * density::CAN * 0.45)
        .tough(65.0)
        .rest(CAN_RADIUS);
    // `Y` of the drawing, from the bottom to the lid, becomes `-Z`.
    let lying = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let half = CAN_HEIGHT / 2.0;
    toy.solid(
        SolidShape::Hull {
            points: ring_points(2.6, -half, 16)
                .chain(ring_points(CAN_RADIUS, -half + 1.3, 16))
                .chain(ring_points(CAN_RADIUS, half - 1.7, 16))
                .chain(ring_points(2.8, half, 16))
                .collect(),
        },
        lying,
        GroundSurface::Metal,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xCA17);
    let place = lying * Transform::from_xyz(0.0, -half, 0.0);

    let wall = rounded_corners(
        &[
            (v(3.10, 0.85), 0.0),
            (v(CAN_RADIUS, 1.35), 0.5),
            (v(CAN_RADIUS, 10.45), 0.9),
            (v(2.84, 11.45), 0.5),
            (v(2.74, 11.72), 0.0),
        ],
        false,
        5,
    );
    // Rows along the straight part, so that it can be dented.
    let mut line: Vec<Vec2> = Vec::new();
    for p in wall {
        if let Some(last) = line.last().copied()
            && p.y - last.y > 1.0
        {
            let rows = ((p.y - last.y) / 0.5) as i32;
            line.extend((1..rows).map(|k| last.lerp(p, k as f32 / rows as f32)));
        }
        line.push(p);
    }
    let mut body = revolve(&Profile::line_with(&line, 1.2), 72, CAN_RADIUS);
    for (uv, p) in body.uvs.iter_mut().zip(&body.positions) {
        // The label reads from the lid down.
        uv.y = 11.72 - p.y;
    }
    if rng.chance(0.6) {
        for _ in 0..2 {
            let at = Vec3::new(CAN_RADIUS, rng.range(3.5, 8.5), 0.0);
            let turn = Quat::from_rotation_y(rng.range(0.0, TAU));
            let (deep, wide) = (rng.range(0.25, 0.75), rng.range(1.3, 2.4));
            for p in &mut body.positions {
                let d = (*p - turn * at) / Vec3::new(1.0, 0.62, 1.0);
                let push = deep * (-d.length_squared() / (wide * wide)).exp();
                // Only the straight part gives way; the ends are stiff.
                let soft =
                    ((p.y - 1.4) / 1.5).clamp(0.0, 1.0) * ((10.3 - p.y) / 1.5).clamp(0.0, 1.0);
                *p -= Vec3::new(p.x, 0.0, p.z).normalize_or_zero() * push * soft;
            }
        }
        smooth_normals(&mut body, |p| p.y < 1.4 || p.y > 10.4);
    }
    toy.part(
        "label",
        body.transformed(place),
        Surface::new(SurfaceKind::SodaCan).seeded(rng.below(3) as u8),
    );

    // Bottom with its dome, and the rim and lid.
    let base = rounded_corners(
        &[
            (v(0.0, 1.05), 0.0),
            (v(1.5, 0.85), 1.0),
            (v(2.42, 0.02), 0.12),
            (v(2.66, 0.02), 0.12),
            (v(3.10, 0.85), 0.0),
        ],
        false,
        4,
    );
    let mut metal = revolve(&Profile::line_with(&base, 1.0), 72, 2.6);
    let rim = rounded_corners(
        &[
            (v(2.74, 11.72), 0.0),
            (v(2.76, 11.86), 0.05),
            (v(2.88, 11.96), 0.05),
            (v(2.88, 12.18), 0.09),
            (v(2.66, 12.18), 0.09),
            (v(2.60, 11.62), 0.06),
            (v(2.44, 11.62), 0.06),
            (v(2.30, 11.90), 0.08),
            (v(2.05, 11.90), 0.0),
        ],
        false,
        3,
    );
    metal.append(
        &revolve(&Profile::line_with(&rim, 1.0), 72, 2.6),
        Transform::IDENTITY,
    );
    // The lid with its opening, seen from above: `x` stays, `y` is `-z`.
    let up = Transform::from_xyz(0.0, 11.90, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let mouth: Vec<Vec2> = (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * TAU;
            v(
                0.86 * a.cos(),
                0.98 + 0.66 * a.sin() - 0.10 * (a.cos() * a.cos()),
            )
        })
        .collect();
    let panel = circle(Vec2::ZERO, 2.05, 72);
    let lid = carve(&panel, &[Shape2::solid(mouth)], 0.0, 0.75, 0.0);
    metal.append(&lid.panel, up);
    toy.part(
        "inside",
        lid.cut.transformed(place * up),
        SurfaceKind::SodaLiquid,
    );
    // Pull ring, bent up a little, with its rivet.
    let ring: Vec<Vec2> = stadium(0.98, 0.62, 8).iter().map(|p| v(p.y, p.x)).collect();
    let hole: Vec<Vec2> = stadium(0.36, 0.34, 6)
        .iter()
        .map(|p| v(p.y, p.x - 0.46))
        .collect();
    let slot: Vec<Vec2> = stadium(0.24, 0.10, 4)
        .iter()
        .map(|p| v(p.x, p.y + 0.55))
        .collect();
    let tab = extrude(&ring, &[hole, slot], 0.0, 0.14, 0.05, 0.05, 2);
    let lean = Transform::from_xyz(0.0, -0.32, 0.10).with_rotation(Quat::from_rotation_x(-0.14));
    metal.append(&tab, up * lean);
    metal.append(
        &dome(0.20, 0.10, 14).transformed(Transform::from_xyz(0.0, 12.04, 0.0)),
        Transform::IDENTITY,
    );
    toy.part("metal", metal.transformed(place), SurfaceKind::BrushedSteel);
    toy
}

/// Thickness of a puddle.
const FILM: f32 = 0.24;

/// Spilled lemonade, about `radius` in size, lying on the origin: a thin film with a rounded edge and a few
/// drops around it. It never moves; its solid is slippery.
pub fn puddle(radius: f32, seed: u32, detail: Detail) -> Piece {
    let mut rng = Rng::new(seed ^ 0x9DD1);
    let mut piece = Piece::default();
    let waves: Vec<(f32, f32, f32)> = (2..7)
        .map(|k| {
            (
                k as f32,
                rng.range(0.0, TAU),
                rng.range(0.03, 0.17) / (k as f32 - 0.8).sqrt(),
            )
        })
        .collect();
    let blob = |center: Vec2, radius: f32, count: u32, rough: f32| -> Vec<Vec2> {
        (0..count)
            .map(|i| {
                let a = i as f32 / count as f32 * TAU;
                let r: f32 = waves
                    .iter()
                    .map(|(k, phase, size)| (a * k + phase).cos() * size)
                    .sum();
                center + Vec2::from_angle(a) * radius * (1.0 + r * rough)
            })
            .collect()
    };
    let mut pools = vec![(blob(Vec2::ZERO, radius * 0.86, 110, 1.0), FILM)];
    for _ in 0..7 {
        let a = rng.range(0.0, TAU);
        let r = rng.range(0.35, 1.3);
        let far = radius * rng.range(1.20, 1.42) + r;
        pools.push((
            blob(Vec2::from_angle(a) * far, r, 24, 0.5),
            FILM * (0.45 + 0.35 * r),
        ));
    }
    // Drops that would touch each other or the pool are left out.
    let mut kept: Vec<(Vec<Vec2>, f32)> = Vec::new();
    for (ring, height) in pools {
        let clear = kept.iter().all(|(other, _)| {
            ring.iter().all(|p| {
                other.iter().all(|q| p.distance(*q) > 0.25)
                    && !super::geom::poly::contains(other, *p)
            })
        });
        if clear {
            kept.push((ring, height));
        }
    }
    let flat = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    let mut water = MeshData::default();
    for (ring, height) in &kept {
        water.append(&film(ring, *height), flat);
    }
    let (ring, height) = &kept[0];
    let inner = offset_left(ring, 0.8);
    let n = ring.len() as u32;
    let mut positions: Vec<Vec3> = ring.iter().map(|p| Vec3::new(p.x, 0.0, -p.y)).collect();
    positions.extend(inner.iter().map(|p| Vec3::new(p.x, height * 0.6, -p.y)));
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        triangles.extend([[i, j, n + j], [i, n + j, n + i]]);
    }
    triangles.extend(
        super::geom::poly::triangulate(&[&inner])
            .iter()
            .map(|t| t.map(|i| i + n)),
    );
    piece.solids.push(Solid {
        shape: SolidShape::Mesh {
            positions,
            triangles,
        },
        transform: Transform::IDENTITY,
        ground: GroundSurface::Soda,
    });
    if detail.visuals() {
        piece.add_part(
            "puddle",
            water,
            SurfaceKind::SodaLiquid,
            Transform::IDENTITY,
        );
    }
    piece
}

/// A film of liquid on the `XY` plane: steep at its edge, flat in the middle.
fn film(outline: &[Vec2], height: f32) -> MeshData {
    let ring = super::geom::poly::ccw(outline.to_vec());
    // Small drops are round all over.
    let size = (super::geom::poly::signed_area(&ring) / PI).sqrt();
    let width = (height * 2.6).min(0.62).min(size * 0.3);
    // Distance from the edge and height, following a quarter of an ellipse.
    let rows: Vec<(f32, f32)> = (0..=6)
        .map(|k| {
            let a = FRAC_PI_2 * k as f32 / 6.0;
            (width * (1.0 - a.cos()), height * a.sin())
        })
        .collect();
    let section: Vec<Vec2> = std::iter::once(v(0.0, -0.02))
        .chain(rows.iter().map(|(d, h)| v(-d, *h)))
        .collect();
    let mut out = MeshData::default();
    super::geom::carve::wrap(&mut out, &ring, &Profile::line_with(&section, 1.6));
    super::geom::carve::face(&mut out, &offset_left(&ring, width), &[], height, true);
    super::geom::carve::face(&mut out, &ring, &[], -0.02, false);
    out
}

/// A plastic snack bowl standing on the origin; `full` adds a heap of cereal rings.
pub fn snack_bowl(radius: f32, full: bool, seed: u32, detail: Detail) -> Toy {
    let height = radius * 0.62;
    let wall = 0.32;
    let mut toy = Toy::new(PropKind::Ball, radius * radius * 0.42).tough(0.0);
    let ground = GroundSurface::HardPlastic;
    // Floor and a ring of slanted staves: hollow, but made of convex parts.
    toy.solid(
        SolidShape::Cylinder {
            radius: radius * 0.55,
            height: 0.5,
        },
        Transform::from_xyz(0.0, 0.35, 0.0),
        ground,
    );
    let line = |t: f32| {
        v(
            radius * (0.50 + 0.50 * (t * FRAC_PI_2).sin()),
            height * (0.04 + 0.96 * t.powf(1.35)),
        )
    };
    let staves = 14;
    for i in 0..staves {
        let turn = |k: i32| Quat::from_rotation_y(TAU * (i + k) as f32 / staves as f32);
        let mut points = Vec::new();
        for t in [0.0, 0.5, 1.0] {
            let p = line(t);
            for k in 0..2 {
                points.push(turn(k) * Vec3::new(p.x, p.y, 0.0));
                points.push(turn(k) * Vec3::new(p.x - wall * 1.5, p.y, 0.0));
            }
        }
        toy.solid(SolidShape::Hull { points }, Transform::IDENTITY, ground);
    }
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xB0A1);
    let color = rng.pick(&[
        [42, 168, 176],
        [236, 96, 72],
        [250, 202, 60],
        [120, 180, 74],
    ]);
    let mut ring = vec![
        v(0.0, 0.30),
        v(radius * 0.42, 0.30),
        v(radius * 0.44, 0.0),
        v(radius * 0.50, 0.0),
    ];
    ring.extend((0..=14).map(|k| line(k as f32 / 14.0)));
    // A rolled lip.
    let top = line(1.0);
    ring.extend([
        top + v(0.18, 0.06),
        top + v(0.22, 0.20),
        top + v(0.12, 0.32),
        top + v(-0.12, 0.34),
        top + v(-0.30, 0.22),
    ]);
    ring.extend((0..14).rev().map(|k| {
        let t = k as f32 / 14.0;
        let p = line(t);
        v(p.x - wall, (p.y + 0.10).max(0.62))
    }));
    ring.push(v(0.0, 0.62));
    toy.part(
        "bowl",
        revolve(&Profile::ring_with(&ring, 0.7), 64, radius),
        Surface::tinted(SurfaceKind::ColorPlastic, color),
    );
    if full {
        for color in [[226, 150, 58], [206, 60, 62], [240, 206, 92]] {
            let mut heap = MeshData::default();
            for _ in 0..25 {
                let a = rng.range(0.0, TAU);
                let r = radius * 0.80 * rng.f32().sqrt();
                let pile = height * (0.98 - 0.35 * (r / radius).powi(2)) + rng.range(-0.5, 0.15);
                let turn = Quat::from_rotation_arc(
                    Vec3::Y,
                    (rng.unit_vec3() + Vec3::Y * 1.2).normalize_or(Vec3::Y),
                );
                heap.append(
                    &torus(0.78, 0.36, 12, 6),
                    Transform::from_xyz(a.cos() * r, pile, a.sin() * r).with_rotation(turn),
                );
            }
            toy.part("cereal", heap, Surface::tinted(SurfaceKind::Eraser, color));
        }
        // What lies below is only seen through the gaps.
        let fill = [
            v(0.0, 0.6),
            v(radius * 0.62, 0.7),
            v(radius * 0.86, height * 0.55),
            v(radius * 0.5, height * 0.70),
            v(0.0, height * 0.76),
        ];
        toy.part(
            "cereal",
            revolve(&Profile::ring_with(&fill, 1.0), 40, radius),
            Surface::tinted(SurfaceKind::Eraser, [150, 96, 44]),
        );
    }
    toy
}

/// One cereal ring lying flat.
pub fn cereal_ring(color: [u8; 3], detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Domino, 0.7).tough(6.0);
    toy.solid(
        SolidShape::Cylinder {
            radius: 1.14,
            height: 0.72,
        },
        Transform::from_xyz(0.0, 0.36, 0.0),
        GroundSurface::Cardboard,
    );
    if detail.visuals() {
        let mesh = torus(0.78, 0.36, 28, 12).transformed(Transform::from_xyz(0.0, 0.36, 0.0));
        toy.part("ring", mesh, Surface::tinted(SurfaceKind::Eraser, color));
    }
    toy
}

/// A paper cup with a lid and a bent straw, standing on the origin.
pub fn paper_cup(seed: u32, detail: Detail) -> Toy {
    let (low, high, height) = (2.9, 4.1, 11.5);
    let mut toy = Toy::new(PropKind::SodaCan, 9.0).tough(24.0);
    toy.solid(
        SolidShape::Hull {
            points: ring_points(low, 0.0, 16)
                .chain(ring_points(high + 0.15, height, 16))
                .chain(ring_points(high - 0.8, height + 0.7, 16))
                .collect(),
        },
        Transform::IDENTITY,
        GroundSurface::Paper,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xC0FE);
    let color = rng.pick(&[[206, 44, 50], [30, 110, 168], [34, 140, 96], [240, 150, 36]]);
    let radius = |y: f32| low + (high - low) * y / height;
    // Wall in rings of two colours: the stripes are cut exactly, not painted.
    let card = |c| Surface::tinted(SurfaceKind::BookCover, c);
    let (mut plain, mut stripes) = (MeshData::default(), MeshData::default());
    let bands = [0.0, 0.35, 3.2, 3.9, 4.3, 6.9, 7.3, 8.0, height];
    for (i, pair) in bands.windows(2).enumerate() {
        let line = [v(radius(pair[0]), pair[0]), v(radius(pair[1]), pair[1])];
        let ring = revolve(&Profile::line(&line), 56, high);
        let out = if matches!(i, 2 | 4 | 6) {
            &mut stripes
        } else {
            &mut plain
        };
        out.append(&ring, Transform::IDENTITY);
    }
    // Rolled foot and the recessed bottom.
    let foot = [
        v(0.0, 0.55),
        v(low - 0.22, 0.55),
        v(low - 0.14, 0.0),
        v(low, 0.0),
    ];
    plain.append(
        &revolve(&Profile::line(&foot), 56, low),
        Transform::IDENTITY,
    );
    toy.part("cup", plain, card([244, 240, 230]));
    toy.part("stripes", stripes, card(color));
    let ring = rounded_corners(
        &[
            (v(high - 0.10, height - 0.05), 0.0),
            (v(high + 0.20, height - 0.05), 0.10),
            (v(high + 0.20, height + 0.40), 0.16),
            (v(high - 0.45, height + 0.40), 0.12),
            (v(high - 0.65, height + 0.10), 0.10),
            (v(high - 1.0, height + 0.10), 0.12),
            (v(high - 1.25, height + 0.65), 0.20),
            (v(0.0, height + 0.65), 0.0),
        ],
        false,
        3,
    );
    toy.part(
        "lid",
        revolve(&Profile::line_with(&ring, 0.9), 56, high),
        Surface::tinted(SurfaceKind::ColorPlastic, [246, 246, 244]),
    );
    let lean = Vec3::new(0.10, 1.0, -0.06).normalize();
    let start = Vec3::new(0.4, height - 2.0, 0.3);
    let elbow = start + lean * 8.0;
    let mut points = vec![start, start + lean * 6.6];
    let side = Vec3::new(0.86, 0.5, 0.1).normalize();
    for k in 0..=8 {
        let t = k as f32 / 8.0;
        points.push(
            (elbow - lean)
                .lerp(elbow, t)
                .lerp(elbow.lerp(elbow + side, t), t),
        );
    }
    points.push(elbow + side * 3.6);
    toy.part(
        "straw",
        wire(&points, 0.32, 16),
        Surface::tinted(SurfaceKind::ColorPlastic, color),
    );
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn a_can_keeps_its_size_and_is_closed() {
        for seed in 0..5 {
            let toy = soda_can(seed, Detail::Full);
            let mut all = MeshData::default();
            for part in &toy.piece.parts {
                all.append(&part.mesh, part.transform);
            }
            let report = analyze(&all);
            assert!(
                report.open_edges == 0 && report.bad_numbers == 0,
                "{report:?}"
            );
            assert!(report.flipped < 4, "{report:?}");
            assert!(report.triangles < 11_000, "{}", report.triangles);
            assert!(
                (report.max.z - report.min.z - CAN_HEIGHT).abs() < 0.1,
                "{report:?}"
            );
            assert!((report.min.y + CAN_RADIUS).abs() < 0.05, "{report:?}");
        }
    }

    #[test]
    fn puddles_are_thin_closed_and_as_wide_as_asked() {
        for seed in 0..8 {
            let piece = puddle(13.0, seed, Detail::Full);
            let report = analyze(&piece.parts[0].mesh);
            assert_eq!(
                (report.open_edges, report.flipped),
                (0, 0),
                "{seed} {report:?}"
            );
            assert!(report.max.y < 0.4 && report.size().x > 20.0 && report.size().x < 42.0);
            assert!(report.triangles < 5_000, "{}", report.triangles);
        }
    }

    #[test]
    fn bowls_and_cups_are_sound() {
        for (name, toy, most) in [
            ("bowl", snack_bowl(8.0, false, 1, Detail::Full), 6_500),
            ("full bowl", snack_bowl(8.0, true, 2, Detail::Full), 18_000),
            ("cup", paper_cup(1, Detail::Full), 5_000),
            ("cereal", cereal_ring([220, 140, 60], Detail::Full), 900),
        ] {
            let mut triangles = 0;
            for part in &toy.piece.parts {
                let report = analyze(&part.mesh);
                triangles += report.triangles;
                assert!(
                    report.flipped == 0 && report.bad_numbers == 0,
                    "{name} {}: {report:?}",
                    part.name
                );
            }
            assert!(triangles < most, "{name}: {triangles}");
        }
    }
}
