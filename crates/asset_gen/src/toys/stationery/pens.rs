//! Everything to write and draw with.

use super::{PAINTS, lying};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::shapes::{cylinder, extrude};
use crate::toys::geom::{Profile, Rng, revolve, rounded_corners};
use crate::toys::toy::{Toy, ring_points};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A hexagonal pencil lying along `Z`, sharpened tip towards `-Z`, origin in the middle of its length and
/// thickness.
pub fn pencil(length: f32, seed: u32, detail: Detail) -> Toy {
    let mut rng = Rng::new(seed ^ 0x9E2C);
    // Across the flats of the hexagon.
    let flat = 0.36;
    let mut toy = Toy::new(PropKind::Pencil, 1.0 + length * 0.05)
        .tough(18.0)
        .rest(flat);
    let half = length / 2.0;
    let tip = 2.1;
    toy.solid(
        SolidShape::Hull {
            points: ring_points(0.40, -half, 6)
                .chain(ring_points(0.40, half - tip, 6))
                .chain([Vec3::Y * half])
                .collect(),
        },
        lying(),
        GroundSurface::Hardwood,
    );
    if !detail.visuals() {
        return toy;
    }
    let paint = rng.pick(&PAINTS);
    let has_eraser = rng.chance(0.7);
    let ferrule = if has_eraser { 1.5 } else { 0.0 };
    let place = lying() * Transform::from_xyz(0.0, -half, 0.0);

    // The hexagon meets the cone of the sharpener in six arches: follow both surfaces row by row.
    let corner = flat / (PI / 6.0).cos();
    let hexagon = |a: f32| {
        // Distance from the axis to a rounded hexagon.
        let local = (a.rem_euclid(PI / 3.0) - PI / 6.0).abs();
        (flat / local.cos()).min(corner * 0.975)
    };
    let (cone_top, lead) = (length, 0.55);
    let slope = 0.40 / tip;
    let cone = |y: f32| (cone_top - y) * slope * 1.02;
    let steps = 48;
    let angle = |i: u32| i as f32 / steps as f32 * TAU;
    // Paint: from the ferrule to where the cone cuts it.
    let mut painted = MeshData::default();
    let mut wood = MeshData::default();
    let edge = |i: u32| cone_top - hexagon(angle(i)) / (slope * 1.02);
    for i in 0..=steps {
        let a = angle(i);
        let r = hexagon(a);
        let radial = Vec3::new(a.cos(), 0.0, a.sin());
        // The flats keep their own normal, only the corners are round.
        let flat_angle = (a / (PI / 3.0)).floor() * PI / 3.0 + PI / 6.0;
        let local = (a.rem_euclid(PI / 3.0) - PI / 6.0) / (PI / 6.0);
        let normal_angle = flat_angle + (PI / 6.0) * local.signum() * local.abs().powi(6);
        let normal = Vec3::new(normal_angle.cos(), 0.0, normal_angle.sin());
        let u = a * flat;
        for y in [ferrule, length * 0.5, edge(i)] {
            painted.vertex(radial * r + Vec3::Y * y, normal, Vec2::new(u, y));
        }
        let lean = (radial + Vec3::Y * slope).normalize();
        for y in [edge(i), cone_top - lead * 2.2, cone_top - lead] {
            let r = if y == edge(i) { r } else { cone(y) };
            wood.vertex(radial * r + Vec3::Y * y, lean, Vec2::new(u, y));
        }
    }
    for mesh in [&mut painted, &mut wood] {
        for i in 0..steps {
            for k in 0..2 {
                let a = i * 3 + k;
                mesh.triangle(a, a + 1, a + 4);
                mesh.triangle(a, a + 4, a + 3);
            }
        }
    }
    let r = cone(cone_top - lead);
    let point = rounded_corners(
        &[
            (Vec2::new(0.0, cone_top - lead - 0.02), 0.0),
            (Vec2::new(r, cone_top - lead), 0.0),
            (Vec2::new(0.05, cone_top - 0.06), 0.05),
            (Vec2::new(0.0, cone_top - 0.03), 0.0),
        ],
        true,
        2,
    );
    let graphite = revolve(&Profile::ring(&point), 24, r);

    let mut metal = MeshData::default();
    let mut rubber = MeshData::default();
    if has_eraser {
        // Crimped rings and a row of dents.
        let mut line = vec![(Vec2::new(0.0, 0.62), 0.0), (Vec2::new(0.41, 0.62), 0.03)];
        for k in 0..5 {
            let y = 0.72 + k as f32 * 0.17;
            line.push((Vec2::new(0.41, y), 0.03));
            line.push((Vec2::new(0.375, y + 0.06), 0.02));
            line.push((Vec2::new(0.41, y + 0.12), 0.03));
        }
        line.push((Vec2::new(0.405, ferrule + 0.05), 0.02));
        line.push((Vec2::new(0.0, ferrule + 0.05), 0.0));
        let ring = rounded_corners(&line, true, 1);
        metal = revolve(&Profile::ring_with(&ring, 0.9), 36, 0.41);
        rubber = cylinder(0.36, 0.72, 0.09, 28);
    } else {
        // A dipped end instead.
        let ring: Vec<Vec2> = (0..steps)
            .map(|i| Vec2::from_angle(angle(i)) * hexagon(angle(i)))
            .collect();
        let end = extrude(&ring, &[], -0.10, 0.02, 0.0, 0.07, 2);
        painted.append(
            &end,
            Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
        );
    }
    toy.part(
        "paint",
        painted.transformed(place),
        Surface::tinted(SurfaceKind::PencilPaint, paint),
    );
    toy.part("wood", wood.transformed(place), SurfaceKind::PineRaw);
    toy.part("lead", graphite.transformed(place), SurfaceKind::Graphite);
    toy.part(
        "ferrule",
        metal.transformed(place),
        SurfaceKind::BrushedSteel,
    );
    let pink = Surface::tinted(SurfaceKind::Eraser, [232, 128, 130]);
    toy.part("eraser", rubber.transformed(place), pink);
    toy
}

/// A wax crayon with a paper sleeve, lying along `Z`, tip towards `-Z`, origin in its middle.
pub fn crayon(seed: u32, detail: Detail) -> Toy {
    let mut rng = Rng::new(seed ^ 0xC3A0);
    let (radius, length) = (0.62, 9.6);
    let half = length / 2.0;
    let mut toy = Toy::new(PropKind::Pencil, 1.6).tough(10.0).rest(radius);
    toy.solid(
        SolidShape::Hull {
            points: ring_points(radius, -half, 10)
                .chain(ring_points(radius, half - 1.5, 10))
                .chain(ring_points(0.25, half, 6))
                .collect(),
        },
        lying(),
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let color = rng.pick(&PAINTS);
    let v = Vec2::new;
    // A used tip is worn at an angle; a new one is a clean cone.
    let worn = rng.range(0.0, 0.4);
    let wax = rounded_corners(
        &[
            (v(0.0, -half), 0.0),
            (v(radius - 0.04, -half), 0.08),
            (v(radius - 0.04, half - 1.45), 0.02),
            (v(radius - 0.10, half - 1.38), 0.04),
            (v(0.26 + worn * 0.4, half - worn), 0.08),
            (v(0.0, half - worn), 0.0),
        ],
        true,
        2,
    );
    toy.part(
        "wax",
        revolve(&Profile::ring(&wax), 28, radius).transformed(lying()),
        Surface::tinted(SurfaceKind::Eraser, color),
    );
    let sleeve = |from: f32, to: f32, r: f32| {
        crate::toys::geom::shapes::tube(r, r - 0.07, to - from, 0.02, 32)
            .transformed(lying() * Transform::from_xyz(0.0, from, 0.0))
    };
    let pale = color.map(|c| (u16::from(c) * 3 / 5 + 100).min(255) as u8);
    toy.part(
        "sleeve",
        sleeve(-half + 0.35, half - 1.75, radius),
        Surface::tinted(SurfaceKind::BookCover, pale),
    );
    let mut bands = MeshData::default();
    for (from, to) in [(-half + 0.55, -half + 0.85), (half - 2.25, half - 1.95)] {
        bands.append(&sleeve(from, to, radius + 0.012), Transform::IDENTITY);
    }
    toy.part(
        "bands",
        bands,
        Surface::tinted(SurfaceKind::BookCover, [30, 30, 34]),
    );
    toy
}

/// A felt-tip marker with its cap on, lying along `Z`, cap towards `-Z`, origin in its middle.
pub fn marker(seed: u32, detail: Detail) -> Toy {
    let mut rng = Rng::new(seed ^ 0x3A2C);
    let (radius, length) = (0.92, 13.6);
    let half = length / 2.0;
    let mut toy = Toy::new(PropKind::Pencil, 3.0).tough(35.0).rest(radius);
    toy.solid(
        SolidShape::Cylinder {
            radius,
            height: length,
        },
        lying(),
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let color = rng.pick(&PAINTS);
    let v = Vec2::new;
    let body = rounded_corners(
        &[
            (v(0.0, -half), 0.0),
            (v(radius * 0.72, -half), 0.10),
            (v(radius * 0.80, -half + 0.5), 0.05),
            (v(radius * 0.96, -half + 0.7), 0.10),
            (v(radius * 0.96, 1.6), 0.04),
            (v(0.0, 1.6), 0.0),
        ],
        true,
        2,
    );
    let plastic = |c| Surface::tinted(SurfaceKind::ColorPlastic, c);
    toy.part(
        "body",
        revolve(&Profile::ring(&body), 32, radius).transformed(lying()),
        plastic([242, 242, 238]),
    );
    // The cap has fine grips.
    let ring: Vec<Vec2> = (0..64)
        .map(|i| {
            let grip = if i % 2 == 0 { 0.0 } else { 0.035 };
            Vec2::from_angle(i as f32 / 64.0 * TAU) * (radius - grip)
        })
        .collect();
    let mut hood = extrude(&ring, &[], 1.45, half - 0.4, 0.06, 0.04, 2);
    let top = rounded_corners(
        &[
            (v(0.0, half - 0.45), 0.0),
            (v(radius * 0.86, half - 0.45), 0.0),
            (v(radius * 0.74, half), 0.12),
            (v(0.0, half), 0.0),
        ],
        true,
        3,
    );
    let turned = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
    hood.append(&revolve(&Profile::ring(&top), 32, radius), turned);
    // Pocket clip.
    hood.append(
        &rounded_box(Vec3::new(0.26, 0.10, 1.9), 0.06, 2),
        Transform::from_xyz(0.0, radius + 0.16, half - 2.5),
    );
    hood.append(
        &rounded_box(Vec3::new(0.26, 0.22, 0.22), 0.05, 2),
        Transform::from_xyz(0.0, radius + 0.04, half - 0.85),
    );
    // `extrude` runs along `+Z`; the cap points to `-Z`.
    let about = Transform::from_rotation(Quat::from_rotation_y(PI));
    toy.part("cap", hood.transformed(about), plastic(color));
    // A label with a stripe in the colour of the ink.
    let mut label = crate::toys::geom::shapes::tube(radius * 0.975, radius * 0.94, 5.4, 0.01, 40);
    label = label.transformed(lying() * Transform::from_xyz(0.0, -half + 1.6, 0.0));
    toy.part(
        "label",
        label,
        Surface::tinted(SurfaceKind::BookCover, color),
    );
    toy
}
