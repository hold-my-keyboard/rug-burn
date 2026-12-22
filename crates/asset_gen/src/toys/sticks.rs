//! Building sticks: coloured rods that plug into wooden spools. Any frame of points and links can be built; the
//! gate and the crane are ready to place.

use super::geom::shapes::cylinder;
use super::geom::{Profile, Rng, revolve, rounded_corners};
use super::toy::Toy;
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;

const ROD: f32 = 0.36;
const SPOOL_RADIUS: f32 = 1.35;
const SPOOL_WIDTH: f32 = 1.1;

/// Rods of one length have one colour, as in every good building set.
const COLORS: [[u8; 3]; 5] = [
    [226, 82, 44],
    [242, 186, 44],
    [48, 128, 190],
    [74, 160, 92],
    [176, 70, 130],
];

/// A frame of rods between points. The lowest points should be [`SPOOL_RADIUS`] above the floor.
pub fn stick_frame(points: &[Vec3], links: &[(usize, usize)], detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Pencil, 0.0).tough(90.0);
    let spool = rounded_corners(
        &[
            (Vec2::new(0.24, 0.0), 0.05),
            (Vec2::new(SPOOL_RADIUS, 0.0), 0.16),
            (Vec2::new(SPOOL_RADIUS, 0.30), 0.10),
            (Vec2::new(SPOOL_RADIUS - 0.16, 0.38), 0.08),
            (Vec2::new(SPOOL_RADIUS - 0.16, SPOOL_WIDTH - 0.38), 0.08),
            (Vec2::new(SPOOL_RADIUS, SPOOL_WIDTH - 0.30), 0.10),
            (Vec2::new(SPOOL_RADIUS, SPOOL_WIDTH), 0.16),
            (Vec2::new(0.24, SPOOL_WIDTH), 0.05),
        ],
        true,
        2,
    );
    let spool = revolve(&Profile::ring_with(&spool, 0.8), 26, SPOOL_RADIUS);
    let mut wood = MeshData::default();
    let mut rods = COLORS.map(|_| MeshData::default());
    for (i, at) in points.iter().enumerate() {
        // The flat sides of a spool look along the normal of the plane its rods lie in.
        let mut ways = links.iter().filter_map(|&(a, b)| match i {
            _ if a == i => Some(points[b] - points[a]),
            _ if b == i => Some(points[a] - points[b]),
            _ => None,
        });
        let first = ways.next().unwrap_or(Vec3::X).normalize_or(Vec3::X);
        let axis = ways
            .map(|w| first.cross(w.normalize_or(first)))
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .filter(|c| c.length_squared() > 0.01)
            .map_or_else(|| first.any_orthonormal_vector(), Vec3::normalize);
        let turn = Quat::from_rotation_arc(Vec3::Y, axis);
        let place = Transform::from_translation(*at).with_rotation(turn);
        toy.solid(
            SolidShape::Cylinder {
                radius: SPOOL_RADIUS,
                height: SPOOL_WIDTH,
            },
            place,
            GroundSurface::Hardwood,
        );
        toy.mass += 2.6;
        if detail.visuals() {
            wood.append(
                &spool,
                place * Transform::from_xyz(0.0, -SPOOL_WIDTH / 2.0, 0.0),
            );
        }
    }
    for &(a, b) in links {
        let (from, to) = (points[a], points[b]);
        let length = from.distance(to);
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        toy.solid(
            SolidShape::Cylinder {
                radius: ROD,
                height: length,
            },
            Transform::from_translation((from + to) / 2.0).with_rotation(turn),
            GroundSurface::Hardwood,
        );
        toy.mass += length * 0.05;
        if detail.visuals() {
            let out = &mut rods[(length * 0.45) as usize % COLORS.len()];
            // The ends sit in the rims of the spools.
            let gap = SPOOL_RADIUS * 0.45;
            let rod = cylinder(ROD, length - 2.0 * gap, 0.08, 14);
            out.append(
                &rod,
                Transform::from_translation(from)
                    .with_rotation(turn)
                    .mul_transform(Transform::from_xyz(0.0, gap, 0.0)),
            );
        }
    }
    if detail.visuals() {
        toy.part("spools", wood, SurfaceKind::PineRaw);
        for (mesh, color) in rods.into_iter().zip(COLORS) {
            if !mesh.is_empty() {
                toy.part(
                    "rods",
                    mesh,
                    Surface::tinted(SurfaceKind::PaintedWood, color),
                );
            }
        }
    }
    toy
}

/// A gate to drive through, `width` and `height` inside, spanning `X`: two towers with a lattice above.
pub fn stick_gate(width: f32, height: f32, detail: Detail) -> Toy {
    let (r, deep) = (SPOOL_RADIUS, 3.2);
    let tower = 5.0;
    let inner = width / 2.0 + r;
    let top = height + r;
    let mut points = Vec::new();
    let mut links = Vec::new();
    for (k, z) in [-deep, deep].into_iter().enumerate() {
        let base = k * 10;
        for side in [-1.0, 1.0] {
            // Outer foot, inner foot, half way up, at the top.
            points.push(Vec3::new(side * (inner + tower), r, z));
            points.push(Vec3::new(side * inner, r, z));
            points.push(Vec3::new(side * inner, (r + top) / 2.0, z));
            points.push(Vec3::new(side * inner, top, z));
        }
        points.push(Vec3::new(0.0, top, z));
        points.push(Vec3::new(0.0, top + 5.0, z));
        let at = |i: usize| base + i;
        for s in [0, 4] {
            links.extend([(s, s + 2), (s + 1, s + 2), (s + 2, s + 3)].map(|(a, b)| (at(a), at(b))));
            links.extend([(s + 3, 8), (s + 3, 9)].map(|(a, b)| (at(a), at(b))));
        }
        links.push((at(8), at(9)));
    }
    // Rods from the front frame to the one behind.
    links.extend([0, 1, 3, 4, 5, 7, 9].map(|i| (i, i + 10)));
    stick_frame(&points, &links, detail)
}

/// A crane with a leaning jib and a hook on a string, about 26 high.
pub fn stick_crane(seed: u32, detail: Detail) -> Toy {
    // The lowest spools lie flat on the floor.
    let foot = SPOOL_WIDTH / 2.0;
    let mut rng = Rng::new(seed ^ 0xC4A2);
    let half = 4.2;
    let mut points = Vec::new();
    let mut links = Vec::new();
    for level in 0..3 {
        let y = foot + level as f32 * 7.2;
        let wide = half * (1.0 - level as f32 * 0.16);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            points.push(Vec3::new(x * wide, y, z * wide));
        }
        let base = level * 4;
        links.extend((0..4).map(|i| (base + i, base + (i + 1) % 4)));
        if level > 0 {
            links.extend((0..4).map(|i| (base - 4 + i, base + i)));
            // One brace per side, leaning the other way on every level.
            links.push((base - 4 + level % 2, base + (level + 1) % 2));
            links.push((base - 2 + level % 2, base + 2 + (level + 1) % 2));
        }
    }
    let reach = rng.range(12.0, 15.0);
    let tip = points.len();
    points.push(Vec3::new(0.0, foot + 14.4 + 7.5, -reach));
    points.push(Vec3::new(0.0, foot + 14.4 + 8.5, 2.0));
    links.extend([
        (8, tip),
        (9, tip),
        (10, tip + 1),
        (11, tip + 1),
        (tip, tip + 1),
    ]);
    let mut toy = stick_frame(&points, &links, detail);
    if detail.visuals() {
        let end = points[tip];
        let low = end.y * 0.42;
        let string = [
            end - Vec3::Y * SPOOL_RADIUS * 0.9,
            Vec3::new(end.x, low + 1.0, end.z),
        ];
        toy.part(
            "string",
            super::stationery::wire(&string, 0.07, 6),
            Surface::tinted(SurfaceKind::Knit, [240, 232, 214]),
        );
        let hook: Vec<Vec3> = (0..=18)
            .map(|k| {
                let a = 1.75 - 4.3 * k as f32 / 18.0;
                Vec3::new(end.x + 0.75 * a.cos(), low + 0.75 * a.sin(), end.z)
            })
            .collect();
        let steel = super::stationery::wire(&hook, 0.15, 10);
        toy.part("hook", steel, SurfaceKind::BrushedSteel);
    }
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn frames_stand_on_the_floor_and_leave_the_gate_open() {
        for (name, toy) in [
            ("gate", stick_gate(16.0, 12.0, Detail::Full)),
            ("crane", stick_crane(1, Detail::Full)),
        ] {
            let mut all = MeshData::default();
            for part in &toy.piece.parts {
                all.append(&part.mesh, part.transform);
            }
            let report = analyze(&all);
            println!(
                "{name}: {} triangles, {:.1}, mass {:.0}",
                report.triangles,
                report.size(),
                toy.mass
            );
            assert!(
                report.open_edges == 0 && report.flipped < 4,
                "{name}: {report:?}"
            );
            assert!(
                report.min.y.abs() < 0.05 && report.triangles < 40_000,
                "{name}: {report:?}"
            );
        }
        let gate = stick_gate(16.0, 12.0, Detail::Full);
        for part in &gate.piece.parts {
            for p in &part.mesh.positions {
                assert!(p.x.abs() > 7.9 || p.y > 11.9, "{p} is in the way");
            }
        }
    }
}
