//! Hand tools. Each function returns a [`Kit`] with the thing lying on `y = 0`, at its real size in
//! centimetres.

use super::Kit;
use super::shapes::{arc, cylinder, plate, sweep, turned};
use crate::mesh::rounded_box;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lays something that was built upright along `+Y` down along `+X`, resting at `height`.
pub(super) fn lying(height: f32) -> Transform {
    Transform::from_xyz(0.0, height, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2))
}

pub(super) fn plastic(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::ColorPlastic, color)
}

pub(super) fn steel() -> Surface {
    SurfaceKind::BrushedSteel.into()
}

/// A screwdriver with a fluted plastic handle, lying along `+X`, tip forward.
pub fn screwdriver(color: [u8; 3], length: f32, thick: f32) -> Kit {
    let mut kit = Kit::default();
    let grip = length * 0.42;
    let r = thick;
    let handle = turned(
        &[
            (0.0, 0.0),
            (r * 0.55, 0.0),
            (r * 0.86, r * 0.16),
            (r, r * 0.5),
            (r, grip * 0.55),
            (r * 0.72, grip * 0.72),
            (r * 0.70, grip * 0.80),
            (r * 0.86, grip * 0.92),
            (r * 0.80, grip),
            (0.0, grip),
        ],
        28,
    );
    // The flutes stand out a little, the screwdriver lies on them.
    let at = lying(r * 1.1);
    kit.add(&handle, plastic(color), at);
    for i in 0..6 {
        let turn = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
        let flute = rounded_box(Vec3::new(r * 0.13, grip * 0.24, r * 0.2), r * 0.1, 2);
        kit.add(
            &flute,
            plastic([28, 28, 32]),
            at * Transform::from_translation(turn * Vec3::new(r * 0.97, grip * 0.33, 0.0))
                .with_rotation(turn),
        );
    }
    let shaft = turned(
        &[
            (0.0, grip - 0.1),
            (r * 0.42, grip - 0.1),
            (r * 0.42, grip + 0.5),
            (r * 0.30, grip + 0.6),
            (r * 0.30, length - r * 1.2),
            (0.0, length - r * 1.2),
        ],
        16,
    );
    kit.add(&shaft, steel(), at);
    let tip = plate(
        &[
            Vec2::new(-r * 0.30, 0.0),
            Vec2::new(r * 0.30, 0.0),
            Vec2::new(r * 0.36, r * 0.7),
            Vec2::new(r * 0.26, r * 1.4),
            Vec2::new(-r * 0.26, r * 1.4),
            Vec2::new(-r * 0.36, r * 0.7),
        ],
        r * 0.12,
        r * 0.02,
    );
    kit.add(
        &tip,
        steel(),
        Transform::from_xyz(length - r * 1.35, r * 1.04, 0.0)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2)),
    );
    kit
}

/// A thin brush for models, lying along `+X`, hairs forward, wet with `paint`.
pub fn brush(handle: [u8; 3], paint: [u8; 3], length: f32) -> Kit {
    let mut kit = Kit::default();
    let r = 0.32;
    let at = lying(r);
    let wood = turned(
        &[
            (0.0, 0.0),
            (0.1, 0.02),
            (0.16, 0.3),
            (0.26, length * 0.38),
            (r, length * 0.58),
            (0.22, length * 0.76),
            (0.0, length * 0.76),
        ],
        14,
    );
    kit.add(&wood, Surface::tinted(SurfaceKind::PencilPaint, handle), at);
    let ferrule = turned(
        &[
            (0.0, length * 0.74),
            (0.235, length * 0.74),
            (0.245, length * 0.78),
            (0.235, length * 0.80),
            (0.17, length * 0.90),
            (0.0, length * 0.90),
        ],
        14,
    );
    kit.add(&ferrule, Surface::from(SurfaceKind::Brass), at);
    let hairs = turned(
        &[
            (0.0, length * 0.895),
            (0.15, length * 0.895),
            (0.21, length * 0.935),
            (0.14, length * 0.975),
            (0.0, length),
        ],
        12,
    );
    kit.add(&hairs, plastic(paint), at);
    kit
}

/// A sharpened pencil, lying along `+X`.
pub fn pencil(color: [u8; 3], length: f32) -> Kit {
    let mut kit = Kit::default();
    let r = 0.36;
    let at = lying(r * 0.87);
    let six = |profile: &[(f32, f32)]| turned(profile, 6);
    kit.add(
        &six(&[(0.0, 0.0), (r, 0.0), (r, length - 2.2), (0.0, length - 2.2)]),
        Surface::tinted(SurfaceKind::PencilPaint, color),
        at,
    );
    kit.add(
        &turned(&[(r * 0.94, length - 2.25), (0.11, length - 0.45)], 16),
        Surface::from(SurfaceKind::PineRaw),
        at,
    );
    kit.add(
        &turned(
            &[(0.11, length - 0.46), (0.03, length - 0.02), (0.0, length)],
            12,
        ),
        Surface::from(SurfaceKind::Graphite),
        at,
    );
    kit
}

/// Tweezers, lying on their side, tips towards `+X`.
pub fn tweezers() -> Kit {
    let mut kit = Kit::default();
    for side in [-1.0f32, 1.0] {
        let path: Vec<Vec3> = [
            (0.0, 0.0),
            (1.2, 0.34),
            (4.5, 0.62),
            (8.0, 0.34),
            (10.6, 0.10),
        ]
        .iter()
        .map(|(x, z)| Vec3::new(*x, 0.0, z * side))
        .collect();
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let long = a.distance(b);
            let wide = 0.42 - a.x * 0.03;
            let arm = rounded_box(Vec3::new(long / 2.0 + 0.03, wide / 2.0, 0.05), 0.03, 1);
            let turn = -(b.z - a.z).atan2(b.x - a.x);
            kit.add(
                &arm,
                steel(),
                Transform::from_translation((a + b) / 2.0 + Vec3::Y * 0.22)
                    .with_rotation(Quat::from_rotation_y(turn)),
            );
        }
    }
    kit
}

/// A hobby knife with a knurled grip, lying along `+X`.
pub fn hobby_knife() -> Kit {
    let mut kit = Kit::default();
    let r = 0.38;
    let at = lying(r);
    kit.add(
        &turned(
            &[
                (0.0, 0.0),
                (r * 0.8, 0.0),
                (r, 0.15),
                (r, 7.6),
                (r * 0.8, 7.8),
                (0.0, 7.8),
            ],
            24,
        ),
        Surface::tinted(SurfaceKind::EnamelMetal, [40, 110, 200]),
        at,
    );
    // Knurling: rings are enough at this size.
    let mut rings = vec![(0.0, 7.8), (r * 0.86, 7.8)];
    for i in 0..11 {
        let y = 7.9 + i as f32 * 0.16;
        rings.push((r * 1.02, y + 0.03));
        rings.push((r * 1.02, y + 0.08));
        rings.push((r * 0.88, y + 0.13));
    }
    rings.extend([(r * 0.62, 9.9), (0.0, 9.9)]);
    kit.add(&turned(&rings, 24), steel(), at);
    let blade = plate(
        &[
            Vec2::new(0.0, -0.3),
            Vec2::new(1.3, -0.3),
            Vec2::new(3.2, 0.30),
            Vec2::new(1.2, 0.32),
            Vec2::new(0.0, 0.3),
        ],
        0.05,
        0.012,
    );
    kit.add(
        &blade,
        Surface::from(SurfaceKind::Chrome),
        Transform::from_xyz(9.6, r - 0.02, 0.0),
    );
    kit
}

/// A steel ruler with a raised scale, lying along `+X`, `length` centimetres of scale.
pub fn steel_ruler(length: u32) -> Kit {
    let mut kit = Kit::default();
    let long = length as f32 + 1.2;
    let body = rounded_box(Vec3::new(long / 2.0, 0.05, 1.3), 0.03, 1);
    kit.add(&body, steel(), Transform::from_xyz(long / 2.0, 0.05, 0.0));
    let ink = Surface::from(SurfaceKind::BlackPlastic);
    for i in 0..=length * 2 {
        let tall = if i % 10 == 0 {
            0.8
        } else if i % 2 == 0 {
            0.55
        } else {
            0.32
        };
        let tick = rounded_box(Vec3::new(0.022, 0.004, tall / 2.0), 0.0, 1);
        kit.add(
            &tick,
            ink,
            Transform::from_xyz(0.6 + i as f32 * 0.5, 0.103, 1.25 - tall / 2.0),
        );
    }
    for i in 1..=length / 5 {
        let digits = super::shapes::lettering(&(i * 5).to_string(), 0.5, 0.08, 0.008);
        kit.add(
            &digits,
            ink,
            Transform::from_xyz(0.6 + i as f32 * 5.0 - 0.3, 0.1, 0.1),
        );
    }
    kit
}

/// Combination pliers, lying flat, jaws towards `+X`.
pub fn pliers(color: [u8; 3]) -> Kit {
    let mut kit = Kit::default();
    let jaw = |side: f32| {
        let points = [
            (0.4, 0.06),
            (4.4, 0.06),
            (4.5, 0.45),
            (3.0, 0.8),
            (0.9, 1.05),
            (-0.4, 0.9),
            (-1.1, 0.3),
            (-0.9, -0.6),
            (-0.2, -0.5),
        ];
        let outline: Vec<Vec2> = points
            .iter()
            .map(|(x, y)| Vec2::new(*x, y * side))
            .collect();
        plate(&outline, 0.75, 0.08)
    };
    for side in [-1.0, 1.0] {
        kit.add(
            &jaw(side),
            Surface::from(SurfaceKind::Gunmetal),
            Transform::from_xyz(0.0, 0.12 + side * 0.02, 0.0),
        );
        let path: Vec<Vec3> = [
            (-0.7, 0.5),
            (-2.4, 1.35),
            (-5.0, 1.9),
            (-8.0, 2.05),
            (-11.0, 1.7),
        ]
        .iter()
        .map(|(x, z)| Vec3::new(*x, 0.55, z * side))
        .collect();
        kit.add(
            &sweep(&path, |i| 0.52 - i as f32 * 0.02, 14),
            plastic(color),
            Transform::IDENTITY,
        );
    }
    kit.add(
        &cylinder(0.5, 1.0, 0.1, 24),
        steel(),
        Transform::from_xyz(0.1, 0.05, 0.0),
    );
    kit
}

/// An open-ended spanner, lying along `+X`.
pub fn spanner(length: f32) -> Kit {
    let mut kit = Kit::default();
    let s = length / 14.0;
    let mut outline: Vec<Vec2> = Vec::new();
    // Head at the right end with a hexagonal bite, then the ring head at the left, as one outline.
    let head = Vec2::new(length - 1.4 * s, 0.0);
    outline.extend(arc(head, 1.4 * s, -PI * 0.80, -PI * 0.20, 10));
    outline.push(head + Vec2::new(0.35 * s, -0.55 * s));
    outline.push(head + Vec2::new(-0.35 * s, -0.55 * s));
    outline.push(head + Vec2::new(-0.35 * s, 0.55 * s));
    outline.push(head + Vec2::new(0.35 * s, 0.55 * s));
    outline.extend(arc(head, 1.4 * s, PI * 0.20, PI * 0.80, 10));
    outline.extend(arc(
        Vec2::new(1.1 * s, 0.0),
        1.1 * s,
        PI * 0.18,
        PI * 1.82,
        20,
    ));
    kit.add(
        &plate(&outline, 0.5 * s, 0.08 * s),
        Surface::from(SurfaceKind::Chrome),
        Transform::IDENTITY,
    );
    kit
}

/// A small hammer lying flat, head at `+X`.
pub fn hammer() -> Kit {
    let mut kit = Kit::default();
    let handle = turned(
        &[
            (0.0, 0.0),
            (0.7, 0.0),
            (0.85, 0.4),
            (0.8, 6.0),
            (0.55, 12.0),
            (0.6, 20.0),
            (0.0, 20.0),
        ],
        20,
    );
    kit.add(
        &handle,
        Surface::tinted(SurfaceKind::OakVarnish, [250, 220, 180]),
        lying(0.85),
    );
    let head = turned(
        &[
            (0.0, -3.4),
            (0.9, -3.4),
            (1.05, -3.2),
            (1.05, -1.6),
            (0.75, -1.2),
            (0.95, 0.8),
            (0.35, 3.2),
            (0.0, 3.2),
        ],
        24,
    );
    kit.add(
        &head,
        Surface::from(SurfaceKind::Gunmetal),
        Transform::from_xyz(19.0, 1.0, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
    );
    kit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::goods::*;
    use crate::garage::shapes::assert_outward;

    #[test]
    fn every_tool_is_closed_and_the_right_way_round() {
        let red = PAINTS[0];
        let kits = [
            ("screwdriver", screwdriver(red, 16.0, 1.1)),
            ("brush", brush(red, red, 17.0)),
            ("pencil", pencil(red, 17.0)),
            ("tweezers", tweezers()),
            ("knife", hobby_knife()),
            ("ruler", steel_ruler(30)),
            ("pliers", pliers(red)),
            ("spanner", spanner(14.0)),
            ("hammer", hammer()),
            ("jar", paint_jar(red, false)),
            ("open jar", paint_jar(red, true)),
            ("can", spray_can(red)),
            ("tape", tape(red, 4.5, 2.4)),
            ("pot", pot(plastic(red), 4.0, 9.0)),
            ("screw", screw(1.6)),
            ("nut", nut(0.8)),
            ("toolbox", toolbox(red, Vec3::new(30.0, 13.0, 15.0))),
            ("organiser", organiser(4, 5, &PAINTS)),
            (
                "lamp",
                desk_lamp(red, Vec3::new(18.0, 26.0, 6.0), Vec3::new(34.0, 0.0, 12.0)),
            ),
        ];
        for (name, kit) in kits {
            for part in kit.into_piece("tool").parts {
                let what = format!("{name} {}", part.surface.kind.name());
                assert_outward(&what, &part.mesh);
                let (low, _) = part.mesh.bounds().unwrap();
                assert!(low.y > -0.06, "{what} reaches below the bench: {low}");
            }
        }
    }
}
