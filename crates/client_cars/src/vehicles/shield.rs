//! The shield around a car that has just appeared or picked one up: a cage of fine glowing hexagons that
//! hugs the car, with a band of light running over it from nose to tail.

use super::rig::{Rig, RigPart};
use super::spring::{flicker, ramp};
use asset_gen::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// The cage is cut into this many rings from nose to tail, each with its own brightness. An odd number,
/// because a whole row of cells lies exactly in the middle: it must not sit on the border of two rings.
const RINGS: usize = 9;
/// Seconds it takes to unfold, and seconds before the end when it starts to fail.
const UNFOLD: f32 = 0.35;
const FAILING: f32 = 0.7;
/// The cage is a box with very round corners. The higher, the closer it gets to the corners of the car.
const SQUARE: f32 = 5.0;
/// Half the size of the cage as a share of the size of the car. Keeps the corners of the car inside.
const ROOM: f32 = 0.65;
/// Share of a cell that is border, and the gap between cells.
const RIM: f32 = 0.055;
const GAP: f32 = 0.02;
/// Brightness of the cage and of the band that runs over it, see [`Glow`]. It must never hide the car.
const FAINT: f32 = 0.07;
const BRIGHT: f32 = 0.6;
/// Runs of the band per second, and its width as a share of the car.
const RUNS: f32 = 0.8;
const BAND: f32 = 0.16;
const AFTER_SPAWN: [u8; 3] = [84, 186, 255];
/// The shield of a pickup, which holds while its owner shoots, is golden.
const FROM_PICKUP: [u8; 3] = [255, 176, 44];

/// The meshes of the cage, made once.
#[derive(Resource)]
pub struct ShieldCage([Handle<Mesh>; RINGS]);

/// The cage of one car.
#[derive(Debug, Default)]
pub struct Shield {
    rings: Vec<Entity>,
    /// It comes from a pickup.
    star: bool,
    age: f32,
}

pub fn make_cage(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(ShieldCage(
        cage().map(|ring| meshes.add(ring.mesh(SurfaceKind::ColorGlow))),
    ));
}

/// Puts the cage up while a car is shielded and takes it down afterwards.
pub fn guard(
    mut commands: Commands,
    time: Res<Time>,
    cage: Res<ShieldCage>,
    mut cars: Query<(&mut Rig, Option<&Status>)>,
    mut rings: Query<(&mut Transform, &mut Glow), With<RigPart>>,
    mut surfaces: Surfaces,
) {
    for (mut rig, status) in &mut cars {
        let left = status.map_or(0.0, |s| s.shielded);
        let star = status.is_some_and(|s| s.star);
        // A pickup taken while the first shield still holds gets a cage of its own colour.
        let over = left <= 0.0 || rig.shield.star != star;
        if over && !rig.shield.rings.is_empty() {
            for ring in std::mem::take(&mut rig.shield).rings {
                commands.entity(ring).despawn();
            }
        }
        if left <= 0.0 {
            continue;
        }
        let size = rig.loadout.shell.spec().size;
        let (root, seed) = (rig.root, rig.root.index_u32());
        if rig.shield.rings.is_empty() {
            let color = if star { FROM_PICKUP } else { AFTER_SPAWN };
            let glow = surfaces.get(Surface::tinted(SurfaceKind::ColorGlow, color));
            let rings = cage.0.iter().map(|mesh| {
                let ring = commands.spawn((
                    RigPart,
                    ChildOf(root),
                    visual(mesh.clone(), &glow),
                    Glow(FAINT),
                    Transform::from_scale(Vec3::splat(0.01)),
                ));
                ring.id()
            });
            rig.shield = Shield {
                rings: rings.collect(),
                star,
                age: 0.0,
            };
        }
        let shield = &mut rig.shield;
        shield.age += time.delta_secs();
        for (index, ring) in shield.rings.iter().enumerate() {
            let Ok((mut at, mut glow)) = rings.get_mut(*ring) else {
                continue;
            };
            let place = (index as f32 + 0.5) / RINGS as f32;
            let failing =
                left < FAILING && flicker(shield.age, 24.0, seed + index as u32) > left / FAILING;
            let shown = if failing {
                0.0
            } else {
                unfolded(place, shield.age)
            };
            *at = Transform {
                translation: Vec3::Y * size.y * 0.5,
                scale: (size * ROOM * shown).max(Vec3::splat(1e-3)),
                ..default()
            };
            glow.set_if_neq(Glow(brightness(place, shield.age)));
        }
    }
}

/// Size of a ring while the cage unfolds, nose first. It snaps open a little too far.
fn unfolded(place: f32, age: f32) -> f32 {
    let t = age / UNFOLD - place;
    ramp(t) * (1.0 + 0.1 * (1.0 - ramp(t - 1.0)))
}

/// The band of light: bright where it is now, faint everywhere else.
fn brightness(place: f32, age: f32) -> f32 {
    // The way is longer than the car, so there is a pause between two runs.
    let band = (age * RUNS).fract() * 1.8 - 0.2;
    let off = (place - band) / BAND;
    FAINT + (BRIGHT - FAINT) * (-off * off).exp()
}

/// Hexagon outlines on a round box of half size 1, dealt out to the rings from nose to tail.
fn cage() -> [MeshData; RINGS] {
    let (points, triangles) = sphere();
    // The cells of the cage are the corners of the triangles, seen as faces.
    let mut around: Vec<Vec<Vec3>> = vec![Vec::new(); points.len()];
    for triangle in &triangles {
        let middle = triangle.map(|i| points[i]).iter().sum::<Vec3>().normalize();
        for corner in triangle {
            around[*corner].push(middle);
        }
    }
    let mut rings: [MeshData; RINGS] = Default::default();
    for (center, corners) in points.iter().zip(&mut around) {
        let across = center.any_orthonormal_vector();
        let up = center.cross(across);
        let angle = |p: &Vec3| (p.dot(up)).atan2(p.dot(across));
        corners.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        let at = |corner: Vec3, share: f32| boxed(center.lerp(corner, share));
        let ring = ((center.z + 1.0) / 2.0 * RINGS as f32) as usize;
        let mesh = &mut rings[ring.min(RINGS - 1)];
        for (i, corner) in corners.iter().enumerate() {
            let next = corners[(i + 1) % corners.len()];
            let (outer, inner) = (1.0 - GAP, 1.0 - GAP - RIM);
            mesh.quad(
                [
                    at(*corner, outer),
                    at(next, outer),
                    at(next, inner),
                    at(*corner, inner),
                ],
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
            );
        }
    }
    rings
}

/// The point of the round box in this direction.
fn boxed(direction: Vec3) -> Vec3 {
    let sum: f32 = direction
        .to_array()
        .map(|v| v.abs().powf(SQUARE))
        .iter()
        .sum();
    direction / sum.powf(1.0 / SQUARE).max(1e-6)
}

/// A sphere of evenly spread points: an icosahedron with every triangle cut into four, twice.
fn sphere() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let g = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        (-1.0, g, 0.0),
        (1.0, g, 0.0),
        (-1.0, -g, 0.0),
        (1.0, -g, 0.0),
        (0.0, -1.0, g),
        (0.0, 1.0, g),
        (0.0, -1.0, -g),
        (0.0, 1.0, -g),
        (g, 0.0, -1.0),
        (g, 0.0, 1.0),
        (-g, 0.0, -1.0),
        (-g, 0.0, 1.0),
    ]
    .map(|(x, y, z)| Vec3::new(x, y, z).normalize())
    .to_vec();
    let mut triangles: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..2 {
        let mut halves: HashMap<(usize, usize), usize> = HashMap::default();
        let mut half = |a: usize, b: usize| {
            *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
                points.push((points[a] + points[b]).normalize());
                points.len() - 1
            })
        };
        triangles = triangles
            .iter()
            .flat_map(|[a, b, c]| {
                let (ab, bc, ca) = (half(*a, *b), half(*b, *c), half(*c, *a));
                [[*a, ab, ca], [*b, bc, ab], [*c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    (points, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cage_is_closed_light_and_faces_outwards() {
        let rings = cage();
        let count: usize = rings.iter().map(MeshData::triangle_count).sum();
        assert_eq!(count, (12 * 5 + 150 * 6) * 2);
        for (index, ring) in rings.iter().enumerate() {
            let opposite = &rings[RINGS - 1 - index];
            assert!(ring.triangle_count() > count / 20, "cells are shared out");
            assert_eq!(ring.triangle_count(), opposite.triangle_count());
            for corner in ring.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| ring.positions[corner[i] as usize]);
                assert!((b - a).cross(c - a).dot(a) > 0.0);
            }
        }
    }

    #[test]
    fn the_corners_of_the_car_stay_inside() {
        let corner = boxed(Vec3::ONE) * ROOM;
        assert!(corner.min_element() > 0.5, "{corner}");
        // And the cage of a car 9 units long does not stand far off its nose.
        let nose = boxed(Vec3::Z).z * ROOM * 9.0;
        assert!(nose - 4.5 < 1.5, "{nose}");
    }

    #[test]
    fn one_band_runs_from_nose_to_tail() {
        let brightest = |age: f32| {
            (0..RINGS)
                .map(|i| (i as f32 + 0.5) / RINGS as f32)
                .max_by(|a, b| brightness(*a, age).total_cmp(&brightness(*b, age)))
                .unwrap()
        };
        assert!(brightest(0.2 / RUNS) < brightest(0.45 / RUNS));
        assert!((0..100).all(|i| brightness(0.5, i as f32 * 0.03) <= BRIGHT));
        assert!(unfolded(0.9, UNFOLD * 0.5) < unfolded(0.1, UNFOLD * 0.5));
        assert!((unfolded(0.9, UNFOLD * 4.0) - 1.0).abs() < 1e-3);
    }
}
