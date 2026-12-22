//! The booster pad: rollers in the floor, soft wheels in the rails, glowing arrows between them and a
//! motor box on either side.

use super::route::{Feature, FeatureKind, Run};
use super::section::Bend;
use super::{BoosterPad, Style};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::shapes::{cylinder, plate};
use crate::toys::geom::{Profile, sweep_ring};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Distances of the rollers and of the arrows from the middle of the pad.
const ROLLERS: [f32; 3] = [-4.3, 0.0, 4.3];
const ARROWS: [f32; 4] = [-6.1, -2.15, 2.15, 6.1];
const ROLLER_RADIUS: f32 = 0.6;
/// How much of a roller looks out of the road. Low enough that no wheel notices.
const ROLLER_RISE: f32 = 0.13;
/// Size of a motor box and its distance from the edge of the lane.
const BOX_HALF: Vec3 = Vec3::new(1.45, 1.36, 4.6);
const BOX_OFFSET: f32 = 2.15;
const BOX_LIFT: f32 = 0.64;
const WHEEL_RADIUS: f32 = 1.05;

/// Whether distance `s` is on a booster pad.
pub fn covers(run: &Run, s: f32) -> bool {
    run.features
        .iter()
        .any(|f| matches!(f.kind, FeatureKind::Booster { .. }) && s > f.s0 && s < f.s1)
}

/// The volume that does the pushing.
pub fn pad(run: &Run, feature: &Feature, speed: f32) -> BoosterPad {
    let at = run.at((feature.s0 + feature.s1) / 2.0);
    let half = Vec3::new(at.width / 2.0, 3.5, (feature.s1 - feature.s0) / 2.0);
    let mut transform = at.transform();
    transform.translation += at.up * (half.y - 0.5);
    BoosterPad {
        transform,
        half,
        speed,
    }
}

/// The motor boxes as obstacles.
pub fn add_solids(piece: &mut Piece, run: &Run, feature: &Feature) {
    let at = run.at((feature.s0 + feature.s1) / 2.0);
    for side in [1.0, -1.0] {
        let x = (at.width / 2.0 + BOX_OFFSET) * side;
        let mut transform = at.transform();
        transform.translation = at.point(Vec3::new(x, BOX_LIFT, 0.0));
        piece.solids.push(Solid {
            shape: SolidShape::Box { half: BOX_HALF },
            transform,
            ground: GroundSurface::HardPlastic,
        });
    }
}

pub fn add_visuals(piece: &mut Piece, run: &Run, feature: &Feature, style: &Style) {
    let s = (feature.s0 + feature.s1) / 2.0;
    let at = run.at(s);
    let half = at.width / 2.0;
    let bend = Bend::new(run, at.pos);
    let place = Transform::from_translation(at.pos);

    let mut glow = MeshData::default();
    for z in ARROWS {
        let arrow = arrow(half * 0.62).transformed(Transform::from_xyz(0.0, 0.0, z));
        glow.append(&arrow, Transform::IDENTITY);
    }
    let mut body = MeshData::default();
    let mut dark = MeshData::default();
    let mut accent = MeshData::default();
    for side in [1.0, -1.0] {
        let x = (half + BOX_OFFSET) * side;
        let middle = Transform::from_xyz(x, BOX_LIFT, 0.0);
        motor_box(side, middle, &mut body, &mut dark, &mut accent, &mut glow);
        // A slot frame where the soft wheel reaches through the rail.
        let frame = rounded_box(Vec3::new(0.10, 0.62, 1.05), 0.08, 2);
        let slot = Vec3::new((half + 0.02) * side, 0.80, 0.0);
        dark.append(&frame, Transform::from_translation(slot));
    }
    for z in ROLLERS {
        // The rims of the slots the rollers sit in.
        for dz in [-0.62, 0.62] {
            let rim = rounded_box(Vec3::new(half - 0.95, 0.06, 0.13), 0.045, 1);
            dark.append(&rim, Transform::from_xyz(0.0, 0.0, z + dz));
        }
    }
    for (name, mesh, surface) in [
        ("booster_box", body, style.machine),
        ("booster_trim", dark, SurfaceKind::BlackPlastic.into()),
        ("booster_switch", accent, style.pin),
        ("booster_glow", glow, style.glow),
    ] {
        piece.add_part(name, bend.attach(&mesh, s), surface, place);
    }

    // Moving parts turn around their own `X` or `Y` axis; turning forward pushes cars forward.
    let turned = at.transform().rotation;
    let roller = roller(half - 1.25);
    for z in ROLLERS {
        let transform = Transform {
            translation: at.point(Vec3::new(0.0, ROLLER_RISE - ROLLER_RADIUS, z)),
            rotation: turned * Quat::from_rotation_y(PI),
            ..default()
        };
        piece.add_part("Spin_X_roller", roller.clone(), rubber(), transform);
    }
    let wheel = soft_wheel();
    for side in [1.0, -1.0] {
        let flip = if side > 0.0 { 0.0 } else { PI };
        let transform = Transform {
            translation: at.point(Vec3::new((half + 0.64) * side, 0.80, 0.0)),
            rotation: turned * Quat::from_rotation_z(flip),
            ..default()
        };
        piece.add_part("Spin_Y_wheel", wheel.clone(), rubber(), transform);
    }
}

fn rubber() -> Surface {
    Surface::new(SurfaceKind::TireRubber)
}

/// A chevron lying in the road, pointing forward (`+Z` in road space).
fn arrow(reach: f32) -> MeshData {
    let (tip, bar) = (0.95, 0.72);
    let v = |x: f32, z: f32| Vec2::new(x, -z);
    let outline = [
        v(0.0, tip),
        v(-reach, tip - reach * 0.55),
        v(-reach, tip - reach * 0.55 - bar),
        v(0.0, tip - bar),
        v(reach, tip - reach * 0.55 - bar),
        v(reach, tip - reach * 0.55),
    ];
    plate(&outline, &[], 0.09, 0.03).transformed(Transform::from_xyz(0.0, -0.045, reach * 0.2))
}

/// A rubber roller along `X` with ridges, so one can see it turn.
fn roller(half_length: f32) -> MeshData {
    let ring: Vec<Vec2> = (0..18)
        .flat_map(|i| {
            let a = |k: f32| (i as f32 + k) / 18.0 * TAU;
            [(0.0, 0.93), (0.18, 1.0), (0.58, 1.0), (0.76, 0.93)]
                .map(|(k, r)| Vec2::from_angle(a(k)) * r * ROLLER_RADIUS)
        })
        .collect();
    let rows = [-half_length, half_length];
    sweep_ring(&Profile::ring(&ring), &rows)
        .transformed(Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)))
}

/// A soft wheel on an upright axle, centred on the origin.
fn soft_wheel() -> MeshData {
    let ring: Vec<Vec2> = (0..24)
        .flat_map(|i| {
            let a = |k: f32| (i as f32 + k) / 24.0 * TAU;
            [(0.0, 0.965), (0.2, 1.0), (0.6, 1.0), (0.8, 0.965)]
                .map(|(k, r)| Vec2::from_angle(a(k)) * r * WHEEL_RADIUS)
        })
        .collect();
    let mut out = sweep_ring(&Profile::ring(&ring), &[-0.42, 0.42])
        .transformed(Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    let hub = cylinder(0.38, 1.0, 0.08, 20);
    out.append(&hub, Transform::from_xyz(0.0, -0.5, 0.0));
    out
}

/// Housing with battery door, vents, switch, screws and a light strip towards the road.
fn motor_box(
    side: f32,
    at: Transform,
    body: &mut MeshData,
    dark: &mut MeshData,
    accent: &mut MeshData,
    glow: &mut MeshData,
) {
    let h = BOX_HALF;
    body.append(&rounded_box(h, 0.34, 4), at);
    let top = |x: f32, z: f32| at * Transform::from_xyz(x * side, h.y, z);
    // A step around the foot, so the box looks moulded and not cut.
    let foot = rounded_box(Vec3::new(h.x + 0.10, 0.16, h.z + 0.10), 0.07, 2);
    body.append(&foot, at * Transform::from_xyz(0.0, -h.y + 0.20, 0.0));

    // Battery door: a raised lid with grip lines and a screw.
    body.append(
        &rounded_box(Vec3::new(0.92, 0.07, 1.55), 0.05, 2),
        top(0.18, -2.3),
    );
    for i in 0..4 {
        let line = rounded_box(Vec3::new(0.42, 0.05, 0.06), 0.03, 1);
        body.append(
            &line,
            top(0.18, -3.3 + i as f32 * 0.24) * Transform::from_xyz(0.0, 0.07, 0.0),
        );
    }
    dark.append(
        &screw(0.17),
        top(0.18, -1.15) * Transform::from_xyz(0.0, 0.06, 0.0),
    );
    // Vents.
    for i in 0..7 {
        let slat = rounded_box(Vec3::new(0.82, 0.05, 0.09), 0.035, 1);
        dark.append(&slat, top(0.18, 0.9 + i as f32 * 0.42));
    }
    // Slide switch in its recess.
    dark.append(
        &rounded_box(Vec3::new(0.30, 0.04, 0.62), 0.03, 1),
        top(0.18, 4.0 - 0.02) * Transform::from_xyz(0.0, 0.0, -0.05),
    );
    accent.append(
        &rounded_box(Vec3::new(0.20, 0.15, 0.22), 0.05, 2),
        top(0.18, 4.15) * Transform::from_xyz(0.0, 0.10, 0.0),
    );
    // Light strip on the edge towards the road.
    glow.append(
        &rounded_box(Vec3::new(0.07, 0.07, h.z - 0.75), 0.05, 2),
        at * Transform::from_xyz((-h.x + 0.16) * side, h.y - 0.10, 0.0),
    );
    // Four screws on the outside.
    for (y, z) in [(-0.75, -3.8), (-0.75, 3.8), (0.75, -3.8), (0.75, 3.8)] {
        let turn = Quat::from_rotation_z(-FRAC_PI_2 * side);
        let place = Transform::from_xyz((h.x - 0.02) * side, y, z).with_rotation(turn);
        dark.append(&screw(0.18), at * place);
    }
}

/// A countersunk screw head with a cross slot, standing on `y = 0`.
pub(super) fn screw(radius: f32) -> MeshData {
    let mut out = cylinder(radius, 0.07, 0.03, 18);
    for turn in [0.0, FRAC_PI_2] {
        let bar = rounded_box(Vec3::new(radius * 0.62, 0.02, radius * 0.13), 0.01, 1);
        let place =
            Transform::from_xyz(0.0, 0.07, 0.0).with_rotation(Quat::from_rotation_y(turn + 0.4));
        out.append(&bar, place);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::track::Walk;

    #[test]
    fn every_part_of_the_pad_is_closed_and_moving_parts_push_forward() {
        let route = Walk::new(Vec3::ZERO, 0.7)
            .straight(16.0)
            .booster(110.0)
            .finish();
        let run = &route.runs[0];
        let mut piece = Piece::default();
        add_visuals(&mut piece, run, &run.features[0], &Style::default());
        let forward = run.at(20.0).forward;
        for part in &piece.parts {
            let report = analyze(&part.mesh);
            assert_eq!(report.flipped, 0, "{} {report:?}", part.name);
            assert_eq!(report.open_edges, 0, "{} {report:?}", part.name);
            // The point nearest to a car must move forward when the part turns the positive way.
            let axis = match part.name {
                "Spin_X_roller" => part.transform.rotation * Vec3::X,
                "Spin_Y_wheel" => part.transform.rotation * Vec3::Y,
                _ => continue,
            };
            let car = run.at(run.features[0].s0 + 7.5).point(Vec3::Y * 0.8);
            let arm = (car - part.transform.translation).reject_from(axis);
            assert!(axis.cross(arm).dot(forward) > 0.0, "{}", part.name);
        }
        assert_eq!(
            piece
                .parts
                .iter()
                .filter(|p| p.name.starts_with("Spin"))
                .count(),
            5
        );
    }
}
