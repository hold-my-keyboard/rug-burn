//! The alarm clock: a round enamel case on splayed feet, two bells with a hammer, and glowing digits.

use super::hardware::{BRASS, STEEL, on_surface, out_of_front, screw};
use super::kit::Build;
use super::lamps::knurled;
use super::shapes::{
    arc_path, ball, circle, cylinder, extrude, extrude_with_holes, smooth, tube, turned,
};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::PI;

const CASE: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [74, 164, 158]);
const FACE: Surface = Surface::new(SurfaceKind::BlackPlastic);
const DIGITS: Surface = Surface::new(SurfaceKind::Display);
const CHROME: Surface = Surface::new(SurfaceKind::Chrome);

const RADIUS: f32 = 6.4;
const DEPTH: f32 = 5.6;
/// Height of the middle of the case.
const MIDDLE: f32 = 8.0;

/// Segments of the digits 0 to 9: top, upper right, lower right, bottom, lower left, upper left,
/// middle.
const SEGMENTS: [[u8; 7]; 10] = [
    [1, 1, 1, 1, 1, 1, 0],
    [0, 1, 1, 0, 0, 0, 0],
    [1, 1, 0, 1, 1, 0, 1],
    [1, 1, 1, 1, 0, 0, 1],
    [0, 1, 1, 0, 0, 1, 1],
    [1, 0, 1, 1, 0, 1, 1],
    [1, 0, 1, 1, 1, 1, 1],
    [1, 1, 1, 0, 0, 0, 0],
    [1, 1, 1, 1, 1, 1, 1],
    [1, 1, 1, 1, 0, 1, 1],
];

/// An alarm clock that shows `hour`:`minute`, 15 wide and 19 high. It looks toward `-Z`.
pub fn alarm_clock(hour: u32, minute: u32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xA1A2);
    let metal = GroundSurface::Metal;
    b.solid(
        Vec3::new(-RADIUS * 0.93, 1.2, -DEPTH / 2.0),
        Vec3::new(RADIUS * 0.93, MIDDLE + RADIUS + 1.0, DEPTH / 2.0),
        metal,
    );
    b.solid(Vec3::new(-6.6, 0.0, -2.0), Vec3::new(6.6, 1.3, 2.0), metal);
    if !b.visuals() {
        return b.finish();
    }
    // The case is turned: it stands on its back while it is made.
    let half = DEPTH / 2.0;
    let profile = smooth(
        &[
            Vec2::new(0.0, -half),
            Vec2::new(RADIUS * 0.8, -half),
            Vec2::new(RADIUS * 0.94, -half + 0.3),
            Vec2::new(RADIUS, -half + 1.2),
            Vec2::new(RADIUS, half - 0.5),
            Vec2::new(RADIUS, half - 0.5),
            Vec2::new(RADIUS, half - 0.4),
            Vec2::new(0.0, half - 0.4),
        ],
        3,
    );
    let case = Transform::from_xyz(0.0, MIDDLE, 0.0) * out_of_front();
    b.mesh("case", CASE, &turned(&profile, 56), case);
    let bezel = extrude_with_holes(
        &circle(Vec2::ZERO, RADIUS + 0.25, 56),
        &[circle(Vec2::ZERO, RADIUS - 0.75, 48)],
        1.1,
        0.32,
        0,
        Vec2::ZERO,
    );
    b.mesh(
        "chrome",
        CHROME,
        &bezel,
        Transform::from_xyz(0.0, MIDDLE, -half + 0.05),
    );
    let face = cylinder(RADIUS - 0.7, 0.3, 0.02, 48);
    b.mesh(
        "face",
        FACE,
        &face,
        Transform::from_xyz(0.0, MIDDLE, -half + 0.45) * out_of_front(),
    );
    digits(&mut b, hour, minute, -half + 0.13);
    bells(&mut b);
    // Splayed feet with ball ends.
    for side in [-1.0f32, 1.0] {
        let hip = Vec3::new(side * 3.7, MIDDLE - 4.6, 0.0);
        let foot = Vec3::new(side * 5.6, 0.75, 0.0);
        let leg = tube(&[hip, foot], &[0.42, 0.34], 12, true);
        b.mesh("chrome", CHROME, &leg, Transform::IDENTITY);
        b.mesh(
            "chrome",
            CHROME,
            &ball(0.75, 18, 12),
            Transform::from_translation(foot),
        );
    }
    back(&mut b, half);
    b.finish()
}

fn digits(b: &mut Build, hour: u32, minute: u32, z: f32) {
    let (w, h, pitch) = (1.55, 3.1, 2.35);
    let shown = [
        (hour >= 10).then_some(hour / 10 % 10),
        Some(hour % 10),
        Some(minute / 10 % 6),
        Some(minute % 10),
    ];
    // One digit less leaves the rest in the middle of the face.
    let shift = if hour >= 10 { 0.0 } else { -pitch / 2.0 };
    // Seen from the front, right is -X.
    let place = |x: f32, y: f32| Transform::from_xyz(-x, MIDDLE + 0.3 + y, z);
    for (slot, digit) in shown.into_iter().enumerate() {
        let Some(digit) = digit else { continue };
        let gap = if slot >= 2 { 0.45 } else { -0.45 };
        let x = (slot as f32 - 1.5) * pitch + gap + shift;
        let thick = 0.17;
        for (index, on) in SEGMENTS[digit as usize].iter().enumerate() {
            if *on == 0 {
                continue;
            }
            let (dx, dy, upright) = match index {
                0 => (0.0, h / 2.0, false),
                1 => (w / 2.0, h / 4.0, true),
                2 => (w / 2.0, -h / 4.0, true),
                3 => (0.0, -h / 2.0, false),
                4 => (-w / 2.0, -h / 4.0, true),
                5 => (-w / 2.0, h / 4.0, true),
                _ => (0.0, 0.0, false),
            };
            let long = if upright { h / 4.0 } else { w / 2.0 } - 0.05;
            // A bar with pointed ends, like on every display of this kind.
            let bar = [
                Vec2::new(-long, 0.0),
                Vec2::new(-long + thick, -thick),
                Vec2::new(long - thick, -thick),
                Vec2::new(long, 0.0),
                Vec2::new(long - thick, thick),
                Vec2::new(-long + thick, thick),
            ];
            let turn = if upright { PI / 2.0 } else { 0.0 };
            let lean = dy * 0.09;
            let at =
                place(x + dx + lean, dy) * Transform::from_rotation(Quat::from_rotation_z(turn));
            b.mesh(
                "digits",
                DIGITS,
                &extrude(&bar, 0.06, 0.0, 0, Vec2::ZERO),
                at,
            );
        }
    }
    for y in [-0.7, 0.7] {
        let dot = extrude(&circle(Vec2::ZERO, 0.2, 12), 0.06, 0.0, 0, Vec2::ZERO);
        b.mesh("digits", DIGITS, &dot, place(shift + y * 0.09, y));
    }
    // Maker's plate: a thin brass line below the digits.
    b.board(
        "brass",
        BRASS,
        Vec3::new(-1.6, MIDDLE - 3.4, z - 0.02),
        Vec3::new(1.6, MIDDLE - 3.15, z + 0.2),
        0.03,
    );
}

/// Two bells on stems, the hammer between them and the handle over all.
fn bells(b: &mut Build) {
    let dome = smooth(
        &[
            Vec2::new(0.0, 0.25),
            Vec2::new(2.35, 0.25),
            Vec2::new(2.35, 0.25),
            Vec2::new(2.55, 0.1),
            Vec2::new(2.62, 0.3),
            Vec2::new(2.5, 1.0),
            Vec2::new(1.95, 1.85),
            Vec2::new(1.0, 2.35),
            Vec2::new(0.0, 2.45),
        ],
        3,
    );
    for side in [-1.0f32, 1.0] {
        let tilt = Quat::from_rotation_z(-side * 0.6);
        let at = Transform::from_xyz(0.0, MIDDLE, 0.0).with_rotation(tilt);
        let stem = cylinder(0.32, 2.4, 0.03, 12);
        b.mesh(
            "chrome",
            CHROME,
            &stem,
            at * Transform::from_xyz(0.0, RADIUS - 0.4, 0.0),
        );
        b.mesh(
            "chrome",
            CHROME,
            &turned(&dome, 36),
            at * Transform::from_xyz(0.0, RADIUS + 0.9, 0.0),
        );
        let nut = ball(0.42, 14, 10);
        b.mesh(
            "brass",
            BRASS,
            &nut,
            at * Transform::from_xyz(0.0, RADIUS + 3.4, 0.0),
        );
    }
    let top = MIDDLE + RADIUS;
    let rod = [
        Vec3::new(0.0, top - 0.3, 0.3),
        Vec3::new(0.0, top + 2.1, 0.3),
    ];
    b.wire("steel", STEEL, &rod, 0.16, 8);
    let hammer = super::shapes::cylinder_along(0, 0.52, 1.3, 0.12, 16);
    b.mesh(
        "brass",
        BRASS,
        &hammer,
        Transform::from_xyz(0.0, top + 2.2, 0.3),
    );
    let mut handle = vec![Vec3::new(3.0, top - 0.9, 0.0)];
    handle.extend(arc_path(Vec3::new(0.0, top + 1.6, 0.0), 3.3, 0.0, PI, 18));
    handle.push(Vec3::new(-3.0, top - 0.9, 0.0));
    let mesh = tube(&handle, &[0.24], 8, true);
    b.mesh("chrome", CHROME, &mesh, Transform::from_xyz(0.0, 0.0, 0.9));
}

/// Winders and screws on the back.
fn back(b: &mut Build, half: f32) {
    let wheel = extrude(&knurled(0.95, 18), 0.6, 0.02, 0, Vec2::ZERO);
    for (x, y) in [(-2.0, 1.4), (2.0, 1.4), (0.0, -1.6)] {
        let at = Transform::from_xyz(x, MIDDLE + y, half + 0.55);
        b.mesh("brass", BRASS, &wheel, at);
        b.wire(
            "steel",
            STEEL,
            &[
                Vec3::new(x, MIDDLE + y, half - 0.2),
                Vec3::new(x, MIDDLE + y, half + 0.6),
            ],
            0.25,
            8,
        );
    }
    for k in 0..3 {
        let angle = k as f32 * 2.1 + 0.4;
        let p = Vec3::new(angle.cos() * 4.4, MIDDLE + angle.sin() * 4.4, half);
        screw(b, "steel", STEEL, on_surface(p, Vec3::Z), 0.36);
    }
}
