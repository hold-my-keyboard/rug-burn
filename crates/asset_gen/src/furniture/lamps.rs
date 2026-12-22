//! The articulated desk lamp and the nightlight.

use super::hardware::{STEEL, ZINC, on_surface, screw};
use super::kit::Build;
use super::shapes::{
    arc, ball, circle, coil, cylinder, cylinder_along, extrude, extrude_with_holes, smooth, torus,
    turned,
};
use crate::mesh::MeshData;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const ENAMEL: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [214, 66, 44]);
const WHITE: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [246, 244, 236]);
const BLACK: Surface = Surface::new(SurfaceKind::BlackPlastic);
const BULB: Surface = Surface::new(SurfaceKind::LampBulb);
const FELT: Surface = Surface::tinted(SurfaceKind::Canvas, [52, 74, 58]);
const GLOW: Surface = Surface::tinted(SurfaceKind::GlowPlastic, [255, 214, 140]);
const IVORY: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [238, 232, 216]);

/// Height of the first joint over the table.
const SHOULDER: f32 = 6.4;
/// Distance of the two parallel rods of an arm.
const RODS: f32 = 2.4;

/// How the lamp stands. Its arms move in one plane; the shade reaches toward the front, `-Z`.
#[derive(Clone, Copy, Debug)]
pub struct DeskLampSpec {
    pub base_radius: f32,
    /// Lengths of the lower and the upper arm.
    pub arms: [f32; 2],
    /// The lower arm leans back and the upper arm forward by these angles from upright, in radians.
    pub lean: [f32; 2],
    /// Turn of the shade: 0 shines straight down, positive toward the front.
    pub nod: f32,
}

impl Default for DeskLampSpec {
    fn default() -> Self {
        Self {
            base_radius: 8.0,
            arms: [27.0, 25.0],
            lean: [0.36, 1.12],
            nod: 0.42,
        }
    }
}

impl DeskLampSpec {
    fn elbow(&self) -> Vec3 {
        let (s, c) = self.lean[0].sin_cos();
        Vec3::new(0.0, SHOULDER + self.arms[0] * c, self.arms[0] * s)
    }

    fn wrist(&self) -> Vec3 {
        let (s, c) = self.lean[1].sin_cos();
        self.elbow() + Vec3::new(0.0, self.arms[1] * c, -self.arms[1] * s)
    }

    /// The way the lamp shines.
    pub fn aim(&self) -> Vec3 {
        let (s, c) = self.nod.sin_cos();
        Vec3::new(0.0, -c, -s)
    }

    /// Middle of the bulb, where the light belongs.
    pub fn bulb(&self) -> Vec3 {
        self.wrist() + self.aim() * 8.6
    }

    /// Frame of the shade: its `-Y` is the way it shines, the origin is the wrist.
    fn head(&self) -> Transform {
        Transform::from_translation(self.wrist()).with_rotation(Quat::from_rotation_x(self.nod))
    }
}

/// The desk lamp. The origin is under the middle of its base.
pub fn desk_lamp(spec: &DeskLampSpec, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x1A3B);
    base(&mut b, spec);
    let (shoulder, elbow, wrist) = (Vec3::Y * SHOULDER, spec.elbow(), spec.wrist());
    arm(&mut b, shoulder, elbow);
    arm(&mut b, elbow, wrist);
    if b.visuals() {
        joints(&mut b, shoulder, elbow, wrist);
        springs(&mut b, shoulder, elbow);
    }
    b.within(spec.head(), shade);
    b.finish()
}

fn base(b: &mut Build, spec: &DeskLampSpec) {
    let r = spec.base_radius;
    b.solid_cylinder(Vec3::ZERO, r, 2.0, GroundSurface::Metal);
    // The neck with the fork and the hand screw of the first joint, and the switch in front of it.
    b.solid_cylinder(Vec3::ZERO, 2.6, SHOULDER + 1.3, GroundSurface::Metal);
    let switch = Vec3::new(0.0, 0.0, -r * 0.62);
    b.solid_cylinder(switch, 0.85, 2.45, GroundSurface::Metal);
    if !b.visuals() {
        return;
    }
    let foot = cylinder(r - 0.7, 0.3, 0.03, 40);
    b.mesh("felt", FELT, &foot, Transform::IDENTITY);
    let profile = smooth(
        &[
            Vec2::new(0.0, 0.2),
            Vec2::new(r - 0.4, 0.2),
            Vec2::new(r - 0.4, 0.2),
            Vec2::new(r, 0.5),
            Vec2::new(r - 0.05, 1.1),
            Vec2::new(r - 0.7, 1.75),
            Vec2::new(r * 0.6, 2.05),
            Vec2::new(r * 0.3, 2.2),
            Vec2::new(r * 0.3, 2.2),
            Vec2::new(r * 0.28, 3.0),
            Vec2::new(1.3, 3.5),
            Vec2::new(1.3, 3.5),
            Vec2::new(1.3, 5.0),
            Vec2::new(0.0, 5.0),
        ],
        3,
    );
    b.mesh("enamel", ENAMEL, &turned(&profile, 56), Transform::IDENTITY);
    // The fork that holds the first joint.
    for x in [-1.0f32, 1.0] {
        let min = Vec3::new(x - 0.18, 4.4, -1.3);
        b.board(
            "steel",
            STEEL,
            min,
            Vec3::new(x + 0.18, SHOULDER + 1.1, 1.3),
            0.12,
        );
    }
    let press = cylinder(0.85, 0.7, 0.2, 20);
    let at = Transform::from_translation(switch + Vec3::Y * 1.75);
    b.mesh("black", BLACK, &press, at);
}

/// Two parallel rods with a cross pin, as one thin solid.
fn arm(b: &mut Build, from: Vec3, to: Vec3) {
    let along = (to - from).normalize_or(Vec3::Y);
    let across = along.cross(Vec3::X);
    let middle = Transform::from_translation((from + to) / 2.0).with_rotation(Quat::from_mat3(
        &Mat3::from_cols(Vec3::X, along, Vec3::X.cross(along)),
    ));
    let half = Vec3::new(0.7, from.distance(to) / 2.0, RODS / 2.0 + 0.4);
    b.solid_at(half, middle, GroundSurface::Metal);
    if !b.visuals() {
        return;
    }
    for side in [-0.5f32, 0.5] {
        let shift = across * RODS * side;
        b.wire("steel", STEEL, &[from + shift, to + shift], 0.36, 10);
    }
}

/// Plates and hand screws at the joints.
fn joints(b: &mut Build, shoulder: Vec3, elbow: Vec3, wrist: Vec3) {
    let plate = extrude(&circle(Vec2::ZERO, 2.1, 28), 0.32, 0.1, 0, Vec2::ZERO);
    let side = Quat::from_rotation_y(FRAC_PI_2);
    for (at, both) in [(shoulder, false), (elbow, true), (wrist, true)] {
        for x in [-0.62f32, 0.62] {
            let place = Transform::from_translation(at + Vec3::X * x).with_rotation(side);
            if both {
                b.mesh("enamel", ENAMEL, &plate, place);
            }
        }
        let axle = cylinder_along(0, 0.42, 3.4, 0.08, 12);
        b.mesh("steel", STEEL, &axle, Transform::from_translation(at));
        // The hand screw: a knurled wheel you can turn with two fingers.
        let wheel = extrude(&knurled(1.35, 24), 0.85, 0.03, 0, Vec2::ZERO);
        let place = Transform::from_translation(at + Vec3::X * 2.0).with_rotation(side);
        b.mesh("black", BLACK, &wheel, place);
        let head = on_surface(at - Vec3::X * 1.72, Vec3::NEG_X);
        screw(b, "zinc", ZINC, head, 0.6);
    }
}

/// The rim of a wheel with grooves for the fingers.
pub(super) fn knurled(radius: f32, grooves: u32) -> Vec<Vec2> {
    (0..grooves * 4)
        .map(|k| {
            let r = if k % 4 < 2 { radius } else { radius * 0.93 };
            Vec2::from_angle(k as f32 / (grooves * 4) as f32 * TAU) * r
        })
        .collect()
}

/// Two springs that balance the lower arm, with straight hooks at their ends.
fn springs(b: &mut Build, shoulder: Vec3, elbow: Vec3) {
    let along = (elbow - shoulder).normalize_or(Vec3::Y);
    let back = along.cross(Vec3::X);
    for x in [-1.25f32, 1.25] {
        let low = shoulder + Vec3::X * x + along * 1.2 + back * 0.2;
        let high = shoulder.lerp(elbow, 0.62) + Vec3::X * x;
        let (a, c) = (low.lerp(high, 0.14), low.lerp(high, 0.86));
        b.mesh(
            "steel",
            STEEL,
            &coil(a, c, 0.62, 0.1, 24.0, 10),
            Transform::IDENTITY,
        );
        b.wire("steel", STEEL, &[low, a], 0.11, 6);
        b.wire("steel", STEEL, &[c, high], 0.11, 6);
        let hook = cylinder_along(0, 0.2, 0.9, 0.04, 8);
        b.mesh(
            "steel",
            STEEL,
            &hook,
            Transform::from_translation(high - Vec3::X * x * 0.4),
        );
    }
}

/// The shade with its white inside, the socket and the bulb. The lamp shines toward `-Y`.
fn shade(b: &mut Build) {
    let (rim, long) = (9.0, 13.0);
    // Half profile of the bell from the neck down to the rim, for a skin `by` inside of it.
    let bell = |by: f32| -> Vec<Vec2> {
        smooth(
            &[
                Vec2::new(2.2 - by, -1.2 - by * 0.5),
                Vec2::new(2.9 - by, -2.6),
                Vec2::new(4.9 - by, -4.6),
                Vec2::new(6.9 - by, -7.6),
                Vec2::new(8.2 - by, -10.6),
                Vec2::new(rim - by, -long),
            ],
            5,
        )
    };
    let mut points: Vec<Vec3> = Vec::new();
    for k in 0..10 {
        let (s, c) = (k as f32 / 10.0 * TAU).sin_cos();
        points.push(Vec3::new(c * rim, -long, s * rim));
        points.push(Vec3::new(c * 3.0, -1.6, s * 3.0));
    }
    b.hull(points, GroundSurface::Metal);
    if !b.visuals() {
        return;
    }
    let shell = |outer: Vec<Vec2>, inner: Vec<Vec2>| -> MeshData {
        // A lathe profile runs up on the outside: start at the inner apex, down to the rim, back up.
        let mut profile = vec![Vec2::new(0.0, inner[0].y), inner[0]];
        profile.extend(inner);
        let (last_in, last_out) = (profile[profile.len() - 1], outer[outer.len() - 1]);
        profile.extend([last_in, last_out]);
        profile.extend(outer.iter().rev().copied());
        profile.extend([outer[0], Vec2::new(0.0, outer[0].y)]);
        turned(&profile, 56)
    };
    b.mesh(
        "enamel",
        ENAMEL,
        &shell(bell(0.0), bell(0.12)),
        Transform::IDENTITY,
    );
    b.mesh(
        "white",
        WHITE,
        &shell(bell(0.115), bell(0.2)),
        Transform::IDENTITY,
    );
    // Rolled edge at the rim.
    let edge = torus(rim - 0.05, 0.17, 8, 56);
    b.mesh(
        "enamel",
        ENAMEL,
        &edge,
        Transform::from_xyz(0.0, -long, 0.0),
    );
    // Neck with cooling slots, seen as dark rings, and the cap.
    let neck = smooth(
        &[
            Vec2::new(0.0, -2.0),
            Vec2::new(2.25, -2.0),
            Vec2::new(2.25, -2.0),
            Vec2::new(2.25, 1.6),
            Vec2::new(2.0, 2.3),
            Vec2::new(0.9, 2.7),
            Vec2::new(0.0, 2.75),
        ],
        3,
    );
    b.mesh("enamel", ENAMEL, &turned(&neck, 32), Transform::IDENTITY);
    for y in [-0.5, 0.2, 0.9] {
        let ring = cylinder(2.29, 0.24, 0.03, 32);
        b.mesh("black", BLACK, &ring, Transform::from_xyz(0.0, y, 0.0));
    }
    let socket = cylinder(1.6, 3.6, 0.2, 24);
    b.mesh("white", WHITE, &socket, Transform::from_xyz(0.0, -5.2, 0.0));
    b.mesh("bulb", BULB, &bulb(), Transform::from_xyz(0.0, -8.6, 0.0));
}

/// A light bulb hanging from its socket, its middle at the origin.
fn bulb() -> MeshData {
    let profile = smooth(
        &[
            Vec2::new(0.0, -2.7),
            Vec2::new(1.3, -2.4),
            Vec2::new(2.45, -1.1),
            Vec2::new(2.7, 0.2),
            Vec2::new(2.2, 1.7),
            Vec2::new(1.4, 2.9),
            Vec2::new(1.2, 3.6),
            Vec2::new(0.0, 3.6),
        ],
        4,
    );
    turned(&profile, 28)
}

/// A moon with a star that glows in the dark, plugged into an outlet. The origin is on the wall; the
/// plug goes in there.
pub fn nightlight(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0165_71A7);
    b.solid(
        Vec3::new(-2.4, -3.0, -4.4),
        Vec3::new(2.4, 5.4, 0.2),
        GroundSurface::HardPlastic,
    );
    if !b.visuals() {
        return b.finish();
    }
    // The box with the plug and a daylight sensor.
    b.board(
        "plug",
        IVORY,
        Vec3::new(-1.7, -2.4, -2.4),
        Vec3::new(1.7, 1.6, 0.05),
        0.5,
    );
    let eye = on_surface(Vec3::new(0.0, -1.3, -2.38), Vec3::NEG_Z);
    let lens = ball(0.42, 16, 10);
    b.mesh("sensor", BLACK, &lens, eye);
    // The crescent: an outer arc and a smaller one back. Its tips are blunt, like on every toy.
    let (outer, inner, center) = (3.6, 2.5, Vec2::new(1.55, 0.0));
    let mut moon = arc(Vec2::ZERO, outer, 1.0, TAU - 1.0, 36);
    moon.extend(arc(center, inner, TAU - 1.44, 1.44, 28));
    let turn = Transform::from_xyz(0.0, 2.4, -3.1).with_rotation(Quat::from_rotation_z(0.35));
    b.mesh("glow", GLOW, &extrude(&moon, 1.7, 0.2, 0, Vec2::ZERO), turn);
    let star: Vec<Vec2> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 1.25 } else { 0.6 };
            Vec2::from_angle(FRAC_PI_2 + PI * i as f32 / 5.0) * r
        })
        .collect();
    let at = Transform::from_xyz(-1.3, 3.0, -3.3).with_rotation(Quat::from_rotation_z(-0.2));
    b.mesh("glow", GLOW, &extrude(&star, 1.1, 0.3, 0, Vec2::ZERO), at);
    let arm = [Vec3::new(1.2, 0.6, -1.8), Vec3::new(1.5, 0.2, -3.2)];
    b.wire("plug", IVORY, &arm, 0.55, 12);
    let hole = extrude_with_holes(
        &circle(Vec2::ZERO, 0.75, 20),
        &[circle(Vec2::ZERO, 0.45, 16)],
        0.2,
        0.05,
        0,
        Vec2::ZERO,
    );
    b.mesh("plug", IVORY, &hole, eye);
    b.finish()
}
