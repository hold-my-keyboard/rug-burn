//! The three power cores, big enough to look at: they stand on the pad beside the turntable.

use super::Kit;
use super::shapes::{block, cylinder, rod, sweep, turned};
use crate::mesh::rounded_box;
use crate::piece::Piece;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::loadout::PowerCore;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Top of the pad the chosen core stands on, in bench space.
pub const CORE_PAD: Vec3 = Vec3::new(14.6, 0.7, 8.4);

fn steel() -> Surface {
    SurfaceKind::BrushedSteel.into()
}

fn enamel(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::EnamelMetal, color)
}

/// A core standing on `y = 0`, about 3 cm tall.
pub fn core(core: PowerCore) -> Piece {
    let mut kit = Kit::default();
    match core {
        PowerCore::HighRevBrushless => brushless(&mut kit),
        PowerCore::TwinMotorTorque => twin(&mut kit),
        PowerCore::NitroCapacitor => nitro(&mut kit),
    }
    kit.into_piece("Core")
}

/// A lead of bent wire from `from`, falling to the pad and curling outwards.
fn lead(kit: &mut Kit, color: [u8; 3], from: Vec3, out: Vec3) {
    let path: Vec<Vec3> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            let drop = from.y * (1.0 - t).powi(3) + 0.13 * (1.0 - (1.0 - t).powi(3));
            let sway = (t * 5.0).sin() * 0.22;
            let flat = out * t + out.cross(Vec3::Y).normalize_or_zero() * sway;
            Vec3::new(from.x + flat.x, drop, from.z + flat.z)
        })
        .collect();
    kit.add(
        &sweep(&path, |_| 0.12, 10),
        Surface::tinted(SurfaceKind::ColorPlastic, color),
        Transform::IDENTITY,
    );
    let end = path[path.len() - 1];
    let direction = (end - path[path.len() - 2]).normalize_or(Vec3::X);
    kit.add(
        &rod(end, end + direction * 0.5, 0.15, 12),
        Surface::from(SurfaceKind::Brass),
        Transform::IDENTITY,
    );
}

/// An outrunner: a slotted bell over copper windings, three leads.
fn brushless(kit: &mut Kit) {
    let base = turned(
        &[
            (0.0, 0.0),
            (1.35, 0.0),
            (1.45, 0.1),
            (1.45, 0.38),
            (1.2, 0.5),
            (0.0, 0.5),
        ],
        48,
    );
    kit.add(
        &base,
        Surface::from(SurfaceKind::Gunmetal),
        Transform::IDENTITY,
    );
    for i in 0..4 {
        let at = Quat::from_rotation_y((i as f32 + 0.5) * TAU / 4.0) * Vec3::X * 1.75;
        kit.add(
            &block(Vec3::new(0.9, 0.24, 0.55), 0.08),
            Surface::from(SurfaceKind::Gunmetal),
            Transform::from_translation(at * 0.9)
                .with_rotation(Quat::from_rotation_y((i as f32 + 0.5) * TAU / 4.0)),
        );
        kit.add(
            &cylinder(0.17, 0.36, 0.04, 14),
            steel(),
            Transform::from_translation(at),
        );
    }
    // Twelve wound teeth.
    let tooth = rounded_box(Vec3::new(0.36, 0.72, 0.21), 0.16, 3);
    for i in 0..12 {
        let turn = Quat::from_rotation_y(i as f32 / 12.0 * TAU);
        kit.add(
            &tooth,
            Surface::from(SurfaceKind::Copper),
            Transform::from_translation(turn * Vec3::new(0.92, 1.3, 0.0)).with_rotation(turn),
        );
    }
    // The bell: a ring low and high, bars between them, spokes on top.
    let orange = enamel([255, 122, 26]);
    for (low, high) in [(0.62, 1.0), (1.75, 2.15)] {
        kit.add(
            &turned(
                &[
                    (1.36, low),
                    (1.52, low),
                    (1.56, low + 0.05),
                    (1.56, high - 0.05),
                    (1.52, high),
                    (1.36, high),
                    (1.36, low),
                ],
                64,
            ),
            orange,
            Transform::IDENTITY,
        );
    }
    let bar = rounded_box(Vec3::new(0.08, 0.42, 0.11), 0.05, 2);
    for i in 0..14 {
        let turn = Quat::from_rotation_y(i as f32 / 14.0 * TAU);
        kit.add(
            &bar,
            Surface::from(SurfaceKind::Chrome),
            Transform::from_translation(turn * Vec3::new(1.46, 1.38, 0.0)).with_rotation(turn),
        );
    }
    let spoke = rounded_box(Vec3::new(0.5, 0.09, 0.16), 0.07, 2);
    for i in 0..7 {
        let turn = Quat::from_rotation_y(i as f32 / 7.0 * TAU);
        kit.add(
            &spoke,
            orange,
            Transform::from_translation(turn * Vec3::new(0.95, 2.14, 0.0)).with_rotation(turn),
        );
    }
    kit.add(
        &turned(
            &[
                (0.0, 2.0),
                (0.55, 2.0),
                (0.55, 2.3),
                (0.42, 2.42),
                (0.24, 2.46),
                (0.24, 3.3),
                (0.18, 3.36),
                (0.0, 3.36),
            ],
            28,
        ),
        steel(),
        Transform::IDENTITY,
    );
    for (color, angle) in [
        ([210, 36, 30], 0.18f32),
        ([240, 238, 230], 0.0),
        ([34, 34, 40], -0.18),
    ] {
        let out = Vec3::new(angle.sin() * 1.6, 0.0, angle.cos() * 1.6);
        lead(kit, color, Vec3::new(angle * 1.3, 0.3, 1.35), out);
    }
}

/// Two can motors in a black frame, geared together in brass.
fn twin(kit: &mut Kit) {
    let frame = Surface::from(SurfaceKind::BlackPlastic);
    kit.add(
        &block(Vec3::new(4.6, 0.4, 2.6), 0.12),
        frame,
        Transform::IDENTITY,
    );
    let across = Quat::from_rotation_x(FRAC_PI_2);
    for side in [-1.0, 1.0] {
        let middle = Vec3::new(side * 1.08, 1.45, -1.3);
        let at = Transform::from_translation(middle).with_rotation(across);
        kit.add(
            &turned(
                &[
                    (0.0, 0.0),
                    (0.4, 0.0),
                    (0.42, 0.08),
                    (0.9, 0.12),
                    (0.98, 0.24),
                    (0.98, 2.2),
                    (0.9, 2.32),
                    (0.0, 2.32),
                ],
                40,
            ),
            Surface::from(SurfaceKind::Chrome),
            at,
        );
        kit.add(
            &turned(
                &[(0.985, 0.7), (1.02, 0.72), (1.02, 1.75), (0.985, 1.77)],
                40,
            ),
            enamel([28, 74, 170]),
            at,
        );
        // Saddle round the lower half.
        for z in [-0.95, 0.55] {
            kit.add(
                &block(Vec3::new(2.1, 0.95, 0.34), 0.1),
                frame,
                Transform::from_xyz(side * 1.08, 0.3, z),
            );
            for x in [-0.98, 0.98] {
                kit.add(
                    &cylinder(0.12, 0.16, 0.03, 12),
                    steel(),
                    Transform::from_xyz(side * 1.08 + x, 1.25, z),
                );
            }
        }
        gear(
            kit,
            Vec3::new(side * 1.08, 1.45, 1.12),
            0.52,
            14,
            side * 0.1,
        );
        for (color, x) in [([210, 36, 30], -0.35), ([34, 34, 40], 0.35)] {
            let from = Vec3::new(side * 1.08 + x, 1.6, -1.28);
            lead(kit, color, from, Vec3::new(x * 1.5, 0.0, -1.4));
        }
    }
    gear(kit, Vec3::new(0.0, 1.45, 1.12), 0.56, 15, 0.0);
    gear(kit, Vec3::new(0.0, 2.62, 1.12), 0.62, 17, 0.12);
    kit.add(
        &rod(
            Vec3::new(0.0, 2.62, -0.9),
            Vec3::new(0.0, 2.62, 1.7),
            0.16,
            16,
        ),
        steel(),
        Transform::IDENTITY,
    );
    kit.add(
        &block(Vec3::new(0.5, 2.3, 0.4), 0.12),
        frame,
        Transform::from_xyz(0.0, 0.3, 0.55),
    );
    kit.add(
        &block(Vec3::new(0.5, 2.3, 0.4), 0.12),
        frame,
        Transform::from_xyz(0.0, 0.3, -0.6),
    );
}

/// A brass gear with its axis along Z.
fn gear(kit: &mut Kit, middle: Vec3, radius: f32, teeth: usize, phase: f32) {
    let brass = Surface::from(SurfaceKind::Brass);
    let at = Transform::from_translation(middle).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    kit.add(&cylinder(radius, 0.4, 0.05, 40), brass, at);
    kit.add(
        &cylinder(radius * 0.4, 0.5, 0.04, 20),
        Surface::from(SurfaceKind::Gunmetal),
        at,
    );
    let tooth = rounded_box(Vec3::new(0.09, 0.19, 0.065), 0.03, 1);
    for i in 0..teeth {
        let turn = Quat::from_rotation_y(phase + i as f32 / teeth as f32 * TAU);
        kit.add(
            &tooth,
            brass,
            at * Transform::from_translation(turn * Vec3::new(radius + 0.06, 0.2, 0.0))
                .with_rotation(turn),
        );
    }
}

/// A fat blue capacitor strapped to a bottle of something that glows.
fn nitro(kit: &mut Kit) {
    let blue = enamel([24, 60, 150]);
    let can = Transform::from_xyz(-0.72, 0.0, 0.0);
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (1.0, 0.0),
                (1.06, 0.08),
                (1.06, 0.3),
                (0.98, 0.4),
                (1.06, 0.5),
                (1.06, 2.75),
                (0.98, 2.86),
            ],
            44,
        ),
        blue,
        can,
    );
    kit.add(
        &turned(&[(0.99, 2.84), (0.9, 2.9), (0.0, 2.9)], 44),
        Surface::from(SurfaceKind::Chrome),
        can,
    );
    // The scored cross on top that lets a real one burst gently.
    for turn in [0.4f32, 0.4 + FRAC_PI_2] {
        kit.add(
            &rounded_box(Vec3::new(0.6, 0.01, 0.03), 0.0, 1),
            Surface::from(SurfaceKind::BlackPlastic),
            can * Transform::from_xyz(0.0, 2.905, 0.0).with_rotation(Quat::from_rotation_y(turn)),
        );
    }
    // The pale stripe down the side.
    kit.add(
        &rounded_box(Vec3::new(0.03, 1.1, 0.26), 0.02, 1),
        Surface::tinted(SurfaceKind::ColorPlastic, [214, 224, 236]),
        can * Transform::from_rotation(Quat::from_rotation_y(-1.9))
            * Transform::from_xyz(1.05, 1.62, 0.0),
    );
    let bottle = Transform::from_xyz(1.12, 0.0, 0.1);
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (0.62, 0.0),
                (0.72, 0.1),
                (0.72, 0.62),
                (0.70, 0.64),
            ],
            36,
        ),
        enamel([236, 236, 232]),
        bottle,
    );
    kit.add(
        &turned(&[(0.66, 0.62), (0.69, 0.66), (0.69, 1.5), (0.66, 1.54)], 36),
        Surface::from(SurfaceKind::EnergyGlow),
        bottle,
    );
    kit.add(
        &turned(
            &[
                (0.70, 1.52),
                (0.72, 1.54),
                (0.72, 1.95),
                (0.62, 2.25),
                (0.34, 2.48),
                (0.24, 2.6),
                (0.24, 2.8),
                (0.0, 2.8),
            ],
            36,
        ),
        enamel([236, 236, 232]),
        bottle,
    );
    // Four bars protect the glowing window.
    for i in 0..4 {
        let turn = Quat::from_rotation_y(0.5 + i as f32 / 4.0 * TAU);
        kit.add(
            &rounded_box(Vec3::new(0.05, 0.52, 0.09), 0.04, 1),
            steel(),
            bottle
                * Transform::from_translation(turn * Vec3::new(0.72, 1.08, 0.0))
                    .with_rotation(turn),
        );
    }
    // Valve and hose to the capacitor.
    let brass = Surface::from(SurfaceKind::Brass);
    kit.add(
        &cylinder(0.3, 0.42, 0.05, 6),
        brass,
        bottle * Transform::from_xyz(0.0, 2.76, 0.0),
    );
    kit.add(
        &cylinder(0.42, 0.14, 0.05, 20),
        enamel([210, 36, 30]),
        bottle * Transform::from_xyz(0.0, 3.2, 0.0),
    );
    let hose: Vec<Vec3> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Vec3::new(
                0.95 - t * 1.5,
                2.98 + (t * std::f32::consts::PI).sin() * 0.55 - t * 0.1,
                0.1 - t * 0.1,
            )
        })
        .collect();
    kit.add(
        &sweep(&hose, |_| 0.11, 12),
        Surface::from(SurfaceKind::SneakerRubber),
        Transform::IDENTITY,
    );
    for y in [0.32, 2.05] {
        kit.add(
            &strap(y),
            Surface::from(SurfaceKind::BlackPlastic),
            Transform::IDENTITY,
        );
    }
}

/// A flat band round both the capacitor and the bottle.
fn strap(y: f32) -> crate::mesh::MeshData {
    let (a, ra) = (Vec2::new(-0.72, 0.0), 1.1);
    let (b, rb) = (Vec2::new(1.12, 0.1), 0.76);
    let mut path = Vec::new();
    for i in 0..=14 {
        let angle = FRAC_PI_2 - 0.18 + i as f32 / 14.0 * (std::f32::consts::PI + 0.36);
        path.push(a + Vec2::from_angle(angle) * ra);
    }
    for i in 0..=14 {
        let angle = -FRAC_PI_2 + 0.18 + i as f32 / 14.0 * (std::f32::consts::PI - 0.36);
        path.push(b + Vec2::from_angle(angle) * rb);
    }
    path.push(path[0]);
    let path: Vec<Vec3> = path.iter().map(|p| Vec3::new(p.x, y, p.y)).collect();
    sweep(&path, |_| 0.09, 8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::shapes::assert_outward;

    #[test]
    fn cores_stand_on_the_pad_and_are_closed() {
        for kind in PowerCore::ALL {
            let piece = core(kind);
            let mut low = Vec3::MAX;
            let mut high = Vec3::MIN;
            for part in &piece.parts {
                assert_outward(
                    &format!("{kind:?} {}", part.surface.kind.name()),
                    &part.mesh,
                );
                let (a, b) = part.mesh.bounds().unwrap();
                low = low.min(a);
                high = high.max(b);
            }
            assert!(low.y.abs() < 0.05, "{kind:?} {low}");
            assert!((2.5..4.0).contains(&high.y), "{kind:?} {high}");
            assert!((high - low).max_element() < 6.5, "{kind:?}");
        }
    }
}
