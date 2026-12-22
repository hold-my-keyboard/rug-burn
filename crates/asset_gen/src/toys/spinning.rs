//! Things that roll and spin: balls, a spinning top, a yo-yo.

use super::geom::poly::arc;
use super::geom::shapes::{cylinder, sphere};
use super::geom::sweep::revolve_arc;
use super::geom::{Profile, Rng, revolve, rounded_corners};
use super::stationery::wire;
use super::toy::{Toy, density, ring_points};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn plastic(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::ColorPlastic, color)
}

/// An inflated ball with coloured panels, welded seams and a valve. Origin in its middle.
pub fn play_ball(radius: f32, seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Ball, radius.powi(3) * 0.03)
        .tough(120.0)
        .rest(radius);
    toy.solid(
        SolidShape::Sphere { radius },
        Transform::IDENTITY,
        GroundSurface::Rubber,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xBA11);
    let set = rng.pick(&[
        [[216, 44, 48], [246, 244, 236], [34, 92, 176]],
        [[250, 190, 40], [246, 244, 236], [224, 82, 44]],
        [[40, 160, 130], [250, 236, 190], [236, 96, 120]],
    ]);
    let panels = 6;
    let cap = 0.24;
    let share = TAU / panels as f32;
    let seam = 0.012;
    let mut meshes = [
        MeshData::default(),
        MeshData::default(),
        MeshData::default(),
    ];
    for i in 0..panels {
        // Each panel bulges a little between its seams.
        let points = arc(Vec2::ZERO, radius, -FRAC_PI_2 + cap, FRAC_PI_2 - cap, 28);
        let mut panel = revolve_arc(
            &Profile::line(&points),
            16,
            share * i as f32,
            share * (i + 1) as f32,
            radius,
        );
        for p in &mut panel.positions {
            let a = p.z.atan2(p.x).rem_euclid(share) / share;
            let edge =
                (a.min(1.0 - a) * share * Vec2::new(p.x, p.z).length() / (radius * 0.05)).min(1.0);
            *p *= 1.0 - seam * (1.0 - edge) * (1.0 - edge);
        }
        meshes[if i % 2 == 0 { 0 } else { 1 }].append(&panel, Transform::IDENTITY);
    }
    let polar = radius * cap.sin() * 1.04;
    for side in [0.0, PI] {
        let lid = arc(
            Vec2::ZERO,
            radius + 0.03,
            FRAC_PI_2 - cap * 1.05,
            FRAC_PI_2,
            6,
        );
        let mut line = vec![v(polar * 0.98, radius * cap.cos() - 0.12)];
        line.extend(lid);
        let mesh = revolve(&Profile::line_with(&line, 1.0), 36, polar);
        meshes[2].append(&mesh, Transform::from_rotation(Quat::from_rotation_x(side)));
    }
    let valve =
        cylinder(0.42, 0.10, 0.04, 20).transformed(Transform::from_xyz(0.0, radius + 0.0, 0.0));
    meshes[2].append(&valve, Transform::IDENTITY);
    for (mesh, color) in meshes.into_iter().zip(set) {
        toy.part("panel", mesh, plastic(color));
    }
    toy
}

/// A solid rubber ball with a swirl of flakes in it. Origin in its middle.
pub fn bouncy_ball(radius: f32, seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Ball, radius.powi(3) * 4.19 * density::RUBBER)
        .tough(150.0)
        .rest(radius);
    toy.solid(
        SolidShape::Sphere { radius },
        Transform::IDENTITY,
        GroundSurface::Rubber,
    );
    if detail.visuals() {
        let mut rng = Rng::new(seed ^ 0xB0B0);
        let color = rng.pick(&[
            [236, 60, 120],
            [60, 200, 90],
            [70, 130, 240],
            [250, 150, 30],
        ]);
        toy.part(
            "ball",
            sphere(radius, 48),
            Surface::tinted(SurfaceKind::MarbleGlass, color).seeded(rng.below(4) as u8),
        );
        // The mould line round the middle.
        let ring = [
            v(radius - 0.05, -0.05),
            v(radius + 0.025, -0.02),
            v(radius + 0.025, 0.02),
            v(radius - 0.05, 0.05),
        ];
        toy.part(
            "seam",
            revolve(&Profile::ring(&ring), 64, radius),
            Surface::tinted(SurfaceKind::Eraser, color),
        );
    }
    toy
}

/// A turned wooden top with painted rings, standing on its tip at the origin and leaning by `lean` radians: 0 if
/// it is spinning, about 0.75 if it has come to rest.
pub fn spinning_top(radius: f32, lean: f32, seed: u32, detail: Detail) -> Toy {
    let r = radius;
    let height = r * 1.9;
    let mut toy =
        Toy::new(PropKind::LetterBlock, r.powi(3) * 2.4 * density::WOOD * 1.6).tough(55.0);
    let tilt = Transform::from_rotation(Quat::from_rotation_z(-lean));
    toy.solid(
        SolidShape::Hull {
            points: ring_points(r, r * 0.92, 14)
                .chain(ring_points(r, r * 1.10, 14))
                .chain(ring_points(r * 0.18, height, 6))
                .chain([Vec3::Y * 0.05])
                .collect(),
        },
        tilt,
        GroundSurface::Hardwood,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x7095);
    let sets = [
        [[206, 40, 42], [250, 196, 40], [30, 100, 170]],
        [[36, 140, 110], [246, 236, 210], [240, 110, 40]],
        [[110, 60, 140], [250, 170, 190], [250, 220, 90]],
    ];
    let set = rng.pick(&sets);
    let line = rounded_corners(
        &[
            (v(0.0, 0.05), 0.0),
            (v(r * 0.06, 0.0), 0.02),
            (v(r * 0.13, r * 0.22), r * 0.04),
            (v(r * 0.55, r * 0.50), r * 0.25),
            (v(r, r * 0.88), r * 0.10),
            (v(r, r * 1.10), r * 0.10),
            (v(r * 0.42, r * 1.26), r * 0.20),
            (v(r * 0.13, r * 1.36), r * 0.10),
            (v(r * 0.10, r * 1.72), r * 0.05),
            (v(r * 0.17, r * 1.78), r * 0.05),
            (v(r * 0.17, height - r * 0.02), r * 0.06),
            (v(0.0, height), 0.0),
        ],
        false,
        5,
    );
    // Colour changes where rings were painted: cut the line there, so that edges are sharp.
    let limits = [
        (0.0, r * 0.16, None),
        (r * 0.16, r * 0.62, Some(0)),
        (r * 0.62, r * 0.80, Some(1)),
        (r * 0.80, r * 0.94, None),
        (r * 0.94, r * 1.05, Some(2)),
        (r * 1.05, r * 1.165, None),
        (r * 1.165, r * 1.24, Some(1)),
        (r * 1.24, r * 1.32, Some(0)),
        (r * 1.32, height + 1.0, None),
    ];
    let mut wood = MeshData::default();
    let mut paints = [
        MeshData::default(),
        MeshData::default(),
        MeshData::default(),
    ];
    let whole = Profile::line_with(&line, 1.0);
    for (from, to, paint) in limits {
        let mut part = whole.clone();
        part.points = cut_by_height(&whole, from, to);
        if part.points.len() < 2 {
            continue;
        }
        let mesh = revolve(&part, 56, r);
        match paint {
            Some(i) => paints[i].append(&mesh, tilt),
            None => wood.append(&mesh, tilt),
        }
    }
    toy.part("wood", wood, SurfaceKind::PineRaw);
    for (mesh, color) in paints.into_iter().zip(set) {
        toy.part(
            "paint",
            mesh,
            Surface::tinted(SurfaceKind::PaintedWood, color),
        );
    }
    toy
}

/// The part of a rising section between two heights, with exact ends.
fn cut_by_height(profile: &Profile, from: f32, to: f32) -> Vec<super::geom::profile::ProfilePoint> {
    let mut out: Vec<super::geom::profile::ProfilePoint> = Vec::new();
    for pair in profile.points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let rise = b.p.y - a.p.y;
        if rise.abs() < 1e-6 {
            if a.p.y >= from && a.p.y <= to {
                out.extend([a, b]);
            }
            continue;
        }
        let (t0, t1) = ((from - a.p.y) / rise, (to - a.p.y) / rise);
        let (t0, t1) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
        if t0 >= t1 {
            continue;
        }
        for t in [t0, t1] {
            out.push(super::geom::profile::ProfilePoint {
                p: a.p.lerp(b.p, t),
                n: a.n.lerp(b.n, t).normalize_or(a.n),
                u: a.u + (b.u - a.u) * t,
            });
        }
    }
    out.dedup_by(|a, b| a.p.distance(b.p) < 1e-5 && a.n.dot(b.n) > 0.999);
    out
}

/// A yo-yo lying flat on the origin with its string loosely around it.
pub fn yo_yo(seed: u32, detail: Detail) -> Toy {
    let (radius, half) = (2.9, 1.7);
    let mut toy = Toy::new(PropKind::Domino, 7.0).tough(80.0);
    toy.solid(
        SolidShape::Cylinder {
            radius,
            height: half * 2.0,
        },
        Transform::from_xyz(0.0, half, 0.0),
        GroundSurface::HardPlastic,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x4040);
    let color = rng.pick(&[[214, 40, 60], [40, 120, 210], [246, 180, 30], [40, 160, 90]]);
    let side = rounded_corners(
        &[
            (v(0.0, 0.16), 0.0),
            (v(0.95, 0.16), 0.0),
            (v(radius - 0.12, 0.42), 0.16),
            (v(radius, 0.95), 0.30),
            (v(radius - 0.65, half), 0.30),
            (v(1.55, half), 0.12),
            (v(1.42, half - 0.22), 0.06),
            (v(0.0, half - 0.22), 0.0),
        ],
        true,
        4,
    );
    let shell = revolve(&Profile::ring_with(&side, 0.8), 64, radius);
    let middle = Transform::from_xyz(0.0, half, 0.0);
    let mut body = shell.transformed(middle);
    body.append(
        &shell,
        middle * Transform::from_rotation(Quat::from_rotation_x(PI)),
    );
    toy.part("shell", body, plastic(color));
    // A cap with a star on each side.
    let star: Vec<Vec2> = super::geom::poly::star(5, 1.02, 0.46);
    let star = super::geom::shapes::extrude(&star, &[], half - 0.24, half - 0.10, 0.03, 0.0, 1);
    let up = Quat::from_rotation_x(-FRAC_PI_2);
    let mut caps = star.transformed(middle * Transform::from_rotation(up));
    caps.append(
        &star,
        middle * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
    );
    toy.part("star", caps, plastic([250, 246, 232]));
    let mut axle = cylinder(0.42, 0.5, 0.02, 20);
    axle = axle.transformed(Transform::from_xyz(0.0, half - 0.25, 0.0));
    toy.part("axle", axle, SurfaceKind::BrushedSteel);
    // String: some turns round the axle, then a loose curl on the floor with a loop for the finger.
    let mut points: Vec<Vec3> = Vec::new();
    for k in 0..60 {
        let a = k as f32 * 0.42;
        let r = 0.55 + k as f32 * 0.022;
        points.push(Vec3::new(
            a.cos() * r,
            half + (k as f32 * 0.9).sin() * 0.05,
            a.sin() * r,
        ));
    }
    let from = points[points.len() - 1];
    let leave = Vec3::new(-from.z, 0.0, from.x).normalize_or(Vec3::X);
    let far = from + leave * (radius + 1.6);
    for k in 1..=14 {
        let t = k as f32 / 14.0;
        let p = from.lerp(far, t);
        points.push(Vec3::new(p.x, (half * (1.0 - t * t)).max(0.07), p.z));
    }
    let outward = Vec3::new(leave.z, 0.0, -leave.x);
    let curl = points[points.len() - 1];
    for k in 1..=50 {
        let t = k as f32 / 50.0;
        let wave = (t * 9.0).sin() * 1.6 * t;
        points.push((curl + leave * t * 7.0 + outward * wave).with_y(0.07));
    }
    let end = points[points.len() - 1];
    for k in 1..=16 {
        let a = TAU * k as f32 / 16.0;
        let loop_at = leave * (1.0 - a.cos()) * 0.8 + outward * a.sin() * 0.7;
        points.push((end + loop_at).with_y(0.07 + 0.14 * (k as f32 / 16.0)));
    }
    toy.part(
        "string",
        wire(&points, 0.065, 6),
        Surface::tinted(SurfaceKind::Knit, [244, 240, 226]),
    );
    toy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn round_toys_are_sound() {
        for (name, toy, most, open) in [
            // Below its two caps the ball is open.
            ("ball", play_ball(7.0, 1, Detail::Full), 9_000, 300),
            ("bouncy ball", bouncy_ball(2.4, 1, Detail::Full), 6_000, 0),
            ("top", spinning_top(3.4, 0.7, 1, Detail::Full), 7_000, 0),
            ("yo-yo", yo_yo(1, Detail::Full), 11_000, 0),
        ] {
            let mut all = MeshData::default();
            for part in &toy.piece.parts {
                all.append(&part.mesh, part.transform);
            }
            let report = analyze(&all);
            println!(
                "{name}: {} triangles, mass {:.1}, {report:?}",
                report.triangles, toy.mass
            );
            assert!(report.triangles < most, "{name}: {}", report.triangles);
            assert!(report.open_edges <= open, "{name}: {report:?}");
            assert!(
                report.flipped < 4 && report.bad_numbers == 0,
                "{name}: {report:?}"
            );
            assert!(report.min.y > -toy.rest - 0.2, "{name}: {report:?}");
        }
    }
}
