//! Bigger flat things from the desk: a protractor to jump off and scissors.

use super::geom::carve::stamped;
use super::geom::poly::{arc, ellipse};
use super::geom::shapes::{cylinder, extrude};
use super::geom::{Face, Shape2, rounded_corners, text};
use super::toy::Toy;
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// A drawing seen from above: its `y` runs to `-Z`.
fn flat() -> Transform {
    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// A half round protractor of coloured plastic with raised ticks, lying flat. Its straight edge looks to `+Z`.
pub fn protractor(radius: f32, color: [u8; 3], detail: Detail) -> Toy {
    let thick = 0.28;
    let below = radius * 0.16;
    let mut toy = Toy::new(PropKind::Domino, radius * radius * 0.05).tough(35.0);
    let half: Vec<Vec3> = arc(Vec2::ZERO, radius, 0.0, PI, 14)
        .into_iter()
        .chain([v(-radius, -below), v(radius, -below)])
        .flat_map(|p| [0.0, thick].map(|y| Vec3::new(p.x, y, -p.y)))
        .collect();
    toy.solid(
        SolidShape::Hull { points: half },
        Transform::IDENTITY,
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut corners = vec![
        (v(-radius, -below), radius * 0.05),
        (v(radius, -below), radius * 0.05),
    ];
    corners.extend(
        arc(Vec2::ZERO, radius, 0.0, PI, 64)
            .into_iter()
            .map(|p| (p, 0.0)),
    );
    let outline = rounded_corners(&corners, true, 4);
    let inner = radius * 0.52;
    let mut hole = vec![
        (v(-inner, radius * 0.10), 0.3),
        (v(inner, radius * 0.10), 0.3),
    ];
    let from = (radius * 0.10 / inner).asin();
    let bow = arc(Vec2::ZERO, inner, from, PI - from, 36);
    hole.extend(bow[1..36].iter().map(|p| (*p, 0.0)));
    let hole = rounded_corners(&hole, true, 4);
    let body = extrude(&outline, &[hole], 0.0, thick, 0.06, 0.06, 2);
    toy.part(
        "body",
        body.transformed(flat()),
        Surface::tinted(SurfaceKind::ColorPlastic, color),
    );
    let bar = |a: f32, from: f32, to: f32, wide: f32| -> Shape2 {
        let out = Vec2::from_angle(a);
        let side = v(-out.y, out.x) * wide / 2.0;
        Shape2::solid(vec![
            out * from - side,
            out * to - side,
            out * to + side,
            out * from + side,
        ])
    };
    let edge = radius * 0.965;
    let mut marks = Vec::new();
    for degree in (0..=180).step_by(2) {
        let long = match degree {
            d if d % 30 == 0 => 0.16,
            d if d % 10 == 0 => 0.11,
            _ => 0.06,
        };
        let wide = if degree % 10 == 0 { 0.09 } else { 0.06 };
        let a = (degree as f32).to_radians();
        marks.push(bar(a, edge - radius * long, edge, wide));
        if degree % 30 == 0 {
            let shapes = text(&degree.to_string(), Face::Sans, radius * 0.085);
            let at = Vec2::from_angle(a) * radius * 0.70;
            // The numbers stand upright on the rays.
            let lean = Vec2::from_angle(a - FRAC_PI_2);
            marks.extend(
                shapes
                    .iter()
                    .map(|s| s.map(|p| at + lean.rotate(p - v(0.0, radius * 0.04)))),
            );
        }
    }
    marks.push(Shape2::solid(vec![
        v(-edge, -0.04),
        v(edge, -0.04),
        v(edge, 0.04),
        v(-edge, 0.04),
    ]));
    toy.part(
        "ticks",
        stamped(&marks, thick - 0.03, thick + 0.03).transformed(flat()),
        SurfaceKind::BlackPlastic,
    );
    toy
}

/// Scissors lying on the floor, `open` in radians between the blades, points to `-Z`, about 17 long.
pub fn scissors(open: f32, color: [u8; 3], detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Domino, 9.0);
    let half = |side: f32| {
        // The lower half lies the other way round.
        Transform::from_rotation(Quat::from_rotation_y(-side * open / 2.0))
            * Transform::from_scale(Vec3::new(side, 1.0, 1.0))
    };
    // Drawn for the right hand half: `x` right, `y` towards the point.
    let blade = [
        v(-0.55, -0.6),
        v(0.62, -1.1),
        v(0.78, 0.2),
        v(0.62, 4.5),
        v(0.10, 9.2),
        v(-0.12, 9.3),
        v(-0.22, 5.0),
        v(-0.42, 1.0),
    ];
    let shank = [v(-0.55, -0.6), v(0.62, -1.1), v(-0.55, -4.4), v(-1.5, -3.9)];
    let handle = (v(-2.15, -6.2), v(1.55, 2.35));
    let heights = |side: f32| {
        if side > 0.0 {
            (0.46, 0.64)
        } else {
            (0.27, 0.45)
        }
    };
    for side in [1.0, -1.0] {
        let (y0, y1) = heights(side);
        let place = half(side);
        let hull = |points: &[Vec2], y0: f32, y1: f32| SolidShape::Hull {
            points: points
                .iter()
                .flat_map(|p| [y0, y1].map(|y| place.transform_point(Vec3::new(p.x, y, -p.y))))
                .collect(),
        };
        let steel = GroundSurface::Metal;
        toy.solid(hull(&blade, y0, y1), Transform::IDENTITY, steel);
        toy.solid(hull(&shank, y0, y1), Transform::IDENTITY, steel);
        let ring = ellipse(handle.0, handle.1, 12);
        toy.solid(
            hull(&ring, 0.0, 0.92),
            Transform::IDENTITY,
            GroundSurface::HardPlastic,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let (mut metal, mut grips) = (MeshData::default(), MeshData::default());
    let mirrored = |mesh: &MeshData, side: f32| -> MeshData {
        // A mirror turns triangles inside out: swap two corners of each.
        let mut out = mesh.transformed(flat());
        if side < 0.0 {
            for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
                p.x = -p.x;
                n.x = -n.x;
            }
            for t in out.indices.as_chunks_mut::<3>().0 {
                t.swap(1, 2);
            }
        }
        out.transformed(Transform::from_rotation(Quat::from_rotation_y(
            -side * open / 2.0,
        )))
    };
    for side in [1.0, -1.0] {
        let (y0, y1) = heights(side);
        let mut outline: Vec<(Vec2, f32)> = blade.iter().map(|p| (*p, 0.12)).collect();
        // Blade and shank in one: replace the two corners at the pivot by the way down to the handle.
        outline.splice(
            0..2,
            [
                (v(-0.62, 0.0), 0.5),
                (v(-0.75, -1.4), 0.6),
                (v(-1.75, -3.6), 0.4),
                (v(-0.95, -4.4), 0.2),
                (v(0.15, -2.6), 0.8),
                (v(0.66, -0.9), 0.5),
            ],
        );
        let outline = rounded_corners(&outline, true, 4);
        metal.append(
            &mirrored(&extrude(&outline, &[], y0, y1, 0.035, 0.035, 1), side),
            Transform::IDENTITY,
        );
        // A handle: a thick oval ring with a sleeve that holds the shank.
        let (center, radii) = handle;
        let lean = Vec2::from_angle(0.22);
        let turned = |ring: Vec<Vec2>| -> Vec<Vec2> {
            ring.iter()
                .map(|p| center + lean.rotate(*p - center))
                .collect()
        };
        let outer = turned(ellipse(center, radii, 48));
        let inner = turned(ellipse(center + v(0.0, -0.08), radii - v(0.62, 0.64), 40));
        grips.append(
            &mirrored(&extrude(&outer, &[inner], 0.0, 0.92, 0.24, 0.24, 4), side),
            Transform::IDENTITY,
        );
        let sleeve = rounded_corners(
            &[
                (v(-2.2, -4.5), 0.3),
                (v(-0.7, -4.7), 0.3),
                (v(-0.35, -2.9), 0.35),
                (v(-1.25, -2.55), 0.35),
            ],
            true,
            4,
        );
        grips.append(
            &mirrored(
                &extrude(&sleeve, &[], y0 - 0.16, y1 + 0.16, 0.12, 0.12, 3),
                side,
            ),
            Transform::IDENTITY,
        );
    }
    let screw = cylinder(0.42, 0.60, 0.07, 24);
    metal.append(&screw, Transform::from_xyz(0.0, 0.17, 0.0));
    let slot = crate::mesh::rounded_box(Vec3::new(0.30, 0.03, 0.045), 0.01, 1);
    toy.part(
        "slot",
        slot.transformed(
            Transform::from_xyz(0.0, 0.76, 0.0).with_rotation(Quat::from_rotation_y(0.6)),
        ),
        SurfaceKind::BlackPlastic,
    );
    toy.part("blades", metal, SurfaceKind::BrushedSteel);
    toy.part(
        "handles",
        grips,
        Surface::tinted(SurfaceKind::ColorPlastic, color),
    );
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn flat_things_are_sound() {
        for (name, toy, most) in [
            (
                "protractor",
                protractor(7.5, [250, 150, 40], Detail::Full),
                6_500,
            ),
            (
                "scissors",
                scissors(0.6, [220, 50, 50], Detail::Full),
                7_000,
            ),
        ] {
            let mut all = MeshData::default();
            for part in &toy.piece.parts {
                let report = analyze(&part.mesh);
                assert!(
                    report.flipped < 3 && report.bad_numbers == 0,
                    "{name}: {report:?}"
                );
                assert!(
                    part.name == "ticks" || report.open_edges == 0,
                    "{name} {}: {report:?}",
                    part.name
                );
                all.append(&part.mesh, part.transform);
            }
            let report = analyze(&all);
            println!(
                "{name}: {} triangles, {:.1}",
                report.triangles,
                report.size()
            );
            assert!(report.triangles < most, "{name}: {}", report.triangles);
            assert!(
                report.min.y > -0.01 && report.max.y < 1.0,
                "{name}: {report:?}"
            );
            assert!(report.volume > 0.0, "{name}: {report:?}");
        }
    }
}
