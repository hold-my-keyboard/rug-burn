//! The oscillating fan, in three parts that move against each other: the stand, the head that swings
//! left and right on it, and the blades.

use super::hardware::{STEEL, on_surface, screw};
use super::kit::Build;
use super::lamps::knurled;
use super::shapes::{
    arc_path, cylinder, cylinder_along, extrude, sheet, smooth, torus, tube, turned,
};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const ENAMEL: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [196, 222, 206]);
const CHROME: Surface = Surface::new(SurfaceKind::Chrome);
const BLADE: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [70, 148, 172]);
const BLACK: Surface = Surface::new(SurfaceKind::BlackPlastic);
const KEY: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [236, 232, 220]);
const RED: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [206, 62, 46]);

const BLADES: usize = 4;
/// Wires of the front and of the rear half of the cage.
const WIRES: usize = 40;

#[derive(Clone, Copy, Debug)]
pub struct FanSpec {
    /// Height of the middle of the cage over the ground.
    pub height: f32,
    /// Radius of the cage.
    pub radius: f32,
}

impl Default for FanSpec {
    fn default() -> Self {
        Self {
            height: 45.0,
            radius: 15.0,
        }
    }
}

impl FanSpec {
    /// Where the head sits on the stand, in the frame of the stand. Turn it around `Y` here.
    pub fn pivot(&self) -> Vec3 {
        Vec3::Y * self.height
    }

    /// Where the blades sit in the head, in the frame of the head. They spin around `Z`; seen from
    /// the front they run clockwise when the angle grows.
    pub fn axle(&self) -> Vec3 {
        Vec3::new(0.0, 0.0, -8.2)
    }
}

/// Foot, control panel and neck. The origin is on the ground under the pivot.
pub fn fan_stand(spec: &FanSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xFA10);
    let foot = 11.0;
    b.solid_cylinder(Vec3::ZERO, foot, 3.0, GroundSurface::Metal);
    b.solid_cylinder(Vec3::ZERO, 2.0, spec.height - 4.0, GroundSurface::Metal);
    if !b.visuals() {
        return b.finish();
    }
    let profile = smooth(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(foot - 0.8, 0.0),
            Vec2::new(foot - 0.8, 0.0),
            Vec2::new(foot, 0.7),
            Vec2::new(foot - 0.3, 1.7),
            Vec2::new(foot - 1.8, 2.7),
            Vec2::new(foot * 0.5, 3.6),
            Vec2::new(3.4, 4.6),
            Vec2::new(2.4, 6.6),
            Vec2::new(2.1, 9.0),
            Vec2::new(2.1, 9.0),
            Vec2::new(0.0, 9.0),
        ],
        4,
    );
    b.mesh("enamel", ENAMEL, &turned(&profile, 56), Transform::IDENTITY);
    let rubber = torus(foot - 1.0, 0.35, 8, 48);
    b.mesh("black", BLACK, &rubber, Transform::from_xyz(0.0, 0.18, 0.0));
    let pole = cylinder(1.35, spec.height - 11.0, 0.1, 28);
    b.mesh("chrome", CHROME, &pole, Transform::from_xyz(0.0, 7.0, 0.0));
    let collar = smooth(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(1.9, 0.0),
            Vec2::new(1.9, 0.0),
            Vec2::new(2.2, 0.4),
            Vec2::new(2.2, 2.6),
            Vec2::new(1.7, 3.4),
            Vec2::new(1.7, 3.4),
            Vec2::new(0.0, 3.4),
        ],
        3,
    );
    b.mesh(
        "enamel",
        ENAMEL,
        &turned(&collar, 28),
        Transform::from_xyz(0.0, spec.height - 7.0, 0.0),
    );
    // Four keys on the slope of the foot, the red one is off.
    for k in 0..4 {
        let angle = (k as f32 - 1.5) * 0.2;
        let turn = Quat::from_rotation_y(-angle) * Quat::from_rotation_x(-0.24);
        let at = Quat::from_rotation_y(-angle) * Vec3::new(0.0, 2.95, -8.0);
        let key = if k == 3 { RED } else { KEY };
        b.within(Transform::from_translation(at).with_rotation(turn), |b| {
            b.board(
                "keys",
                key,
                Vec3::new(-0.62, -0.6, -1.3),
                Vec3::new(0.62, 0.55, 1.3),
                0.22,
            );
        });
    }
    b.finish()
}

/// Motor and cage. The origin is the pivot; it blows toward `-Z`.
pub fn fan_head(spec: &FanSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xFA11);
    let lay = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
    let axle = spec.axle().z;
    let cage = Transform::from_xyz(0.0, 0.0, axle) * lay;
    b.solid_rod(spec.radius, 7.0, cage, GroundSurface::Metal);
    b.solid_rod(
        4.4,
        9.0,
        Transform::from_xyz(0.0, 0.0, 1.0) * lay,
        GroundSurface::Metal,
    );
    if !b.visuals() {
        return b.finish();
    }
    // The motor's housing is turned with its rear end up.
    let housing = smooth(
        &[
            Vec2::new(0.0, -5.0),
            Vec2::new(3.6, -5.0),
            Vec2::new(3.6, -5.0),
            Vec2::new(4.6, -4.2),
            Vec2::new(4.9, -2.0),
            Vec2::new(4.7, 1.5),
            Vec2::new(3.7, 4.6),
            Vec2::new(1.9, 6.0),
            Vec2::new(0.0, 6.2),
        ],
        4,
    );
    b.mesh("enamel", ENAMEL, &turned(&housing, 40), lay);
    for k in 0..12 {
        // Cooling slots around the rear.
        let angle = k as f32 / 12.0 * TAU;
        let spin = Transform::from_rotation(Quat::from_rotation_z(angle));
        b.within(spin, |b| {
            b.board(
                "black",
                BLACK,
                Vec3::new(-0.3, 4.0, 1.4),
                Vec3::new(0.3, 4.62, 3.4),
                0.05,
            );
        });
    }
    // Neck joint with its hand screw, and the button that makes it swing.
    let neck = cylinder(1.5, 5.0, 0.3, 24);
    b.mesh("enamel", ENAMEL, &neck, Transform::from_xyz(0.0, -5.2, 0.0));
    let wheel = extrude(&knurled(1.6, 24), 1.0, 0.03, 0, Vec2::ZERO);
    let side = Transform::from_xyz(2.2, -3.8, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
    b.mesh("black", BLACK, &wheel, side);
    b.wire(
        "steel",
        STEEL,
        &[Vec3::new(-1.7, -3.8, 0.0), Vec3::new(2.4, -3.8, 0.0)],
        0.4,
        10,
    );
    let button = cylinder(0.9, 2.6, 0.25, 20);
    b.mesh(
        "chrome",
        CHROME,
        &button,
        Transform::from_xyz(0.0, 4.2, 1.6),
    );

    cage_wires(&mut b, spec, axle);
    b.finish()
}

/// Two domes of wire that meet in a chromed rim, rings to stiffen them, and the badge in front.
fn cage_wires(b: &mut Build, spec: &FanSpec, axle: f32) {
    let r = spec.radius;
    let (rear, front) = (axle + 4.2, axle - 4.0);
    let rim = Transform::from_xyz(0.0, 0.0, axle).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    b.mesh("chrome", CHROME, &torus(r - 0.3, 0.36, 10, 72), rim);
    b.mesh(
        "chrome",
        CHROME,
        &torus(r - 0.35, 0.2, 8, 72),
        rim * Transform::from_xyz(0.0, 0.5, 0.0),
    );
    // Depth of a dome at a share of the radius: flat in the middle, round at the rim.
    let dome = |t: f32, end: f32| axle + (end - axle) * (1.0 - t.powi(4)).max(0.0).sqrt();
    for (end, from, turn) in [(rear, 3.4, 0.0), (front, 3.0, 0.5)] {
        for k in 0..WIRES {
            let angle = (k as f32 + turn) / WIRES as f32 * TAU;
            let path: Vec<Vec3> = (0..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    // Closer steps toward the rim, where the wire bends.
                    let share = from / r + (1.0 - from / r) * (1.0 - (1.0 - t) * (1.0 - t));
                    // The front wires sweep around a little, which makes the cage look fast.
                    let sweep = angle + if turn > 0.0 { share * 0.5 } else { 0.0 };
                    let p = Vec2::from_angle(sweep) * (r - 0.35) * share;
                    p.extend(dome(share, end))
                })
                .collect();
            b.mesh(
                "cage",
                CHROME,
                &tube(&path, &[0.11], 5, false),
                Transform::IDENTITY,
            );
        }
        for share in [0.52f32, 0.78] {
            let ring = arc_path(Vec3::ZERO, (r - 0.35) * share, 0.0, TAU, 56);
            let at = Transform::from_xyz(0.0, 0.0, dome(share, end));
            b.mesh("cage", CHROME, &tube(&ring, &[0.13], 5, false), at);
        }
    }
    let badge = smooth(
        &[
            Vec2::new(0.0, -0.5),
            Vec2::new(3.3, -0.5),
            Vec2::new(3.3, -0.5),
            Vec2::new(3.5, 0.0),
            Vec2::new(3.2, 0.45),
            Vec2::new(1.6, 0.8),
            Vec2::new(0.0, 0.9),
        ],
        3,
    );
    let out = Transform::from_xyz(0.0, 0.0, front) * super::hardware::out_of_front();
    b.mesh("enamel", ENAMEL, &turned(&badge, 36), out);
    let star: Vec<Vec2> = (0..8)
        .map(|i| {
            let r = if i % 2 == 0 { 2.1 } else { 0.7 };
            Vec2::from_angle(FRAC_PI_2 + PI * i as f32 / 4.0) * r
        })
        .collect();
    b.mesh(
        "chrome",
        CHROME,
        &extrude(&star, 0.3, 0.1, 0, Vec2::ZERO),
        Transform::from_xyz(0.0, 0.0, front - 0.85),
    );
    for k in 0..4 {
        // Clips that hold the two halves together.
        let angle = PI / 4.0 + k as f32 * FRAC_PI_2;
        let at = (Vec2::from_angle(angle) * (r - 0.05)).extend(axle);
        let place =
            Transform::from_translation(at).with_rotation(Quat::from_rotation_z(angle - FRAC_PI_2));
        b.within(place, |b| {
            b.board(
                "steel",
                STEEL,
                Vec3::new(-0.7, -0.5, -0.8),
                Vec3::new(0.7, 0.25, 0.8),
                0.12,
            );
            screw(b, "steel", STEEL, on_surface(Vec3::Y * 0.25, Vec3::Y), 0.3);
        });
    }
}

/// The blades with their hub. The origin is on the axle.
pub fn fan_blades(spec: &FanSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xFA12);
    if !b.visuals() {
        return b.finish();
    }
    let reach = spec.radius * 0.86;
    for k in 0..BLADES {
        let turn = k as f32 / BLADES as f32 * TAU;
        let blade = sheet(12, 12, 0.2, Vec2::new(9.0, reach), |u, v| {
            let r = 1.6 + (reach - 1.6) * v;
            // Round at the tip, narrow at the hub.
            let tip = ((v - 0.72) / 0.28).max(0.0);
            let width = 0.62 * (0.45 + 0.55 * (v * 3.0).min(1.0)) * (1.0 - tip * tip * 0.94).sqrt();
            let across = u * 2.0 - 1.0;
            let angle = turn + across * width + v * 0.28;
            // Steep near the hub, flat outside, with a little belly.
            let pitch = 2.1 - 0.9 * v;
            let z = -across * pitch + 0.45 * (1.0 - across * across);
            (Vec2::from_angle(angle) * r).extend(z)
        });
        b.mesh("blades", BLADE, &blade, Transform::IDENTITY);
    }
    let hub = smooth(
        &[
            Vec2::new(0.0, -2.2),
            Vec2::new(2.3, -2.2),
            Vec2::new(2.3, -2.2),
            Vec2::new(2.6, -1.4),
            Vec2::new(2.5, 0.8),
            Vec2::new(1.6, 2.2),
            Vec2::new(0.0, 2.6),
        ],
        3,
    );
    b.mesh(
        "blades",
        BLADE,
        &turned(&hub, 28),
        super::hardware::out_of_front(),
    );
    let shaft = cylinder_along(2, 0.5, 5.0, 0.05, 12);
    b.mesh("steel", STEEL, &shaft, Transform::from_xyz(0.0, 0.0, 3.4));
    b.finish()
}

/// All three parts together, for a look at the whole fan. `yaw` is the turn of the head.
pub fn fan(spec: &FanSpec, yaw: f32, detail: Detail) -> Piece {
    let mut out = fan_stand(spec, detail);
    let head = Transform::from_translation(spec.pivot()).with_rotation(Quat::from_rotation_y(yaw));
    out.place(fan_head(spec, detail), head);
    out.place(
        fan_blades(spec, detail),
        head * Transform::from_translation(spec.axle()),
    );
    out
}
