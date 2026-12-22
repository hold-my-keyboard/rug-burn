//! Things from the desk: pencils, crayons, markers, rulers, erasers, sharpeners, paper clips, push pins.

mod pens;

pub use pens::{crayon, marker, pencil};

use super::geom::cage::{TOP, cage, sides, split_rect};
use super::geom::carve::{carve, face};
use super::geom::glyph::bounds;
use super::geom::poly::{circle, rounded_rect};
use super::geom::shapes::{dome, extrude};
use super::geom::sweep::{Frame, cap, sweep};
use super::geom::{Face, Profile, Rng, Shape2, revolve, rounded_corners, sweep_ring, text};
use super::toy::{Toy, density, ring_points};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// Lies along `Z` instead of standing along `Y`: what was the top points to `-Z`.
fn lying() -> Transform {
    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// Paints of pencils and crayons.
pub const PAINTS: [[u8; 3]; 8] = [
    [242, 178, 32],
    [196, 34, 38],
    [30, 96, 180],
    [36, 140, 74],
    [238, 112, 36],
    [120, 66, 156],
    [32, 34, 40],
    [230, 90, 140],
];

/// A wooden ruler lying flat along `Z`, `size` is width, thickness and length. Ticks and numbers are cut into
/// the wood along both edges.
pub fn ruler(size: Vec3, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Book, size.element_product() * density::WOOD).tough(0.0);
    toy.standing_box(size, GroundSurface::Hardwood);
    if !detail.visuals() {
        return toy;
    }
    let half = size / 2.0;
    let radius = (size.y * 0.16).min(0.14);
    let up = Transform::from_translation(Vec3::Y * half.y);
    let mut wood = cage(half, radius, 2, 1);
    let mut ink = MeshData::default();
    for (i, side) in sides(half, radius).into_iter().enumerate() {
        let panel = split_rect(side.half, 1);
        if i != TOP {
            let mut plain = MeshData::default();
            face(&mut plain, &panel, &[], side.z, true);
            wood.append(&plain, side.turn);
            continue;
        }
        let relief = carve(&panel, &scale(size, side.half), side.z, 0.05, 0.3);
        wood.append(&relief.panel, side.turn);
        ink.append(&relief.cut, side.turn);
    }
    for mesh in [&mut wood, &mut ink] {
        *mesh = mesh.transformed(up);
        // Grain along the ruler.
        for (uv, p) in mesh.uvs.iter_mut().zip(&mesh.positions) {
            *uv = Vec2::new(p.x + p.y, p.z);
        }
    }
    toy.part("wood", wood, SurfaceKind::PineRaw);
    toy.part(
        "scale",
        ink,
        Surface::tinted(SurfaceKind::PaintedWood, [38, 30, 26]),
    );
    // A steel strip let into one edge.
    if size.z < 80.0 {
        let strip = rounded_box(Vec3::new(0.06, size.y * 0.16, half.z - 0.3), 0.02, 1);
        let at = Transform::from_xyz(half.x - 0.02, size.y * 0.62, 0.0);
        toy.part("strip", strip.transformed(at), SurfaceKind::BrushedSteel);
    }
    toy
}

/// Ticks every unit along both edges, longer ones every 5 and 10, and numbers. `half` is the flat area; its
/// `y` runs along the ruler.
fn scale(size: Vec3, half: Vec2) -> Vec<Shape2> {
    let mut out = Vec::new();
    let count = (half.y - 0.6).floor() as i32 * 2;
    let first = -(count as f32) / 2.0;
    // Long rulers get coarser marks: cars drive over them, nobody measures with them.
    let long = size.z > 80.0;
    let line = if long { 0.075 } else { 0.05 };
    let (short, middle, tall) = (half.x * 0.12, half.x * 0.18, half.x * 0.26);
    for i in 0..=count {
        let y = first + i as f32;
        let length = match i % 10 {
            0 => tall,
            5 => middle,
            _ => short,
        };
        for edge in [-1.0, 1.0] {
            if edge > 0.0 && i % 5 != 0 && long {
                continue;
            }
            let (a, b) = (edge * (half.x - 0.06), edge * (half.x - 0.06 - length));
            out.push(Shape2::solid(vec![
                Vec2::new(a.min(b), y - line),
                Vec2::new(a.max(b), y - line),
                Vec2::new(a.max(b), y + line),
                Vec2::new(a.min(b), y + line),
            ]));
        }
        if i % 10 == 0 && i > 0 && i < count {
            // Read from the left edge: the digits stand across the ruler.
            let digits = text(&i.to_string(), Face::Sans, half.x * 0.22);
            let (lo, hi) = bounds(&digits);
            let middle = (lo + hi) / 2.0;
            let at = Vec2::new(-half.x + tall + half.x * 0.26, y);
            out.extend(digits.iter().map(|s| {
                s.map(|p| {
                    let p = p - middle;
                    at + Vec2::new(p.y, -p.x)
                })
            }));
        }
    }
    // Hole to hang it up.
    if !long {
        out.push(Shape2::solid(circle(
            Vec2::new(half.x * 0.35, half.y - 1.1),
            (half.x * 0.10).min(0.35),
            20,
        )));
    }
    out
}

/// A block of rubber with slanted ends and two colours, in a card sleeve, lying along `Z`.
pub fn eraser(seed: u32, detail: Detail) -> Toy {
    let mut rng = Rng::new(seed ^ 0xE4A5);
    let size = Vec3::new(2.3, 1.2, 5.6);
    let mut toy = Toy::new(
        PropKind::Domino,
        size.element_product() * density::RUBBER * 1.6,
    )
    .tough(0.0);
    let slant = 0.5;
    let half = size / 2.0;
    let mut points = Vec::new();
    for x in [-half.x, half.x] {
        points.extend([
            Vec3::new(x, 0.0, -half.z),
            Vec3::new(x, size.y, -half.z + slant),
            Vec3::new(x, 0.0, half.z - slant),
            Vec3::new(x, size.y, half.z),
        ]);
    }
    toy.solid(
        SolidShape::Hull { points },
        Transform::IDENTITY,
        GroundSurface::Rubber,
    );
    if !detail.visuals() {
        return toy;
    }
    // A slanted bar, cut in the middle where the colours meet. Drawn from the side: `x` is `z`.
    let side = |z0: f32, z1: f32, lean0: f32, lean1: f32| {
        let v = Vec2::new;
        let ring = rounded_corners(
            &[
                (v(z0, 0.0), 0.18),
                (v(z1 - lean1, 0.0), 0.18),
                (v(z1, size.y), 0.18),
                (v(z0 + lean0, size.y), 0.18),
            ],
            true,
            3,
        );
        extrude(&ring, &[], -half.x, half.x, 0.16, 0.16, 3)
            // `X` of the drawing becomes `-Z`... and the thickness `X`.
            .transformed(Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)))
    };
    let split = half.z * rng.range(-0.1, 0.35);
    let rubber = |c| Surface::tinted(SurfaceKind::Eraser, c);
    toy.part(
        "rubber",
        side(-half.z, split, slant, 0.0),
        rubber([226, 108, 112]),
    );
    toy.part(
        "rubber",
        side(split - 0.01, half.z, 0.0, slant),
        rubber([72, 120, 190]),
    );
    toy
}

/// A one-hole pencil sharpener of metal, standing on the origin, hole towards `+Z`.
pub fn sharpener(detail: Detail) -> Toy {
    let size = Vec3::new(1.5, 1.1, 2.5);
    let mut toy = Toy::new(PropKind::Domino, 5.0);
    toy.standing_box(size, GroundSurface::Metal);
    if !detail.visuals() {
        return toy;
    }
    let v = Vec2::new;
    let half = size.x / 2.0;
    // Seen from the end: a block with waisted grips and the bore.
    let outline = rounded_corners(
        &[
            (v(-half, 0.0), 0.08),
            (v(half, 0.0), 0.08),
            (v(half, size.y), 0.08),
            (v(-half, size.y), 0.08),
        ],
        true,
        2,
    );
    let bore = circle(v(0.0, 0.52), 0.40, 24);
    let mut body = extrude(
        &outline,
        &[bore],
        -size.z / 2.0,
        size.z / 2.0,
        0.05,
        0.05,
        2,
    );
    for side in [-1.0, 1.0] {
        for k in 0..5 {
            let rib = rounded_box(Vec3::new(0.05, size.y * 0.38, 0.07), 0.03, 1);
            let z = (k as f32 - 2.0) * 0.32;
            body.append(&rib, Transform::from_xyz(side * half, size.y / 2.0, z));
        }
    }
    toy.part("body", body, SurfaceKind::ZincAlloy);
    // The blade lies slanted on top, held by one screw.
    let tilt = Transform::from_xyz(0.08, size.y + 0.05, 0.0)
        .with_rotation(Quat::from_rotation_y(0.16) * Quat::from_rotation_z(-0.06));
    toy.part(
        "blade",
        rounded_box(Vec3::new(0.46, 0.035, 1.1), 0.015, 1).transformed(tilt),
        SurfaceKind::BrushedSteel,
    );
    let mut screw = dome(0.24, 0.10, 20);
    screw.append(
        &rounded_box(Vec3::new(0.17, 0.02, 0.03), 0.01, 1),
        Transform::from_xyz(0.0, 0.10, 0.0),
    );
    toy.part(
        "screw",
        screw.transformed(tilt * Transform::from_xyz(0.0, 0.03, 0.0)),
        SurfaceKind::Brass,
    );
    toy
}

/// A round wire along a line of points, with closed ends.
pub(super) fn wire(points: &[Vec3], radius: f32, sides: u32) -> MeshData {
    let mut out = MeshData::default();
    if points.len() < 2 {
        return out;
    }
    let profile = Profile::ring(&circle(Vec2::ZERO, radius, sides));
    let mut frames: Vec<Frame> = Vec::with_capacity(points.len());
    let mut up = Vec3::Y;
    let mut s = 0.0;
    for (i, p) in points.iter().enumerate() {
        let (a, b) = (
            points[i.saturating_sub(1)],
            points[(i + 1).min(points.len() - 1)],
        );
        let forward = (b - a).normalize_or(Vec3::Z);
        // Carry the frame along without twisting it.
        up = (up - forward * up.dot(forward)).normalize_or(forward.any_orthonormal_vector());
        if i > 0 {
            s += p.distance(points[i - 1]);
        }
        frames.push(Frame {
            pos: *p,
            right: up.cross(forward),
            up,
            s,
        });
    }
    sweep(&mut out, &profile, &frames);
    let outline = profile.outline();
    cap(&mut out, &outline, &frames[0], false);
    cap(&mut out, &outline, &frames[frames.len() - 1], true);
    out
}

/// A paper clip lying flat, bent from one piece of wire.
pub fn paper_clip(color: Option<[u8; 3]>, detail: Detail) -> Toy {
    let (length, width) = (5.0, 1.2);
    let radius = 0.07;
    let mut toy = Toy::new(PropKind::Domino, 0.6);
    toy.standing_box(Vec3::new(width, 0.24, length), GroundSurface::Metal);
    if !detail.visuals() {
        return toy;
    }
    let mut points: Vec<Vec3> = Vec::new();
    let mut bow = |x0: f32, x1: f32, z: f32, way: f32| {
        // Half a turn from one leg to the next.
        let (middle, r) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
        for k in 0..=10 {
            let a = PI * k as f32 / 10.0;
            points.push(Vec3::new(
                middle - r * a.cos(),
                0.0,
                z + way * r.abs() * a.sin(),
            ));
        }
    };
    let w = width / 2.0 - radius;
    let l = length / 2.0 - radius;
    bow(-w * 0.45, w * 0.55, -l + w * 1.1, -1.0);
    points.insert(0, Vec3::new(-w * 0.45, 0.0, l * 0.35));
    let mut bow = |x0: f32, x1: f32, z: f32, way: f32| {
        let (middle, r) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
        for k in 0..=10 {
            let a = PI * k as f32 / 10.0;
            points.push(Vec3::new(
                middle - r * a.cos(),
                0.0,
                z + way * r.abs() * a.sin(),
            ));
        }
    };
    bow(w * 0.55, -w * 0.78, l - w * 0.9, 1.0);
    bow(-w * 0.78, w, -l + w * 0.9, -1.0);
    points.push(Vec3::new(w, 0.0, l * 0.5));
    let n = points.len() as f32;
    // The inner loop lies a wire higher than the outer one.
    for (i, p) in points.iter_mut().enumerate() {
        let t = i as f32 / n;
        p.y = radius + 0.10 * (1.0 - t);
    }
    let surface = color.map_or(Surface::new(SurfaceKind::BrushedSteel), |c| {
        Surface::tinted(SurfaceKind::ColorPlastic, c)
    });
    toy.part("wire", wire(&points, radius, 8), surface);
    toy
}

/// A push pin standing on its head, needle up: a caltrop for cars.
pub fn push_pin(color: [u8; 3], detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Domino, 0.8);
    let v = Vec2::new;
    toy.solid(
        SolidShape::Hull {
            points: ring_points(0.62, 0.0, 10)
                .chain(ring_points(0.62, 0.22, 10))
                .chain(ring_points(0.42, 1.25, 8))
                .chain([Vec3::Y * 2.3])
                .collect(),
        },
        Transform::IDENTITY,
        GroundSurface::HardPlastic,
    );
    if detail.visuals() {
        let ring = rounded_corners(
            &[
                (v(0.0, 0.0), 0.0),
                (v(0.62, 0.0), 0.10),
                (v(0.62, 0.22), 0.08),
                (v(0.30, 0.32), 0.10),
                (v(0.27, 0.98), 0.10),
                (v(0.44, 1.10), 0.05),
                (v(0.44, 1.24), 0.05),
                (v(0.0, 1.24), 0.0),
            ],
            true,
            3,
        );
        toy.part(
            "grip",
            revolve(&Profile::ring(&ring), 28, 0.6),
            Surface::tinted(SurfaceKind::ColorPlastic, color),
        );
        let needle = [v(0.0, 1.2), v(0.055, 1.2), v(0.05, 2.05), v(0.0, 2.35)];
        toy.part(
            "needle",
            revolve(&Profile::ring(&needle), 10, 0.05),
            SurfaceKind::BrushedSteel,
        );
    }
    toy
}

/// A wooden stick with round ends (from an ice cream), lying flat along `Z`.
pub fn craft_stick(length: f32, width: f32, seed: u32, detail: Detail) -> Toy {
    let thickness = 0.24;
    let mut toy = Toy::new(
        PropKind::Pencil,
        (length * width * thickness * density::WOOD * 3.0).max(0.7),
    )
    .tough(14.0);
    toy.standing_box(Vec3::new(width, thickness, length), GroundSurface::Hardwood);
    if detail.visuals() {
        let outline = rounded_rect(
            -Vec2::new(width, length) / 2.0,
            Vec2::new(width, length) / 2.0,
            width / 2.0,
            6,
        );
        let mut mesh = super::geom::shapes::plate(&outline, &[], thickness, 0.05);
        let shift = seed as f32 * 5.7;
        for uv in &mut mesh.uvs {
            uv.x += shift;
        }
        toy.part("wood", mesh, SurfaceKind::PineRaw);
    }
    toy
}

/// A round wooden rod lying along `Z`, origin in its middle: building sticks, wheels' axles.
pub fn dowel(length: f32, radius: f32, detail: Detail) -> MeshData {
    if !detail.visuals() {
        return MeshData::default();
    }
    let ring = circle(Vec2::ZERO, radius, 20);
    sweep_ring(&Profile::ring(&ring), &[-length / 2.0, length / 2.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    fn check(name: &str, toy: &Toy, most: usize) {
        let mut all = MeshData::default();
        for part in &toy.piece.parts {
            all.append(&part.mesh, part.transform);
        }
        let report = analyze(&all);
        println!(
            "{name}: {} triangles, {:.2} kg, {:?}",
            report.triangles,
            toy.mass,
            report.size()
        );
        // The paint of a pencil is open below its ferrule and where the wood meets the lead.
        let open = if name == "pencil" { 100 } else { 0 };
        assert!(report.open_edges <= open, "{name}: {report:?}");
        assert!(
            report.flipped < 4 && report.bad_numbers == 0,
            "{name}: {report:?}"
        );
        assert!(report.triangles < most, "{name}: {}", report.triangles);
        assert!(report.volume > 0.0, "{name}: {report:?}");
        assert!((report.min.y + toy.rest).abs() < 0.08, "{name}: {report:?}");
        assert!(!toy.piece.solids.is_empty());
    }

    #[test]
    fn everything_from_the_desk_is_sound() {
        for seed in 0..5 {
            check("pencil", &pencil(19.0, seed, Detail::Full), 4200);
            check("crayon", &crayon(seed, Detail::Full), 3200);
            check("marker", &marker(seed, Detail::Full), 4200);
            check("eraser", &eraser(seed, Detail::Full), 1600);
        }
        check(
            "ruler",
            &ruler(Vec3::new(6.0, 1.0, 34.0), Detail::Full),
            6000,
        );
        check(
            "long ruler",
            &ruler(Vec3::new(10.0, 1.2, 106.0), Detail::Full),
            10_000,
        );
        check("sharpener", &sharpener(Detail::Full), 2600);
        check("clip", &paper_clip(None, Detail::Full), 1500);
        check("pin", &push_pin([200, 30, 30], Detail::Full), 2500);
        check("stick", &craft_stick(11.0, 1.0, 1, Detail::Full), 500);
    }
}
