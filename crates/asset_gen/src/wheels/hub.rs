//! What is behind a rim: brake disc or drum, caliper, hub carrier and axle stub. The disc turns with
//! the wheel, the rest only steers.

use super::kit::{Profile, chamfer_box, cylinder, finish, pattern, rounded_rect_outline, slab};
use super::plate::arc;
use super::rim::{RimSpec, bolt};
use super::style::RimDesign;
use crate::mesh::MeshData;
use bevy::prelude::*;

/// The three kinds of metal behind a rim. Outer face towards `+X`.
pub struct HubMeshes {
    /// Brake disc or drum, turns with the wheel.
    pub brake: MeshData,
    /// Painted caliper or brake chamber.
    pub caliper: MeshData,
    /// Carrier, axle stub, joints.
    pub carrier: MeshData,
}

/// Gap between a brake and the back of the rim centre, as a share of the clear radius.
const GAP: f32 = 0.06;
/// Where the caliper sits: behind the axle, a little above the middle.
const CALIPER_ANGLE: f32 = 1.15;
/// Half the angle the caliper spans.
const CALIPER_SPAN: f32 = 0.52;

/// `reach` is how far the axle stub goes past the wheel centre towards the vehicle.
pub fn hub(rim: &RimSpec, reach: f32) -> HubMeshes {
    if rim.design == RimDesign::TruckHub {
        drum(rim, reach)
    } else {
        disc(rim, reach)
    }
}

fn disc(rim: &RimSpec, reach: f32) -> HubMeshes {
    let r = rim.inside();
    let back = rim.hub_face();
    let outer = r * 0.80;
    let thick = r * 0.07;
    // Outer face of the disc: far enough in for the caliper to clear the spokes.
    let x = rim.clear_back() - r * GAP - r * 0.07;
    let brake = Profile::new()
        .corner(0.0, x - thick)
        .corner(outer * 0.52, x - thick)
        .corner(outer * 0.52, x - thick * 0.9)
        .corner(outer, x - thick)
        .corner(outer, x - thick * 0.68)
        .corner(outer * 0.95, x - thick * 0.62)
        .corner(outer * 0.95, x - thick * 0.38)
        .corner(outer, x - thick * 0.32)
        .corner(outer, x)
        .corner(outer * 0.56, x)
        .to(outer * 0.53, x + thick * 0.2)
        .corner(outer * 0.46, back + 0.004)
        .corner(0.0, back + 0.004)
        .close()
        .revolve(48);

    let mut outline = arc(outer * 1.10, -CALIPER_SPAN, CALIPER_SPAN, 7);
    outline.extend(arc(
        outer * 0.62,
        CALIPER_SPAN * 0.92,
        -CALIPER_SPAN * 0.92,
        5,
    ));
    let mut caliper = finish(
        &slab(&outline, x - thick - r * 0.10, x + r * 0.065, r * 0.035, 2),
        35.0,
    );
    // Two round piston housings on the outer face, joined by a bridge.
    for z in [-0.26, 0.26] {
        let at = Vec2::from_angle(z) * outer * 0.86;
        let piston = Profile::new()
            .corner(0.0, 0.0)
            .corner(r * 0.105, 0.0)
            .to(r * 0.105, r * 0.045)
            .to(r * 0.085, r * 0.06)
            .corner(0.0, r * 0.06)
            .close()
            .revolve(14);
        let inner = Transform::from_xyz(x - thick - r * 0.09, at.x, at.y)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        caliper.append(&piston, inner);
    }
    let turn = Transform::from_rotation(Quat::from_rotation_x(CALIPER_ANGLE));
    let caliper = caliper.transformed(turn);

    HubMeshes {
        brake,
        caliper,
        carrier: carrier(r, x - thick - r * 0.02, reach),
    }
}

/// Upright with two ball joints, wheel bearing and a short shaft towards the vehicle.
fn carrier(r: f32, x: f32, reach: f32) -> MeshData {
    let mut raw = MeshData::default();
    let deep = r * 0.17;
    let upright = rounded_rect_outline(Vec2::new(r * 0.50, r * 0.17), r * 0.10, 3);
    raw.append(
        &slab(&upright, x - deep, x - r * 0.02, r * 0.03, 1),
        Transform::IDENTITY,
    );
    let mut out = finish(&raw, 35.0);
    let bearing = Profile::new()
        .corner(0.0, x - deep * 1.5)
        .corner(r * 0.24, x - deep * 1.5)
        .to(r * 0.27, x - deep * 1.35)
        .to(r * 0.27, x - deep * 0.3)
        .corner(r * 0.22, x)
        .corner(0.0, x)
        .close()
        .revolve(24);
    out.append(&bearing, Transform::IDENTITY);
    // Joints above and below, where wishbones end.
    for side in [1.0, -1.0] {
        let ball = Profile::new()
            .corner(0.0, -r * 0.085)
            .arc(0.0, 0.0, r * 0.085, -80.0, 80.0, 6)
            .corner(0.0, r * 0.085)
            .close()
            .revolve(12);
        let at = Transform::from_xyz(x - deep * 0.95, side * r * 0.47, 0.0);
        out.append(&ball, at);
    }
    // The shaft and its rubber boot with folds.
    let end = -reach;
    let from = x - deep * 1.4;
    if from > end + 0.02 {
        let mut boot = Profile::new().corner(0.0, end).corner(r * 0.10, end);
        let folds = 4;
        let top = from;
        let start = end + (top - end) * 0.25;
        for i in 0..=folds {
            let t = i as f32 / folds as f32;
            let at = start + (top - start) * t;
            let wide = r * (0.13 + 0.09 * t);
            boot = boot.to(wide * 0.82, at - (top - start) * 0.06);
            if i < folds {
                boot = boot.to(wide, at + (top - start) * 0.06);
            }
        }
        out.append(
            &boot.corner(0.0, top).close().revolve(18),
            Transform::IDENTITY,
        );
    }
    out
}

/// Truck axle end: a ribbed drum, and behind it the backing plate with the brake chamber.
fn drum(rim: &RimSpec, reach: f32) -> HubMeshes {
    let r = rim.inside();
    let back = rim.hub_face();
    let deep = r * 0.55;
    let x = back - r * 0.03;
    let brake = Profile::new()
        .corner(0.0, x - deep * 0.6)
        .corner(r * 0.62, x - deep * 0.6)
        .corner(r * 0.62, x - deep)
        .corner(r * 0.80, x - deep)
        .corner(r * 0.80, x - deep * 0.90)
        .corner(r * 0.74, x - deep * 0.86)
        .corner(r * 0.74, x - deep * 0.60)
        .corner(r * 0.78, x - deep * 0.56)
        .corner(r * 0.78, x - deep * 0.46)
        .corner(r * 0.74, x - deep * 0.42)
        .to(r * 0.73, x - deep * 0.12)
        .to(r * 0.68, x)
        .corner(r * 0.40, x)
        .corner(r * 0.40, back + 0.004)
        .corner(0.0, back + 0.004)
        .close()
        .revolve(48);
    let plate_x = x - deep * 0.97;
    let mut carrier = Profile::new()
        .corner(0.0, plate_x - r * 0.05)
        .corner(r * 0.70, plate_x - r * 0.05)
        .to(r * 0.72, plate_x)
        .corner(r * 0.60, plate_x + r * 0.05)
        .corner(0.0, plate_x + r * 0.05)
        .close()
        .revolve(36);
    let end = -reach;
    if plate_x > end + 0.02 {
        carrier.append(&cylinder(r * 0.24, end, plate_x, 20), Transform::IDENTITY);
    }
    let ring = bolt(r * 0.035)
        .transformed(Transform::from_rotation(Quat::from_rotation_y(
            std::f32::consts::PI,
        )))
        .transformed(Transform::from_xyz(plate_x - r * 0.05, r * 0.55, 0.0));
    carrier.append(&pattern(&ring, 10, 0.0), Transform::IDENTITY);
    // The brake chamber: a flat can on a bracket, behind the axle.
    let can = Profile::new()
        .corner(0.0, -r * 0.16)
        .to(r * 0.17, -r * 0.16)
        .to(r * 0.21, -r * 0.11)
        .corner(r * 0.21, -r * 0.02)
        .corner(r * 0.235, -r * 0.02)
        .corner(r * 0.235, r * 0.02)
        .corner(r * 0.21, r * 0.02)
        .to(r * 0.21, r * 0.11)
        .to(r * 0.17, r * 0.16)
        .corner(0.0, r * 0.16)
        .close()
        .revolve(20);
    let at = Vec3::new(plate_x - r * 0.27, r * 0.10, r * 0.44);
    let caliper = can.transformed(Transform::from_translation(at));
    let arm = chamfer_box(Vec3::new(r * 0.20, r * 0.05, r * 0.05), r * 0.015);
    carrier.append(
        &finish(&arm, 30.0),
        Transform::from_translation(at + Vec3::X * r * 0.16),
    );
    HubMeshes {
        brake,
        caliper,
        carrier,
    }
}
