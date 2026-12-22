//! The dinosaur.

use super::{at, plastic, v};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::SurfaceKind;
use crate::toys::geom::paint::divide;
use crate::toys::geom::shapes::{dome, extrude, sphere};
use crate::toys::geom::{Blob, Rng, rounded_corners};
use crate::toys::toy::{Toy, ring_points};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// A friendly long-necked dinosaur of soft plastic with a row of plates, about 26 long and 15 high.
pub fn dinosaur(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Ball, 46.0);
    let ground = GroundSurface::Rubber;
    let mut hull = |points: &[(Vec3, f32)]| {
        let points = points
            .iter()
            .flat_map(|(c, r)| {
                let c = *c;
                ring_points(*r, 0.0, 8)
                    .map(move |p| c + p)
                    .chain([c + Vec3::Y * *r, c - Vec3::Y * *r])
            })
            .collect();
        toy.solid(SolidShape::Hull { points }, Transform::IDENTITY, ground);
    };
    let p = Vec3::new;
    hull(&[(p(0.0, 6.2, -3.0), 3.1), (p(0.0, 6.1, 3.0), 3.0)]);
    hull(&[(p(0.0, 7.4, -5.0), 1.9), (p(0.0, 11.6, -8.2), 1.3)]);
    hull(&[(p(0.0, 13.0, -8.4), 1.5), (p(0.0, 12.7, -11.0), 1.0)]);
    hull(&[
        (p(0.0, 5.6, 5.0), 2.0),
        (p(0.0, 3.9, 10.0), 1.0),
        (p(0.0, 4.6, 14.2), 0.4),
    ]);
    let feet = [(-2.15, -3.3), (2.15, -3.3), (-2.25, 3.4), (2.25, 3.4)];
    for (x, z) in feet {
        toy.solid(
            SolidShape::Cylinder {
                radius: 1.45,
                height: 5.0,
            },
            at(x, 2.5, z),
            ground,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let sets = [
        [[88, 168, 92], [226, 222, 150], [240, 132, 52]],
        [[74, 146, 196], [236, 226, 196], [246, 196, 60]],
        [[214, 104, 126], [250, 222, 204], [120, 80, 150]],
    ];
    let [skin, belly, plates] = sets[seed as usize % sets.len()];
    let mut blob = Blob::new()
        .egg(
            p(0.0, 6.4, 0.2),
            Vec3::new(3.25, 3.2, 5.6),
            Quat::IDENTITY,
            0.0,
        )
        .chain(
            &[
                (p(0.0, 7.2, -3.8), 2.35),
                (p(0.0, 9.2, -6.6), 1.62),
                (p(0.0, 11.6, -8.0), 1.28),
                (p(0.0, 13.2, -8.6), 1.35),
            ],
            2.4,
        )
        .egg(
            p(0.0, 13.35, -9.3),
            Vec3::new(1.55, 1.45, 1.95),
            Quat::from_rotation_x(0.10),
            1.2,
        )
        .egg(
            p(0.0, 12.85, -10.9),
            Vec3::new(1.18, 0.88, 1.35),
            Quat::from_rotation_x(0.12),
            1.0,
        )
        .chain(
            &[
                (p(0.0, 6.0, 4.0), 2.5),
                (p(0.0, 4.7, 7.6), 1.62),
                (p(0.0, 3.9, 10.6), 1.0),
                (p(0.0, 4.1, 12.9), 0.62),
                (p(0.0, 5.1, 14.6), 0.34),
            ],
            2.0,
        );
    for (x, z) in feet {
        let hip = p(x * 0.86, 5.2, z * 0.92);
        blob = blob.limb(hip, p(x, 0.9, z), 1.72, 1.32, 1.6).egg(
            p(x, 0.62, z - 0.35),
            Vec3::new(1.52, 0.9, 1.72),
            Quat::IDENTITY,
            0.7,
        );
    }
    // Sockets, nostrils and a smile.
    for side in [-1.0, 1.0] {
        blob = blob
            .hollow(
                p(side * 1.42, 13.95, -10.1),
                Vec3::splat(0.46),
                Quat::IDENTITY,
                0.25,
            )
            .hollow(
                p(side * 0.48, 13.42, -12.15),
                Vec3::splat(0.17),
                Quat::IDENTITY,
                0.12,
            );
    }
    let blob = blob
        .hollow(
            p(0.0, 12.62, -11.7),
            Vec3::new(1.5, 0.085, 1.25),
            Quat::from_rotation_x(0.16),
            0.10,
        )
        .flat_below(0.0);
    let fine = blob.mesh(0.27);
    // Lighter underneath, with a wavy border, and spots on the back.
    let mut rng = Rng::new(seed ^ 0xD170);
    let border = |q: Vec3| {
        let wave = (q.z * 1.35).sin() * 0.22 + (q.z * 0.6 + 1.0).sin() * 0.25;
        let middle = if q.z < -4.0 {
            // Along the neck the front is lighter.
            let t = ((-4.0 - q.z) / 4.5).clamp(0.0, 1.0);
            5.0 + t * 7.35
        } else if q.z > 4.5 {
            4.9 - ((q.z - 4.5) / 9.0).clamp(0.0, 1.0) * 1.3
        } else {
            4.7
        };
        let leg = if q.y < 3.6 { 3.0 } else { 0.0 };
        q.y - middle - wave + leg + q.x.abs() * 0.18
    };
    let (under, upper) = divide(&fine, border);
    let (feet_skin, under) = divide(&under, |q| q.y - 3.4);
    let spots: Vec<(Vec3, f32)> = (0..15)
        .map(|_| {
            let side = rng.sign();
            let z = rng.range(-3.8, 7.0);
            let y = 7.0 + rng.range(0.0, 1.9) - (z - 1.0).abs() * 0.12;
            (p(side * 3.0, y, z), rng.range(0.40, 0.85))
        })
        .collect();
    let (spotted, plain) = divide(&upper, |q| {
        spots
            .iter()
            .map(|(c, r)| {
                let d = (q - *c) * Vec3::new(0.35, 1.0, 1.0);
                d.length() - r
            })
            .fold(f32::MAX, f32::min)
    });
    let mut main = plain;
    main.append(&feet_skin, Transform::IDENTITY);
    toy.part("skin", main, plastic(skin));
    toy.part("belly", under, plastic(belly));
    let darker = skin.map(|c: u8| (f32::from(c) * 0.72) as u8);
    toy.part("spots", spotted, plastic(darker));

    // Plates along the spine, standing on the skin.
    let mut spine = MeshData::default();
    let count = 13;
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let z = -6.6 + t * 18.6;
        let Some(y) = highest(&blob, z) else { continue };
        let size = 0.55 + 1.35 * (t * PI).sin().max(0.0).powf(0.8);
        let shape = rounded_corners(
            &[
                (v(-0.62 * size, -0.55), 0.0),
                (v(0.62 * size, -0.55), 0.0),
                (v(0.66 * size, 0.35 * size), 0.22 * size),
                (v(0.12 * size, 1.42 * size), 0.20 * size),
                (v(-0.58 * size, 0.50 * size), 0.22 * size),
            ],
            true,
            5,
        );
        // The rim is smaller than the rounded corners, or it would fold over.
        let rim = (0.17 * size).min(0.16);
        let plate = extrude(&shape, &[], -0.24, 0.24, rim, rim, 4);
        let slope = match (highest(&blob, z - 0.4), highest(&blob, z + 0.4)) {
            (Some(a), Some(b)) => ((b - a) / 0.8).atan(),
            _ => 0.0,
        };
        // `x` of the drawing runs to `+Z`.
        let turn = Quat::from_rotation_x(-slope) * Quat::from_rotation_y(-FRAC_PI_2);
        spine.append(&plate, at(0.0, y, z).with_rotation(turn));
    }
    toy.part("plates", spine, plastic(plates));
    let (mut white, mut black) = (MeshData::default(), MeshData::default());
    for side in [-1.0, 1.0] {
        let eye = p(side * 1.22, 13.95, -10.0);
        white.append(&sphere(0.44, 24), Transform::from_translation(eye));
        let look = Vec3::new(side * 0.86, 0.10, -0.62).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, look);
        let pupil = dome(0.27, 0.10, 20);
        black.append(
            &pupil,
            Transform::from_translation(eye + look * 0.375).with_rotation(turn),
        );
        let glint = dome(0.075, 0.04, 10);
        white.append(
            &glint,
            Transform::from_translation(eye + look * 0.46 + Vec3::new(0.0, 0.10, -0.06))
                .with_rotation(turn),
        );
    }
    toy.part("eyes", white, plastic([250, 250, 246]));
    toy.part("pupils", black, SurfaceKind::BlackPlastic);
    toy
}

/// Height of the back of a blob above the middle line at `z`.
fn highest(blob: &Blob, z: f32) -> Option<f32> {
    let mut y = 16.0;
    // Walk down until the skin is reached; the neck ends in front of the head.
    while y > 1.0 {
        let d = blob.distance(Vec3::new(0.0, y, z));
        if d < 0.01 {
            return Some(y);
        }
        y -= d.max(0.01) * 0.8;
    }
    None
}
