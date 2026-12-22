//! Things that hang about in a room where somebody plays: a basketball hoop on the door, a clock, a
//! string of flags, paper planes on threads.

use super::hardware::{STEEL, out_of_front, screw};
use super::kit::Build;
use super::motif::{lettering, paper};
use super::shapes::{ball, circle, extrude, rect, rounded_rect, sheet, spline, torus, turned};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{PI, TAU};

const BOARD: Surface = Surface::tinted(SurfaceKind::PaintedWood, [246, 244, 238]);
const LINES: Surface = Surface::tinted(SurfaceKind::PaintedWood, [208, 58, 44]);
const RIM: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [230, 92, 32]);
const NET: Surface = Surface::tinted(SurfaceKind::Nylon, [240, 238, 230]);
const FOAM: Surface = Surface::tinted(SurfaceKind::SneakerRubber, [226, 112, 44]);
const SEAM: Surface = Surface::tinted(SurfaceKind::SneakerRubber, [44, 36, 34]);
const CASE: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [38, 128, 140]);
const FACE: Surface = Surface::tinted(SurfaceKind::PaperSheet, [252, 250, 242]);
const HANDS: Surface = Surface::new(SurfaceKind::BlackPlastic);
const SECONDS: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [214, 50, 42]);
const THREAD: Surface = Surface::tinted(SurfaceKind::Nylon, [226, 226, 222]);

/// Radius of the hoop and how far it hangs below the middle of the board.
const HOOP: f32 = 10.0;
const HOOP_LOW: f32 = 6.5;
/// How far below the ring the ball got stuck.
const BALL_LOW: f32 = 13.0;

/// A basketball hoop for a door, with a foam ball stuck in its net. The origin is on the wall behind the
/// middle of the board, which is 44 x 30.
pub fn hoop(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x400B);
    let half = Vec2::new(22.0, 15.0);
    const THICK: f32 = 1.1;
    b.solid(
        Vec3::new(-half.x, -half.y, -THICK),
        half.extend(0.0),
        GroundSurface::Hardwood,
    );
    let ring = Vec3::new(0.0, -HOOP_LOW, -THICK - 2.0 - HOOP);
    b.solid_cylinder(
        ring - Vec3::Y * 15.0,
        HOOP * 0.7,
        15.5,
        GroundSurface::Fabric,
    );
    if !b.visuals() {
        return b.finish();
    }
    let at = Transform::from_xyz(0.0, 0.0, -THICK / 2.0);
    b.sawn(
        "board",
        BOARD,
        &rounded_rect(half, 3.0, 6),
        &[],
        THICK,
        0.22,
        0,
        at,
    );
    // A painted border and the square to aim at.
    let line = |b: &mut Build, outer: Vec2, wide: f32, radius: f32, y: f32| {
        let hole = rounded_rect(outer - Vec2::splat(wide), (radius - wide).max(0.2), 6);
        let at = Transform::from_xyz(0.0, y, -THICK - 0.01);
        b.sawn(
            "lines",
            LINES,
            &rounded_rect(outer, radius, 6),
            &[hole],
            0.08,
            0.0,
            0,
            at,
        );
    };
    line(&mut b, half - Vec2::splat(0.8), 1.0, 2.4, 0.0);
    line(&mut b, Vec2::new(7.5, 5.6), 0.9, 0.4, 1.2);
    for (x, y) in [(-19.0, 12.0), (19.0, 12.0), (-19.0, -12.0), (19.0, -12.0)] {
        screw(
            &mut b,
            "steel",
            STEEL,
            Transform::from_xyz(x, y, -THICK),
            0.5,
        );
    }
    // The bracket: a plate with two arms that carry the ring.
    let plate = Vec3::new(3.4, 1.9, 0.0);
    b.board(
        "rim",
        RIM,
        Vec3::new(-plate.x, -HOOP_LOW - plate.y, -THICK - 0.35),
        Vec3::new(plate.x, -HOOP_LOW + plate.y, -THICK + 0.05),
        0.12,
    );
    for side in [-1.0f32, 1.0] {
        let arm = [
            Vec3::new(side * 2.4, -HOOP_LOW, -THICK - 0.1),
            Vec3::new(side * 3.6, -HOOP_LOW, -THICK - 2.6),
            Vec3::new(side * 5.4, -HOOP_LOW, -THICK - 3.6),
        ];
        b.wire("rim", RIM, &spline(&arm, 5), 0.42, 8);
    }
    b.mesh(
        "rim",
        RIM,
        &torus(HOOP, 0.55, 10, 44),
        Transform::from_translation(ring),
    );
    b.within(Transform::from_translation(ring), net);
    b.within(
        Transform::from_translation(ring - Vec3::new(0.6, BALL_LOW, -0.4)),
        foam_ball,
    );
    b.finish()
}

/// Radius of the net at a depth below the ring. It bulges where the ball sits.
fn net_radius(y: f32) -> f32 {
    let t = (y / 17.0).clamp(0.0, 1.0);
    HOOP * (1.0 - 0.56 * t) + 1.1 * (-((y - BALL_LOW) / 4.0).powi(2)).exp()
}

fn net(b: &mut Build) {
    const CORDS: u32 = 12;
    const ROWS: u32 = 5;
    let knot = |k: f32, row: u32| {
        let y = row as f32 * 3.4 + 0.5;
        let r = net_radius(y);
        let a = k / CORDS as f32 * TAU;
        Vec3::new(a.cos() * r, -y, a.sin() * r)
    };
    for k in 0..CORDS {
        for way in [-1.0f32, 1.0] {
            // Every cord swings half a mesh to and fro, so two of them make a row of diamonds.
            let path: Vec<Vec3> = (0..=ROWS)
                .map(|row| knot(k as f32 + if row % 2 == 0 { 0.0 } else { 0.5 * way }, row))
                .collect();
            b.wire("net", NET, &path, 0.13, 5);
        }
    }
}

/// A foam ball with the seams of a basketball.
fn foam_ball(b: &mut Build) {
    const R: f32 = 5.6;
    b.mesh("ball", FOAM, &ball(R, 28, 18), Transform::IDENTITY);
    for turn in [
        Quat::from_rotation_x(0.5),
        Quat::from_rotation_x(0.5) * Quat::from_rotation_z(PI / 2.0),
        Quat::from_rotation_x(0.5) * Quat::from_rotation_x(PI / 2.0),
    ] {
        let seam = torus(R - 0.02, 0.11, 6, 48);
        b.mesh("seams", SEAM, &seam, Transform::from_rotation(turn));
    }
}

/// A wall clock of the given radius that shows `hour`:`minute`.
pub fn wall_clock(radius: f32, hour: u32, minute: u32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xC10C);
    let r = radius;
    b.solid(
        Vec3::new(-r * 0.8, -r * 0.8, -3.0),
        Vec3::new(r * 0.8, r * 0.8, 0.0),
        GroundSurface::Metal,
    );
    if !b.visuals() {
        return b.finish();
    }
    let case = [
        Vec2::new(0.0, 0.0),
        Vec2::new(r - 0.4, 0.0),
        Vec2::new(r - 0.4, 0.0),
        Vec2::new(r, 1.0),
        Vec2::new(r, 2.2),
        Vec2::new(r - 0.35, 2.95),
        Vec2::new(r - 1.0, 3.2),
        Vec2::new(r - 1.6, 2.95),
        Vec2::new(r - 1.7, 1.8),
        Vec2::new(r - 1.7, 1.8),
        Vec2::new(0.0, 1.8),
    ];
    b.mesh("case", CASE, &turned(&case, 64), out_of_front());
    let face = extrude(&circle(Vec2::ZERO, r - 1.66, 64), 0.1, 0.0, 0, Vec2::ZERO);
    b.mesh("face", FACE, &face, Transform::from_xyz(0.0, 0.0, -1.83));
    // Clockwise as you look at it, which is the other way round in the frame of the wall.
    let toward = |turn: f32| Quat::from_rotation_z(turn * TAU);
    for k in 0..60 {
        let (long, half) = if k % 5 == 0 { (1.5, 0.2) } else { (0.7, 0.08) };
        let tick = extrude(
            &rect(Vec2::new(-half, r - 2.4 - long), Vec2::new(half, r - 2.4)),
            0.05,
            0.0,
            0,
            Vec2::ZERO,
        );
        let at = Transform::from_xyz(0.0, 0.0, -1.89).with_rotation(toward(k as f32 / 60.0));
        b.mesh("hands", HANDS, &tick, at);
    }
    let height = r * 0.17;
    for k in 1..=12u32 {
        let up = toward(k as f32 / 12.0) * Vec3::Y * (r - 5.6);
        let at = Transform::from_xyz(up.x, up.y - height / 2.0, -1.89);
        lettering(&mut b, "hands", HANDS, &k.to_string(), height, 0.05, at);
    }
    let minutes = minute as f32 / 60.0;
    let hours = (hour as f32 + minutes) / 12.0;
    for (name, surface, turn, long, half, out) in [
        ("hands", HANDS, hours, r * 0.48, 0.5, 2.1),
        ("hands", HANDS, minutes, r * 0.74, 0.34, 2.3),
        ("seconds", SECONDS, 0.58, r * 0.8, 0.1, 2.46),
    ] {
        let shape = [
            Vec2::new(-half, -r * 0.14),
            Vec2::new(half, -r * 0.14),
            Vec2::new(half * 0.55, long),
            Vec2::new(-half * 0.55, long),
        ];
        let hand = extrude(&shape, 0.1, 0.02, 1, Vec2::ZERO);
        let at = Transform::from_xyz(0.0, 0.0, -out).with_rotation(toward(turn));
        b.mesh(name, surface, &hand, at);
    }
    let cap = [
        Vec2::new(0.0, 1.8),
        Vec2::new(0.75, 1.8),
        Vec2::new(0.75, 2.5),
        Vec2::new(0.5, 2.8),
        Vec2::new(0.0, 2.9),
    ];
    b.mesh("seconds", SECONDS, &turned(&cap, 18), out_of_front());
    b.finish()
}

/// Paper flags on a string that sags between nails: `spans` arcs of `width`, hanging `sag` low. The
/// origin is on the wall in the middle at the height of the nails.
pub fn bunting(spans: u32, width: f32, sag: f32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xB17E);
    if !b.visuals() {
        return b.finish();
    }
    const COLORS: [[u8; 3]; 5] = [
        [222, 72, 54],
        [246, 190, 58],
        [58, 140, 170],
        [246, 240, 224],
        [96, 172, 96],
    ];
    let left = -(spans as f32) * width / 2.0;
    let nail = turned(
        &[
            Vec2::new(0.0, -0.3),
            Vec2::new(0.12, -0.3),
            Vec2::new(0.12, 0.9),
            Vec2::new(0.4, 0.9),
            Vec2::new(0.4, 1.02),
            Vec2::new(0.0, 1.05),
        ],
        10,
    );
    for k in 0..=spans {
        let at = Transform::from_xyz(left + k as f32 * width, 0.0, 0.0) * out_of_front();
        b.mesh("nails", STEEL, &nail, at);
    }
    let flags = (width / 15.0).round().max(2.0) as u32;
    let mut count = 0usize;
    for span in 0..spans {
        let point = |t: f32| {
            let x = left + (span as f32 + t) * width;
            Vec3::new(x, -4.0 * sag * t * (1.0 - t) + 0.12, -0.7)
        };
        let line: Vec<Vec3> = (0..=14).map(|i| point(i as f32 / 14.0)).collect();
        b.wire("string", THREAD, &line, 0.12, 5);
        for flag in 0..flags {
            let t = (flag as f32 + 0.5) / flags as f32;
            let (here, next) = (point(t), point(t + 0.01));
            let slope = (next.y - here.y).atan2(next.x - here.x);
            let swing = Quat::from_rotation_x(b.dice.range(-0.02, 0.16));
            let turn =
                Quat::from_rotation_z(slope) * Quat::from_rotation_y(b.dice.around_zero(0.12));
            let long = 13.0 + b.dice.around_zero(0.7);
            let shape = [
                Vec2::new(-5.6, 0.25),
                Vec2::new(5.6, 0.25),
                Vec2::new(0.0, -long),
            ];
            let mesh = extrude(&shape, 0.06, 0.0, 1, Vec2::ZERO);
            let at = Transform::from_translation(here - Vec3::Z * 0.16).with_rotation(turn * swing);
            b.mesh("flags", paper(COLORS[count % COLORS.len()]), &mesh, at);
            count += 1;
        }
    }
    b.finish()
}

/// A paper plane 26 long on a thread that goes straight up `thread`, while the plane leans over by
/// `roll`. Its nose points to `-Z`; the origin is in its middle.
pub fn paper_plane(color: [u8; 3], roll: f32, thread: f32, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0xF17E);
    if !b.visuals() {
        return b.finish();
    }
    b.within(Transform::from_rotation(Quat::from_rotation_z(roll)), |b| {
        folded(b, paper(color));
    });
    let line = [Vec3::new(0.0, -0.4, 1.0), Vec3::new(0.0, thread, 1.0)];
    b.wire("string", THREAD, &line, 0.05, 4);
    b.finish()
}

/// Two leaves per side, from the nose to the tail: the wing and the hull below it.
fn folded(b: &mut Build, paper: Surface) {
    let nose = Vec3::new(0.0, 0.0, -13.0);
    let keel = Vec3::new(0.0, -3.6, 12.0);
    for side in [-1.0f32, 1.0] {
        let root = Vec3::new(side * 0.7, 0.5, 13.0);
        let tip = Vec3::new(side * 9.5, 2.6, 13.0);
        for (from, to, wing) in [(root, tip, true), (keel, root, false)] {
            let mut mesh = sheet(5, 10, 0.06, Vec2::ONE, |u, v| {
                let out = if side > 0.0 { u } else { 1.0 - u };
                // Only the wing hangs through: at its root it has to meet the hull.
                let bend = if wing {
                    0.5 * (v * PI).sin() * out
                } else {
                    0.0
                };
                // Not quite from one point, or the leaf would have no width and no front there.
                nose.lerp(from.lerp(to, out), 0.02 + 0.98 * v) - Vec3::Y * bend
            });
            // The leaf gets narrow at the nose, the pattern of the paper does not. A little of the third
            // direction, so that the thin edges have a pattern too.
            for (uv, p) in mesh.uvs.iter_mut().zip(&mesh.positions) {
                let (flat, across) = if wing { (p.xz(), p.y) } else { (p.yz(), p.x) };
                *uv = flat + Vec2::splat(across * 0.3);
            }
            b.mesh("plane", paper, &mesh, Transform::IDENTITY);
        }
    }
}
