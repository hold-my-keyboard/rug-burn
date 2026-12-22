//! Jars, cans, boxes, small parts and the desk lamp. Each function returns a [`Kit`] with the thing
//! standing or lying on `y = 0`, at its real size in centimetres.

use super::Kit;
use super::shapes::{block, cylinder, plate, rod, sweep, turned};
use super::tools::{plastic, steel};
use crate::mesh::{MeshData, rounded_box};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// A little glass pot of model paint. With `open`, the lid is off and the paint shows.
pub fn paint_jar(color: [u8; 3], open: bool) -> Kit {
    let mut kit = Kit::default();
    let glass = Surface::tinted(SurfaceKind::EnamelMetal, color);
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (1.35, 0.0),
                (1.55, 0.15),
                (1.6, 0.4),
                (1.6, 2.5),
                (1.35, 2.85),
                (1.3, 3.0),
                (1.3, 3.2),
                (1.12, 3.2),
                (1.12, 2.7),
                (0.0, 2.7),
            ],
            32,
        ),
        glass,
        Transform::IDENTITY,
    );
    // Kraft paper round the belly. The colours are the show, so it covers less than half of them.
    kit.add(
        &turned(
            &[(1.615, 0.62), (1.63, 0.64), (1.63, 1.5), (1.615, 1.52)],
            32,
        ),
        Surface::tinted(SurfaceKind::PaperSheet, [222, 188, 138]),
        Transform::IDENTITY,
    );
    if !open {
        kit.place(&jar_lid(color), Transform::from_xyz(0.0, 2.95, 0.0));
    }
    kit
}

/// The lid of a [`paint_jar`]: black, with a dot of the colour on top.
pub fn jar_lid(color: [u8; 3]) -> Kit {
    let mut kit = Kit::default();
    let black = plastic([34, 34, 38]);
    kit.add(&cylinder(1.5, 0.95, 0.1, 32), black, Transform::IDENTITY);
    let rib = rounded_box(Vec3::new(0.04, 0.34, 0.06), 0.03, 1);
    for i in 0..30 {
        let turn = Quat::from_rotation_y(i as f32 / 30.0 * TAU);
        kit.add(
            &rib,
            black,
            Transform::from_translation(turn * Vec3::new(1.5, 0.45, 0.0)).with_rotation(turn),
        );
    }
    kit.add(
        &cylinder(1.02, 0.03, 0.01, 28),
        plastic(color),
        Transform::from_xyz(0.0, 0.945, 0.0),
    );
    kit
}

/// A spray can with its cap in the colour of the paint.
pub fn spray_can(color: [u8; 3]) -> Kit {
    let mut kit = Kit::default();
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (2.3, 0.0),
                (2.5, 0.15),
                (2.55, 0.35),
                (2.5, 0.5),
                (2.5, 11.4),
                (2.55, 11.6),
                (2.4, 11.8),
                (2.0, 12.4),
                (0.0, 12.4),
            ],
            36,
        ),
        Surface::tinted(SurfaceKind::SodaCan, [225, 226, 230]),
        Transform::IDENTITY,
    );
    for (low, high) in [(1.2, 3.6), (4.0, 4.4)] {
        kit.add(
            &turned(
                &[(2.51, low), (2.53, low + 0.02), (2.53, high), (2.51, high)],
                36,
            ),
            plastic(color),
            Transform::IDENTITY,
        );
    }
    kit.add(
        &turned(
            &[
                (0.0, 12.0),
                (2.3, 12.0),
                (2.32, 12.1),
                (2.2, 15.0),
                (2.05, 15.3),
                (0.0, 15.3),
            ],
            36,
        ),
        plastic(color),
        Transform::IDENTITY,
    );
    kit
}

/// A roll of tape, lying on its side.
pub fn tape(color: [u8; 3], radius: f32, width: f32) -> Kit {
    let mut kit = Kit::default();
    let core = radius * 0.62;
    kit.add(
        &turned(
            &[
                (core, 0.0),
                (radius - 0.05, 0.0),
                (radius, 0.05),
                (radius, width - 0.05),
                (radius - 0.05, width),
                (core, width),
            ],
            40,
        ),
        Surface::tinted(SurfaceKind::PaperEdge, color),
        Transform::IDENTITY,
    );
    kit.add(
        &turned(
            &[
                (core, width - 0.02),
                (core - 0.25, width - 0.02),
                (core - 0.25, 0.02),
                (core, 0.02),
            ],
            40,
        ),
        Surface::from(SurfaceKind::Cardboard),
        Transform::IDENTITY,
    );
    kit
}

/// A mug without handle, open at the top, to stand brushes in.
pub fn pot(surface: Surface, radius: f32, height: f32) -> Kit {
    let mut kit = Kit::default();
    let r = radius;
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (r - 0.3, 0.0),
                (r - 0.05, 0.15),
                (r, 0.4),
                (r, height - 0.1),
                (r - 0.1, height),
                (r - 0.22, height),
                (r - 0.32, height - 0.1),
                (r - 0.32, 0.5),
                (0.0, 0.5),
            ],
            40,
        ),
        surface,
        Transform::IDENTITY,
    );
    kit
}

/// A pan-head screw standing on its head, `length` long.
pub fn screw(length: f32) -> Kit {
    let mut kit = Kit::default();
    let r = 0.11;
    let mut thread = vec![
        (0.0, 0.0),
        (0.22, 0.0),
        (0.24, 0.05),
        (0.2, 0.14),
        (r, 0.16),
    ];
    let turns = ((length - 0.35) / 0.09).max(1.0) as usize;
    for i in 0..turns {
        let y = 0.2 + i as f32 * 0.09;
        thread.push((r * 0.72, y));
        thread.push((r, y + 0.045));
    }
    thread.extend([(r * 0.6, length - 0.1), (0.0, length)]);
    kit.add(&turned(&thread, 12), steel(), Transform::IDENTITY);
    kit
}

/// A hexagon nut lying flat.
pub fn nut(size: f32) -> Kit {
    let mut kit = Kit::default();
    let ring = |r: f32, corners: usize| -> Vec<Vec2> {
        (0..corners)
            .map(|i| Vec2::from_angle(i as f32 / corners as f32 * TAU) * r)
            .collect()
    };
    // Two half shells, so that the hole needs no special triangulation.
    let (outer, inner) = (ring(size * 0.5, 6), ring(size * 0.27, 12));
    for half in 0..2 {
        let mut outline: Vec<Vec2> = (0..=3).map(|i| outer[(half * 3 + i) % 6]).collect();
        outline.extend((0..=6).rev().map(|i| inner[(half * 6 + i) % 12]));
        kit.add(
            &plate(&outline, size * 0.42, size * 0.04),
            Surface::from(SurfaceKind::Brass),
            Transform::IDENTITY,
        );
    }
    kit
}

/// A coil spring lying along `+X`.
pub fn spring(radius: f32, length: f32, turns: f32) -> MeshData {
    let steps = (turns * 14.0) as usize;
    let path: Vec<Vec3> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = t * turns * TAU;
            Vec3::new(t * length, radius + a.sin() * radius, a.cos() * radius)
        })
        .collect();
    sweep(&path, |_| radius * 0.14, 6)
}

/// A steel toolbox with a lid, latches and a handle.
pub fn toolbox(color: [u8; 3], size: Vec3) -> Kit {
    let mut kit = Kit::default();
    let paint = Surface::tinted(SurfaceKind::EnamelMetal, color);
    let lid = size.y * 0.62;
    kit.add(
        &block(Vec3::new(size.x, lid, size.z), 0.5),
        paint,
        Transform::IDENTITY,
    );
    kit.add(
        &block(Vec3::new(size.x + 0.5, size.y - lid, size.z + 0.5), 0.7),
        paint,
        Transform::from_xyz(0.0, lid + 0.12, 0.0),
    );
    for side in [-1.0, 1.0] {
        let x = side * size.x * 0.32;
        kit.add(
            &block(Vec3::new(2.2, 3.0, 0.5), 0.15),
            Surface::from(SurfaceKind::Chrome),
            Transform::from_xyz(x, lid - 1.4, size.z / 2.0 + 0.4),
        );
    }
    let top = size.y + 0.2;
    let grip = [
        Vec3::new(-5.0, top - 0.2, 0.0),
        Vec3::new(-4.6, top + 1.9, 0.0),
        Vec3::new(-3.6, top + 2.4, 0.0),
        Vec3::new(3.6, top + 2.4, 0.0),
        Vec3::new(4.6, top + 1.9, 0.0),
        Vec3::new(5.0, top - 0.2, 0.0),
    ];
    kit.add(&sweep(&grip, |_| 0.42, 14), steel(), Transform::IDENTITY);
    kit
}

/// A cabinet of small see-through drawers, `columns` by `rows`.
pub fn organiser(columns: usize, rows: usize, colors: &[[u8; 3]]) -> Kit {
    let mut kit = Kit::default();
    let cell = Vec2::new(5.4, 3.9);
    let size = Vec3::new(
        columns as f32 * cell.x + 0.8,
        rows as f32 * cell.y + 0.8,
        13.0,
    );
    let frame = plastic([44, 50, 62]);
    kit.add(
        &block(Vec3::new(size.x, size.y, size.z - 0.8), 0.3),
        frame,
        Transform::from_xyz(0.0, 0.0, -0.4),
    );
    for row in 0..rows {
        for column in 0..columns {
            let i = row * columns + column;
            let color = colors[(i * 5 + row) % colors.len()];
            let x = (column as f32 + 0.5) * cell.x - size.x / 2.0 + 0.4;
            let y = 0.4 + row as f32 * cell.y;
            // One drawer never closes all the way.
            let out = if i % 7 == 3 { 2.2 } else { 0.0 };
            let front = Transform::from_xyz(x, y + 0.2, size.z / 2.0 - 0.5 + out);
            kit.add(
                &block(Vec3::new(cell.x - 0.4, cell.y - 0.4, 0.5), 0.16),
                plastic(color),
                front,
            );
            kit.add(
                &block(Vec3::new(1.9, 0.42, 0.8), 0.14),
                plastic(color),
                front * Transform::from_xyz(0.0, cell.y * 0.28, 0.5),
            );
            kit.add(
                &block(Vec3::new(3.0, 1.0, 0.06), 0.02),
                Surface::from(SurfaceKind::PaperSheet),
                front * Transform::from_xyz(0.0, cell.y * 0.52, 0.25),
            );
            if out > 0.0 {
                kit.add(
                    &block(Vec3::new(cell.x - 0.8, cell.y - 1.0, out + 0.4), 0.08),
                    plastic(color),
                    front * Transform::from_xyz(0.0, 0.2, -out / 2.0),
                );
            }
        }
    }
    kit
}

/// A spring-arm desk lamp. `head` is where the middle of the shade's opening is and `target` what it
/// points at, both relative to the foot. Returns the kit; the light itself is the game's.
pub fn desk_lamp(color: [u8; 3], head: Vec3, target: Vec3) -> Kit {
    let mut kit = Kit::default();
    let paint = Surface::tinted(SurfaceKind::EnamelMetal, color);
    let dark = Surface::from(SurfaceKind::BlackPlastic);
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (6.6, 0.0),
                (6.8, 0.2),
                (6.8, 0.9),
                (6.4, 1.3),
                (1.6, 1.9),
                (1.1, 2.6),
                (0.0, 2.6),
            ],
            48,
        ),
        paint,
        Transform::IDENTITY,
    );
    let aim = (target - head).normalize_or(Vec3::NEG_Y);
    let neck = head - aim * 6.4;
    let shoulder = Vec3::new(0.0, 3.2, 0.0);
    // The elbow is thrown back, away from the head.
    let flat = Vec3::new(neck.x, 0.0, neck.z).normalize_or(Vec3::X);
    let elbow = Vec3::Y * (neck.y * 0.78 + 6.0) - flat * neck.length() * 0.34;
    let across = flat.cross(Vec3::Y);
    for (from, to) in [(shoulder, elbow), (elbow, neck)] {
        for side in [-0.5, 0.5] {
            kit.add(
                &rod(from + across * side, to + across * side, 0.22, 10),
                Surface::from(SurfaceKind::Chrome),
                Transform::IDENTITY,
            );
        }
        // The spring that holds the arm up.
        let along = to - from;
        let a = from + along * 0.12 + across * 0.02;
        let coil = spring(0.36, along.length() * 0.42, 22.0);
        kit.add(
            &coil,
            steel(),
            Transform::from_translation(a)
                .with_rotation(Quat::from_rotation_arc(Vec3::X, along.normalize()))
                * Transform::from_xyz(0.0, -0.36, 0.0),
        );
    }
    let hinge = cylinder(0.62, 2.0, 0.1, 20);
    for joint in [shoulder, elbow, neck] {
        kit.add(
            &hinge,
            dark,
            Transform::from_translation(joint - across * 1.0)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, across)),
        );
    }
    let to_head =
        Transform::from_translation(neck).with_rotation(Quat::from_rotation_arc(Vec3::Y, aim));
    kit.add(
        &turned(
            &[
                (0.0, -1.0),
                (0.9, -1.0),
                (1.4, -0.7),
                (1.6, 0.2),
                (1.8, 1.4),
                (3.0, 2.6),
                (4.3, 4.6),
                (4.75, 6.3),
                (4.85, 6.4),
                (4.7, 6.4),
                (4.55, 6.2),
                (4.1, 4.7),
                (2.8, 2.9),
                (1.5, 1.9),
                (0.0, 1.9),
            ],
            48,
        ),
        paint,
        to_head,
    );
    kit.add(
        &turned(
            &[
                (0.0, 1.8),
                (0.85, 1.8),
                (0.9, 2.3),
                (1.35, 3.0),
                (1.5, 3.7),
                (1.3, 4.5),
                (0.8, 5.0),
                (0.0, 5.15),
            ],
            24,
        ),
        Surface::from(SurfaceKind::LampBulb),
        to_head,
    );
    kit
}

/// Bright colours of the paints on this bench.
pub const PAINTS: [[u8; 3]; 9] = [
    [214, 38, 30],
    [255, 122, 26],
    [250, 196, 40],
    [46, 160, 90],
    [24, 156, 170],
    [40, 96, 210],
    [122, 66, 180],
    [236, 90, 150],
    [240, 238, 230],
];
