//! The rocket.

use super::{at, plastic, v};
use crate::mesh::MeshData;
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::shapes::{capsule, dome, extrude};
use crate::toys::geom::{Profile, revolve, rounded_corners};
use crate::toys::toy::{Toy, ring_points};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Height of [`rocket`].
pub const ROCKET_HEIGHT: f32 = 26.0;

/// A rocket with three fins, portholes and a painted nose, standing on its fins.
pub fn rocket(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Ball, 30.0).tough(85.0);
    let ground = GroundSurface::HardPlastic;
    let radius = |y: f32| {
        // Slim at the tail, widest below the middle, pointed at the top.
        let t = ((y - 3.4) / (ROCKET_HEIGHT - 3.4)).clamp(0.0, 1.0);
        let belly = 3.35 * (1.0 - (t - 0.34).powi(2) * 1.15);
        let nose = ((1.0 - t) * 2.35).clamp(0.0, 1.0);
        belly * (1.0 - (1.0 - nose).powi(2)).max(0.0).sqrt().max(0.02)
    };
    for (y0, y1) in [(3.4, 14.0), (14.0, 21.0), (21.0, 25.9)] {
        let middle = (y0 + y1) / 2.0;
        toy.solid(
            SolidShape::Hull {
                points: [y0, middle, y1]
                    .into_iter()
                    .flat_map(|y| ring_points(radius(y).max(0.1), y, 12))
                    .collect(),
            },
            Transform::IDENTITY,
            ground,
        );
    }
    // Side view of a fin: `x` outward, `y` up.
    let fin = rounded_corners(
        &[
            (v(1.9, 5.2), 0.3),
            (v(4.6, 0.0), 0.5),
            (v(6.3, 0.0), 0.5),
            (v(6.1, 4.6), 1.6),
            (v(2.6, 11.4), 1.0),
        ],
        true,
        5,
    );
    let turns = [0.0, TAU / 3.0, TAU * 2.0 / 3.0].map(Quat::from_rotation_y);
    for turn in turns {
        let points = fin
            .iter()
            .flat_map(|p| [-0.35, 0.35].map(|z| Vec3::new(p.x, p.y, z)))
            .collect();
        toy.solid(
            SolidShape::Hull { points },
            Transform::from_rotation(turn),
            ground,
        );
    }
    if !detail.visuals() {
        return toy;
    }
    let sets = [
        [[236, 232, 222], [212, 44, 42], [40, 84, 160]],
        [[250, 200, 60], [34, 60, 120], [226, 80, 44]],
        [[92, 190, 180], [236, 92, 70], [246, 236, 210]],
    ];
    let [body, fins, band] = sets[seed as usize % sets.len()];
    let line = |from: f32, to: f32| -> Vec<Vec2> {
        let rows = ((to - from) / 0.55).ceil() as usize;
        (0..=rows)
            .map(|k| {
                let y = from + (to - from) * k as f32 / rows as f32;
                v(if y >= ROCKET_HEIGHT { 0.0 } else { radius(y) }, y)
            })
            .collect()
    };
    let skin = |from: f32, to: f32| revolve(&Profile::line_with(&line(from, to), 1.4), 56, 3.35);
    let mut white = skin(3.4, 8.6);
    white.append(&skin(9.8, 18.4), Transform::IDENTITY);
    // Closed below, behind the engine.
    let base = [v(0.0, 3.4), v(radius(3.4), 3.4)];
    white.append(
        &revolve(&Profile::line(&base), 56, 3.35),
        Transform::IDENTITY,
    );
    toy.part("body", white, plastic(body));
    toy.part("band", skin(8.6, 9.8), plastic(band));
    let mut red = skin(18.4, ROCKET_HEIGHT);
    let plate = extrude(&fin, &[], -0.36, 0.36, 0.24, 0.24, 4);
    for turn in turns {
        red.append(&plate, Transform::from_rotation(turn));
    }
    toy.part("fins", red, plastic(fins));
    let bell = rounded_corners(
        &[
            (v(0.0, 3.6), 0.0),
            (v(1.0, 3.6), 0.0),
            (v(1.05, 2.9), 0.2),
            (v(1.75, 1.5), 0.10),
            (v(1.55, 1.5), 0.05),
            (v(0.9, 2.7), 0.2),
            (v(0.0, 2.9), 0.0),
        ],
        true,
        4,
    );
    let mut metal = revolve(&Profile::ring_with(&bell, 0.9), 40, 1.7);
    // Portholes: a ring and a domed glass, one above the other on two sides.
    let ring = revolve(
        &Profile::ring(&rounded_corners(
            &[
                (v(0.92, -0.3), 0.0),
                (v(1.32, -0.3), 0.0),
                (v(1.32, 0.26), 0.12),
                (v(0.92, 0.26), 0.08),
            ],
            true,
            3,
        )),
        36,
        1.3,
    );
    let glass = dome(0.98, 0.26, 32);
    let mut windows = MeshData::default();
    for (y, size, angles) in [(15.6, 1.0, [0.0, PI]), (12.2, 0.72, [0.0, PI])] {
        for a in angles {
            let slope = (radius(y - 0.2) - radius(y + 0.2)) / 0.4;
            let out = Vec3::new(0.0, slope, -1.0).normalize();
            let place = Transform::from_rotation(Quat::from_rotation_y(a + FRAC_PI_2 / 3.0))
                * at(0.0, y, -radius(y)).with_rotation(Quat::from_rotation_arc(Vec3::Y, out))
                * Transform::from_scale(Vec3::splat(size));
            metal.append(&ring, place);
            windows.append(&glass, place);
        }
    }
    let tip = capsule(0.14, 1.6, 12);
    metal.append(&tip, at(0.0, ROCKET_HEIGHT + 0.1, 0.0));
    toy.part("metal", metal, SurfaceKind::BrushedSteel);
    toy.part(
        "windows",
        windows,
        Surface::tinted(SurfaceKind::ColorPlastic, [28, 52, 84]),
    );
    toy
}
