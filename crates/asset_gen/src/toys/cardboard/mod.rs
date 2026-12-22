//! Things made of cardboard: corrugated sheets, a tunnel with flaps, shoeboxes, tubes, and sticky tape.

mod shoebox;
mod tunnel;

pub use shoebox::{shoebox, shoebox_lid};
pub use tunnel::{TUNNEL_RAMP, TunnelSpec, cardboard_tunnel};

use super::geom::carve::stamped;
use super::geom::shapes::{extrude, tube};
use super::geom::{Rng, Shape2};
use super::toy::{Toy, density};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Length of one wave of the corrugation compared with the thickness of the board.
const FLUTE: f32 = 1.45;
/// Thickness of the flat paper on both faces, compared with the board.
const LINER: f32 = 0.11;
/// How deep one can look into the open flutes.
const OPEN_DEPTH: f32 = 1.4;
/// Marker on cardboard.
const INK: Surface = Surface::tinted(SurfaceKind::PaintedWood, [44, 38, 40]);

/// A corrugated board in the `XY` plane, `size` wide and high, centred on the origin, its faces at `z = 0` and
/// `z = thickness`. The flutes run along `Y`: their waves show at the upper and the lower edge.
fn fluted_board(size: Vec2, thickness: f32, holes: &[Vec<Vec2>]) -> MeshData {
    let half = size / 2.0;
    let depth = OPEN_DEPTH.min(size.y * 0.2);
    let rect = |lo: Vec2, hi: Vec2| vec![lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    let mut out = extrude(
        &rect(
            Vec2::new(-half.x, -half.y + depth),
            Vec2::new(half.x, half.y - depth),
        ),
        holes,
        0.0,
        thickness,
        0.0,
        0.0,
        1,
    );
    let liner = thickness * LINER;
    for (lo, hi) in [(-half.y, -half.y + depth), (half.y - depth, half.y)] {
        let strip = rect(Vec2::new(-half.x, lo), Vec2::new(half.x, hi));
        for (z0, z1) in [(0.0, liner), (thickness - liner, thickness)] {
            out.append(
                &extrude(&strip, &[], z0, z1, 0.0, 0.0, 1),
                Transform::IDENTITY,
            );
        }
        out.append(&waves(size.x, thickness, lo, hi), Transform::IDENTITY);
    }
    out
}

/// The wavy sheet between the two faces, `width` wide, from `y0` to `y1`.
fn waves(width: f32, thickness: f32, y0: f32, y1: f32) -> MeshData {
    let mut out = MeshData::default();
    // The slanted ends of the sheet stay inside the faces.
    let width = width - thickness * 0.1;
    let count = (width / (thickness * FLUTE)).round().max(1.0);
    let steps = (count * 10.0) as u32;
    let paper = thickness * LINER * 0.7;
    let swing = thickness / 2.0 - thickness * LINER - paper * 0.3;
    // Middle line and normal of the sheet.
    let at = |i: u32| {
        let t = i as f32 / steps as f32;
        let phase = t * count * TAU;
        let slope = swing * count * TAU / width * phase.cos();
        (
            Vec2::new((t - 0.5) * width, thickness / 2.0 + swing * phase.sin()),
            Vec2::new(-slope, 1.0).normalize(),
        )
    };
    let mut along = 0.0;
    for i in 0..=steps {
        let (p, n) = at(i);
        if i > 0 {
            along += p.distance(at(i - 1).0);
        }
        for side in [1.0, -1.0] {
            let q = p + n * paper * 0.5 * side;
            for y in [y0, y1] {
                out.vertex(
                    Vec3::new(q.x, y, q.y),
                    Vec3::new(n.x, 0.0, n.y) * side,
                    Vec2::new(along, y),
                );
            }
        }
        // The cut edges.
        for (y, facing) in [(y0, Vec3::NEG_Y), (y1, Vec3::Y)] {
            for side in [1.0, -1.0] {
                let q = p + n * paper * 0.5 * side;
                out.vertex(Vec3::new(q.x, y, q.y), facing, q);
            }
        }
    }
    for i in 0..steps {
        let (a, b) = (i * 8, i * 8 + 8);
        // Upper side, lower side, front cut, back cut.
        for (p, q, r, s) in [
            (a, a + 1, b + 1, b),
            (a + 3, a + 2, b + 2, b + 3),
            (a + 5, a + 4, b + 4, b + 5),
            (a + 6, a + 7, b + 7, b + 6),
        ] {
            out.triangle(p, s, r);
            out.triangle(p, r, q);
        }
    }
    // The long ends: upper front, upper back, lower back, lower front.
    for (first, facing_right) in [(0, false), (steps * 8, true)] {
        let mut corners =
            [first, first + 1, first + 3, first + 2].map(|i| out.positions[i as usize]);
        if facing_right {
            corners.reverse();
        }
        out.quad(corners, corners.map(|p| Vec2::new(p.z, p.y)));
    }
    out
}

/// Stands a board drawn in `XY` up as a floor: `X` stays, `Y` becomes `-Z`, its faces look up and down.
fn flat() -> Transform {
    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// A corrugated sheet lying on the origin, `size` is width (`x`), thickness and length (`z`). The waves show on
/// the long sides. Propped up it is a ramp.
pub fn cardboard_sheet(size: Vec3, seed: u32, detail: Detail) -> Toy {
    let mass = (size.element_product() * density::CARDBOARD).max(1.0);
    let mut toy = Toy::new(PropKind::Cardboard, mass).tough(40.0);
    toy.standing_box(size, GroundSurface::Cardboard);
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xCA2D);
    // Drawn with the flutes along `Y`, so the long side has to be `X`.
    let turn = flat() * Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2));
    let board = fluted_board(Vec2::new(size.z, size.x), size.y, &[]);
    toy.part("board", board.transformed(turn), SurfaceKind::Cardboard);
    // Arrows drawn with a marker point the way up.
    let top = Transform::from_xyz(0.0, size.y, 0.0) * flat();
    let w = size.x * 0.24;
    let v = Vec2::new;
    let arrow = [
        v(-w, -w * 0.5),
        v(0.0, w * 0.5),
        v(w, -w * 0.5),
        v(w, 0.05),
        v(0.0, w * 1.05),
        v(-w, 0.05),
    ];
    let mut ink = MeshData::default();
    let count = (size.z / 14.0).floor().max(1.0) as i32;
    for i in 0..count {
        let y = (i as f32 - (count - 1) as f32 / 2.0) * 13.0;
        let lean = rng.range(-0.06, 0.06);
        let shape = Shape2::solid(
            arrow
                .map(|p| Vec2::from_angle(lean).rotate(p) + v(0.0, y))
                .to_vec(),
        );
        ink.append(&stamped(&[shape], -0.03, 0.03), top);
    }
    toy.part("ink", ink, INK);
    toy
}

/// A cardboard tube open at both ends, lying along `Z` on the ground, origin on the ground in its middle. Its solid
/// is hollow: small cars fit through if `inner` is 5 or more.
pub fn cardboard_tube(inner: f32, wall: f32, length: f32, detail: Detail) -> Piece {
    let mut piece = Piece::default();
    let outer = inner + wall;
    let up = Vec3::Y * outer;
    let segments = 32u32;
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    for i in 0..=segments {
        let d = Vec2::from_angle(i as f32 / segments as f32 * TAU);
        for (r, z) in [
            (inner, -length / 2.0),
            (inner, length / 2.0),
            (outer, length / 2.0),
            (outer, -length / 2.0),
        ] {
            positions.push(Vec3::new(d.x * r, d.y * r, z) + up);
        }
    }
    for i in 0..segments {
        let (a, b) = (i * 4, i * 4 + 4);
        for k in 0..4 {
            let n = (k + 1) % 4;
            triangles.push([a + k, a + n, b + n]);
            triangles.push([a + k, b + n, b + k]);
        }
    }
    piece.solids.push(Solid {
        shape: SolidShape::Mesh {
            positions,
            triangles,
        },
        transform: Transform::IDENTITY,
        ground: GroundSurface::Cardboard,
    });
    if detail.visuals() {
        let mut mesh = tube(outer, inner, length, 0.06, 48);
        // The seam where the paper was wound on runs round like a thread.
        for p in &mut mesh.positions {
            let r = Vec2::new(p.x, p.z).length();
            let turn = p.z.atan2(p.x) / TAU;
            let seam = (p.y / (outer * 2.2) - turn).rem_euclid(1.0);
            if seam < 0.02 && r > outer - 0.01 {
                (p.x, p.z) = (p.x * 0.99, p.z * 0.99);
            }
        }
        let lying = Transform::from_translation(up + Vec3::Z * length / 2.0) * flat();
        piece.add_part(
            "tube",
            mesh.transformed(lying),
            SurfaceKind::Cardboard,
            Transform::IDENTITY,
        );
    }
    piece
}

/// A roll of sticky tape lying on its side, with a loose end.
pub fn tape_roll(radius: f32, width: f32, detail: Detail) -> Toy {
    let hole = radius * 0.62;
    let mut toy = Toy::new(
        PropKind::Cardboard,
        (radius * radius * width * 0.12).max(1.5),
    )
    .tough(60.0);
    toy.solid(
        SolidShape::Cylinder {
            radius,
            height: width,
        },
        Transform::from_xyz(0.0, width / 2.0, 0.0),
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let amber = Surface::tinted(SurfaceKind::ColorPlastic, [214, 176, 104]);
    let mut roll = tube(radius, hole + 0.28, width * 0.94, 0.04, 56);
    roll = roll.transformed(Transform::from_xyz(0.0, width * 0.03, 0.0));
    // The end has come off a little.
    let steps = 10;
    let mut outer = Vec::new();
    let mut inner = Vec::new();
    for k in 0..=steps {
        let a = 0.9 * k as f32 / steps as f32;
        let away = radius + 0.02 + 0.5 * a * a * radius * 0.35;
        outer.push(Vec2::from_angle(a) * (away + 0.05));
        inner.push(Vec2::from_angle(a) * (away - 0.03));
    }
    inner.reverse();
    outer.extend(inner);
    let end = extrude(&outer, &[], width * 0.04, width * 0.96, 0.0, 0.0, 1);
    roll.append(&end, flat());
    toy.part("tape", roll, amber);
    toy.part(
        "core",
        tube(hole + 0.3, hole, width, 0.05, 48),
        SurfaceKind::Cardboard,
    );
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::geom::poly::circle;

    fn sound(name: &str, piece: &Piece, most: usize) {
        let mut triangles = 0;
        for part in &piece.parts {
            let report = analyze(&part.mesh);
            triangles += report.triangles;
            assert_eq!(report.bad_numbers, 0, "{name} {}: {report:?}", part.name);
            assert!(report.flipped <= 4, "{name} {}: {report:?}", part.name);
            // The lining is the inside of a box.
            let inside = matches!(part.name, "lining" | "tissue");
            assert!(
                inside || report.volume > 0.0,
                "{name} {}: {report:?}",
                part.name
            );
        }
        println!("{name}: {} parts, {triangles} triangles", piece.parts.len());
        assert!(triangles < most, "{name}: {triangles}");
    }

    #[test]
    fn a_fluted_board_is_closed() {
        let hole = circle(Vec2::new(1.0, 2.0), 1.0, 20);
        let report = analyze(&fluted_board(Vec2::new(13.0, 34.0), 1.0, &[hole]));
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.size() - Vec3::new(13.0, 34.0, 1.0)).length() < 1e-3);
        assert!(report.volume > 13.0 * 28.0 && report.volume < 13.0 * 34.0);
    }

    #[test]
    fn cardboard_things_are_sound() {
        sound(
            "sheet",
            &cardboard_sheet(Vec3::new(13.0, 1.0, 34.0), 1, Detail::Full).piece,
            4_000,
        );
        sound(
            "tunnel",
            &cardboard_tunnel(&TunnelSpec::default(), 1, Detail::Full),
            20_000,
        );
        let size = Vec3::new(33.0, 12.0, 20.0);
        for seed in 0..4 {
            sound(
                "shoebox",
                &shoebox(size, seed, true, Detail::Full).piece,
                12_000,
            );
            sound("lid", &shoebox_lid(size, seed, Detail::Full).piece, 4_000);
        }
        sound("tube", &cardboard_tube(5.5, 0.4, 40.0, Detail::Full), 4_000);
        sound("tape", &tape_roll(4.2, 1.9, Detail::Full).piece, 4_000);
    }

    #[test]
    fn a_tunnel_has_the_inside_that_was_asked_for() {
        let spec = TunnelSpec::default();
        let piece = cardboard_tunnel(&spec, 3, Detail::SolidsOnly);
        // Nothing reaches into the free space between the walls.
        for solid in &piece.solids {
            let SolidShape::Box { half } = &solid.shape else {
                continue;
            };
            let at = solid.transform.translation;
            if at.z.abs() > 1.0 {
                continue;
            }
            let free_x = at.x.abs() - half.x >= spec.width / 2.0 - 1e-3;
            let free_y = at.y + half.y <= spec.thickness + 1e-3
                || at.y - half.y >= spec.thickness + spec.height - 1e-3;
            assert!(free_x || free_y, "{at} {half}");
        }
    }
}
