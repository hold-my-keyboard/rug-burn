//! Engine and wagons.

use super::{GAUGE, GROOVE, v};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::poly::rounded_rect;
use crate::toys::geom::shapes::{cylinder, dome, extrude};
use crate::toys::geom::{Profile, Rng, revolve, rounded_corners};
use crate::toys::toy::{Group, Toy, density};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// Distance from coupler to coupler that a wagon adds to a train.
pub const WAGON_LENGTH: f32 = 8.6;
const ENGINE_LENGTH: f32 = 10.4;

fn paint(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::PaintedWood, color)
}

const PAINTS: [[u8; 3]; 6] = [
    [200, 38, 40],
    [30, 96, 170],
    [36, 132, 82],
    [240, 176, 30],
    [226, 98, 34],
    [108, 62, 140],
];

/// `Y` of a turned part to `X`: wheels and axles.
fn sideways() -> Quat {
    Quat::from_rotation_z(-FRAC_PI_2)
}

/// Four wheels with painted tyres, dished sides and brass-coloured pins.
fn wheels(toy: &mut Toy, places: &[(f32, f32)], half_gauge: f32, color: [u8; 3]) {
    let (mut wood, mut pins, mut tyre) = (
        MeshData::default(),
        MeshData::default(),
        MeshData::default(),
    );
    for &(z, radius) in places {
        let width = 0.62;
        let disc = rounded_corners(
            &[
                (v(0.0, width * 0.30), 0.0),
                (v(radius * 0.30, width * 0.30), 0.05),
                (v(radius * 0.38, width * 0.42), 0.05),
                (v(radius * 0.46, width * 0.30), 0.05),
                (v(radius * 0.78, width * 0.30), 0.06),
                (v(radius * 0.84, width * 0.5), 0.04),
            ],
            false,
            1,
        );
        let rim = rounded_corners(
            &[
                (v(radius * 0.84, width * 0.5), 0.0),
                (v(radius, width * 0.5), 0.09),
                (v(radius, -width * 0.5), 0.09),
                (v(0.0, -width * 0.5), 0.0),
            ],
            false,
            2,
        );
        let up = |points: &[Vec2]| -> MeshData {
            let mut points = points.to_vec();
            points.reverse();
            revolve(&Profile::line_with(&points, 0.7), 28, radius)
        };
        let (disc, rim) = (up(&disc), up(&rim));
        let pin = dome(radius * 0.17, radius * 0.10, 14);
        for side in [-1.0, 1.0] {
            let turn = if side > 0.0 {
                sideways()
            } else {
                Quat::from_rotation_z(FRAC_PI_2)
            };
            let at = Transform::from_xyz(side * half_gauge, radius + GROOVE, z).with_rotation(turn);
            wood.append(&disc, at);
            tyre.append(&rim, at);
            pins.append(&pin, at * Transform::from_xyz(0.0, width * 0.29, 0.0));
        }
        let axle = cylinder(0.16, half_gauge * 2.0, 0.0, 10);
        let at = Transform::from_xyz(half_gauge, radius + GROOVE, z)
            .with_rotation(Quat::from_rotation_z(FRAC_PI_2));
        pins.append(&axle, at);
    }
    toy.part("wheels", wood, paint(color));
    toy.part("tyres", tyre, paint([44, 42, 44]));
    toy.part("pins", pins, SurfaceKind::Brass);
}

/// Magnets in little cups at both ends of a carriage.
fn couplers(toy: &mut Toy, half: f32) {
    let cup = revolve(
        &Profile::ring(&rounded_corners(
            &[
                (v(0.0, 0.0), 0.0),
                (v(0.62, 0.0), 0.0),
                (v(0.62, 0.42), 0.08),
                (v(0.42, 0.42), 0.04),
                (v(0.42, 0.34), 0.0),
                (v(0.0, 0.34), 0.0),
            ],
            true,
            2,
        )),
        24,
        0.6,
    );
    let magnet = cylinder(0.40, 0.20, 0.05, 20);
    let (mut cups, mut metal) = (MeshData::default(), MeshData::default());
    for side in [-1.0, 1.0] {
        let out = Quat::from_rotation_arc(Vec3::Y, Vec3::Z * side);
        let at = Transform::from_xyz(0.0, 2.05, side * (half - 0.03)).with_rotation(out);
        cups.append(&cup, at);
        metal.append(&magnet, at * Transform::from_xyz(0.0, 0.26, 0.0));
    }
    toy.part("cups", cups, paint([44, 42, 44]));
    toy.part("magnets", metal, SurfaceKind::BrushedSteel);
}

/// A plate seen from above, rounded at its corners, from `y0` to `y1`.
fn floor_plate(half: Vec2, corner: f32, y0: f32, y1: f32) -> MeshData {
    let outline = rounded_rect(-half, half, corner, 5);
    let up = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    extrude(&outline, &[], y0, y1, 0.10, 0.10, 2).transformed(up)
}

/// A section drawn from the front (`x` right, `y` up) and pushed along `Z` from `z0` to `z1`.
fn along(section: &[Vec2], z0: f32, z1: f32, bevel: f32) -> MeshData {
    extrude(section, &[], z0, z1, bevel, bevel, 2)
}

/// The engine, about 10 long and 7 high, its wheels in the grooves of the track.
pub fn train_engine(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::LetterBlock, 150.0 * density::WOOD * 1.3).tough(80.0);
    let wood = GroundSurface::Hardwood;
    let at = |y: f32, z: f32| Transform::from_xyz(0.0, y, z);
    toy.solid(
        SolidShape::Box {
            half: Vec3::new(1.65, 0.75, 4.5),
        },
        at(GROOVE + 0.75, 0.0),
        wood,
    );
    toy.solid(
        SolidShape::Box {
            half: Vec3::new(1.4, 1.35, 2.8),
        },
        at(3.65, -1.6),
        wood,
    );
    toy.solid(
        SolidShape::Box {
            half: Vec3::new(1.8, 2.2, 1.6),
        },
        at(4.4, 2.75),
        wood,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x7A1);
    let main = PAINTS[seed as usize % PAINTS.len()];
    let trim = PAINTS[(seed as usize + 1 + rng.below(4) as usize) % PAINTS.len()];
    toy.part(
        "frame",
        floor_plate(v(1.6, 4.5), 0.9, 1.72, 2.42),
        SurfaceKind::PineRaw,
    );
    // Boiler with a face plate, bands, chimney and domes.
    let lying = Quat::from_rotation_x(FRAC_PI_2);
    let boiler = cylinder(1.42, 5.6, 0.16, 48);
    toy.part(
        "boiler",
        boiler.transformed(at(3.7, -4.3).with_rotation(lying)),
        paint(main),
    );
    let band = revolve(
        &Profile::ring(&rounded_corners(
            &[
                (v(1.38, 0.0), 0.0),
                (v(1.50, 0.0), 0.04),
                (v(1.50, 0.42), 0.04),
                (v(1.38, 0.42), 0.0),
            ],
            true,
            2,
        )),
        48,
        1.5,
    );
    let mut trims = MeshData::default();
    for z in [-3.7, -1.9, 0.1] {
        trims.append(&band, at(3.7, z).with_rotation(lying));
    }
    let chimney = rounded_corners(
        &[
            (v(0.0, 0.0), 0.0),
            (v(0.62, 0.0), 0.0),
            (v(0.52, 0.5), 0.2),
            (v(0.52, 1.25), 0.2),
            (v(0.86, 1.95), 0.12),
            (v(0.80, 2.15), 0.08),
            (v(0.50, 2.15), 0.05),
            (v(0.46, 1.6), 0.0),
            (v(0.0, 1.6), 0.0),
        ],
        true,
        3,
    );
    let dark = revolve(&Profile::ring_with(&chimney, 0.8), 32, 0.7).transformed(at(4.85, -3.1));
    let mut black = dark;
    let face = cylinder(1.16, 0.22, 0.08, 40);
    let front = Quat::from_rotation_x(-FRAC_PI_2);
    black.append(&face, at(3.7, -4.24).with_rotation(front));
    toy.part("chimney", black, paint([44, 42, 44]));
    let bell = rounded_corners(
        &[
            (v(0.0, 0.0), 0.0),
            (v(0.60, 0.0), 0.0),
            (v(0.60, 0.35), 0.15),
            (v(0.40, 0.95), 0.25),
            (v(0.0, 1.05), 0.0),
        ],
        true,
        4,
    );
    let bell = revolve(&Profile::ring_with(&bell, 0.9), 28, 0.6);
    trims.append(&bell, at(4.95, -1.0));
    let lamp = cylinder(0.42, 0.30, 0.08, 24);
    trims.append(&lamp, at(3.95, -4.42).with_rotation(front));
    toy.part("trims", trims, paint(trim));
    let glass = dome(0.30, 0.14, 20);
    toy.part(
        "lamp",
        glass.transformed(at(3.95, -4.71).with_rotation(front)),
        Surface::tinted(SurfaceKind::ColorPlastic, [250, 240, 200]),
    );
    // The cab, drawn from the side: windows go right through.
    let side = Quat::from_rotation_y(FRAC_PI_2);
    let outline = rounded_corners(
        &[
            (v(-1.5, 2.3), 0.26),
            (v(1.6, 2.3), 0.26),
            (v(1.6, 6.3), 0.26),
            (v(-1.5, 6.3), 0.26),
        ],
        true,
        3,
    );
    let window = rounded_rect(v(-0.85, 4.2), v(0.95, 5.7), 0.35, 5);
    // `x` of the drawing runs to `-Z`, its thickness to `X`.
    let cab = extrude(&outline, &[window], -1.55, 1.55, 0.12, 0.12, 3);
    toy.part(
        "cab",
        cab.transformed(at(0.0, 2.75).with_rotation(side)),
        paint(main),
    );
    // Front and rear windows are painted recesses with round tops.
    let pane = rounded_rect(v(-0.95, 4.35), v(0.95, 5.65), 0.42, 5);
    let panes = extrude(&pane, &[], 1.10, 1.64, 0.03, 0.03, 1);
    let mut glass = panes.transformed(at(0.0, 2.72));
    glass.append(
        &panes,
        at(0.0, 2.72).with_rotation(Quat::from_rotation_y(PI)),
    );
    toy.part("panes", glass, paint([236, 226, 200]));
    let mut roof: Vec<Vec2> = (0..=12)
        .map(|i| {
            let x = 2.0 - 4.0 * i as f32 / 12.0;
            v(x, 6.86 - 0.62 * (x / 2.0) * (x / 2.0))
        })
        .collect();
    roof.extend((0..=12).map(|i| {
        let x = -2.0 + 4.0 * i as f32 / 12.0;
        v(x, 6.50 - 0.58 * (x / 2.0) * (x / 2.0))
    }));
    toy.part("roof", along(&roof, 0.75, 4.85, 0.08), paint(trim));
    wheels(
        &mut toy,
        &[(-3.3, 0.78), (-1.2, 0.78), (2.7, 1.18)],
        GAUGE + 0.03,
        trim,
    );
    couplers(&mut toy, 4.5);
    toy
}

/// A wagon that carries logs, blocks or a tank, depending on the seed.
pub fn train_wagon(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::LetterBlock, 95.0 * density::WOOD * 1.3).tough(60.0);
    let half = (WAGON_LENGTH - 0.9) / 2.0;
    let load = seed % 3;
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    toy.solid(
        SolidShape::Box {
            half: Vec3::new(1.65, 0.80, half),
        },
        at(0.0, GROOVE + 0.80, 0.0),
        GroundSurface::Hardwood,
    );
    toy.solid(
        SolidShape::Box {
            half: Vec3::new(1.35, 1.15, half - 0.8),
        },
        at(0.0, 3.55, 0.0),
        GroundSurface::Hardwood,
    );
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x3A60);
    let color = PAINTS[(seed as usize * 2 + 1) % PAINTS.len()];
    toy.part(
        "frame",
        floor_plate(v(1.6, half), 0.5, 1.72, 2.42),
        SurfaceKind::PineRaw,
    );
    let lying = Quat::from_rotation_x(FRAC_PI_2);
    match load {
        0 => {
            // Three logs with bark-coloured sides between four posts.
            let (mut logs, mut posts) = (MeshData::default(), MeshData::default());
            let log = cylinder(0.72, half * 2.0 - 1.0, 0.08, 28);
            for (x, y) in [(-0.76, 3.12), (0.76, 3.12), (0.0, 4.38)] {
                let z = -half + 0.5 + rng.range(-0.15, 0.15);
                logs.append(&log, at(x, y, z).with_rotation(lying));
            }
            let post = cylinder(0.17, 1.7, 0.08, 12);
            for x in [-1.42, 1.42] {
                for z in [-half * 0.55, half * 0.55] {
                    posts.append(&post, at(x, 2.35, z));
                }
            }
            toy.part("logs", logs, paint([150, 92, 48]));
            toy.part("posts", posts, paint(color));
        }
        1 => {
            // Blocks in a box with low sides.
            let mut sides = MeshData::default();
            let long = rounded_box(Vec3::new(0.14, 0.62, half - 0.2), 0.08, 2);
            let short = rounded_box(Vec3::new(1.5, 0.62, 0.14), 0.08, 2);
            for s in [-1.0, 1.0] {
                sides.append(&long, at(s * 1.42, 2.95, 0.0));
                sides.append(&short, at(0.0, 2.95, s * (half - 0.32)));
            }
            toy.part("box", sides, paint(color));
            for (i, z) in [-2.25, 0.0, 2.25].into_iter().enumerate() {
                let block = rounded_box(Vec3::splat(1.02), 0.14, 3);
                let turn = Quat::from_rotation_y(rng.range(-0.12, 0.12));
                let paint_color = PAINTS[(seed as usize + i * 2) % PAINTS.len()];
                toy.part(
                    "block",
                    block.transformed(at(rng.range(-0.15, 0.15), 3.44, z).with_rotation(turn)),
                    paint(paint_color),
                );
            }
        }
        _ => {
            let tank = cylinder(1.32, half * 2.0 - 1.4, 0.45, 40);
            let mut body = tank.transformed(at(0.0, 3.62, -half + 0.7).with_rotation(lying));
            let hatch = cylinder(0.52, 0.55, 0.10, 24);
            body.append(&hatch, at(0.0, 4.80, 0.0));
            toy.part("tank", body, paint(color));
            let mut straps = MeshData::default();
            let strap = revolve(
                &Profile::ring(&[v(1.28, 0.0), v(1.38, 0.05), v(1.38, 0.40), v(1.28, 0.45)]),
                40,
                1.4,
            );
            for z in [-half * 0.5, half * 0.5 - 0.45] {
                straps.append(&strap, at(0.0, 3.62, z).with_rotation(lying));
            }
            toy.part("straps", straps, paint([240, 232, 212]));
        }
    }
    wheels(
        &mut toy,
        &[(-half + 1.4, 0.78), (half - 1.4, 0.78)],
        GAUGE + 0.03,
        PAINTS[(seed as usize + 3) % PAINTS.len()],
    );
    couplers(&mut toy, half);
    toy
}

/// An engine with wagons behind it on straight track, the engine's middle on the origin.
pub fn train(wagons: u32, seed: u32, detail: Detail) -> Group {
    let mut out = Group::default();
    let engine = out.add(train_engine(seed, detail));
    out.places.push((engine, Transform::IDENTITY));
    let mut z = ENGINE_LENGTH / 2.0;
    for i in 0..wagons {
        let wagon = out.add(train_wagon(seed + i, detail));
        z += WAGON_LENGTH / 2.0;
        out.places.push((wagon, Transform::from_xyz(0.0, 0.0, z)));
        z += WAGON_LENGTH / 2.0;
    }
    out
}
