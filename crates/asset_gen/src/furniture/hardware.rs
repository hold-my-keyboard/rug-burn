//! Metal and wood details that sell the scale: screws, plugs, pulls, knobs, hinges.
//!
//! Every detail sits on a surface at the origin of `at` and sticks out toward its `-Z`.

use super::kit::Build;
use super::shapes::{arc_path, ball, cylinder, extrude, rounded_rect, slab, smooth, tube, turned};
use crate::mesh::MeshData;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const BRASS: Surface = Surface::new(SurfaceKind::Brass);
pub const STEEL: Surface = Surface::new(SurfaceKind::BrushedSteel);
pub const ZINC: Surface = Surface::new(SurfaceKind::ZincAlloy);

/// Takes something standing on `y = 0` and lays it on its back: up becomes `-Z`, out of a front.
pub fn out_of_front() -> Transform {
    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// The frame of a detail at `origin` on a surface that looks along `normal`.
pub fn on_surface(origin: Vec3, normal: Vec3) -> Transform {
    let normal = normal.normalize_or(Vec3::NEG_Z);
    let up = if normal.y.abs() > 0.9 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    Transform::from_translation(origin).looking_to(normal, up)
}

/// A screw head: a low dome with a cross recess, sunk a hair into the surface. `turn` is how far
/// the screw was driven, so no two crosses stand the same way.
pub fn screw(b: &mut Build, name: &'static str, surface: Surface, at: Transform, radius: f32) {
    if !b.visuals() {
        return;
    }
    let turn = b.dice.range(0.0, FRAC_PI_2);
    let mesh = screw_head(radius);
    let spin = Transform::from_rotation(Quat::from_rotation_z(turn));
    b.mesh(name, surface, &mesh, at * spin);
}

/// A dome around a recess in the shape of a cross, which is a real hole down to the shank.
fn screw_head(radius: f32) -> MeshData {
    const SIDES: u32 = 24;
    const FLOOR: f32 = 0.015;
    let rise = radius * 0.42;
    let (arm, slim) = (radius * 0.55, radius * 0.13);
    let direction = |i: u32| Vec2::from_angle(i as f32 / SIDES as f32 * TAU);
    // Distance from the middle to the border of the cross.
    let recess = |d: Vec2| {
        let (long, short) = (d.abs().max_element(), d.abs().min_element());
        if short * arm <= slim * long {
            arm / long
        } else {
            slim / short
        }
    };
    let at = |d: Vec2, r: f32, out: f32| (d * r).extend(-out - 0.01);
    let mut mesh = MeshData::default();
    for i in 0..SIDES {
        let (d0, d1) = (direction(i), direction(i + 1));
        let (r0, r1) = (recess(d0), recess(d1));
        let bottom = [
            Vec3::new(0.0, 0.0, -FLOOR - 0.01),
            at(d1, r1, FLOOR),
            at(d0, r0, FLOOR),
        ]
        .map(|p| mesh.vertex(p, Vec3::NEG_Z, p.xy()));
        mesh.triangle(bottom[0], bottom[1], bottom[2]);
        let wall = [
            at(d0, r0, rise),
            at(d0, r0, FLOOR),
            at(d1, r1, FLOOR),
            at(d1, r1, rise),
        ];
        mesh.quad(wall, wall.map(|p| Vec2::new(p.z, p.xy().dot(d0.perp()))));
        // From the recess over the shoulder down to the wood: (radius, height, lean outwards).
        let rows = [
            (None, rise, 0.0f32),
            (Some(radius * 0.74), rise * 0.86, 0.5),
            (Some(radius), 0.0, 1.2),
        ];
        for pair in rows.windows(2) {
            let mut corner = |d: Vec2, own: f32, (r, out, lean): (Option<f32>, f32, f32)| {
                let p = at(d, r.unwrap_or(own), out);
                mesh.vertex(p, d.extend(0.0) * lean.sin() - Vec3::Z * lean.cos(), p.xy())
            };
            let inner = [corner(d0, r0, pair[0]), corner(d1, r1, pair[0])];
            let outer = [corner(d1, r1, pair[1]), corner(d0, r0, pair[1])];
            mesh.triangle(inner[0], inner[1], outer[0]);
            mesh.triangle(inner[0], outer[0], outer[1]);
        }
    }
    mesh
}

/// A round wood plug over a sunk screw, a little proud of the board, with its own grain.
pub fn plug(b: &mut Build, name: &'static str, surface: Surface, at: Transform, radius: f32) {
    if b.visuals() {
        let mesh = cylinder(radius, 0.16, 0.05, 16);
        let sunk = Transform::from_xyz(0.0, 0.0, 0.1);
        b.wood(name, surface, &mesh, at * sunk * out_of_front());
    }
}

/// A brass bail pull: shaped back plate, two posts, a swinging loop, two screws. The posts are
/// `2 * reach` apart.
pub fn bail_pull(b: &mut Build, name: &'static str, at: Transform, reach: f32) {
    if !b.visuals() {
        return;
    }
    let plate = back_plate(reach);
    b.mesh(name, BRASS, &plate, at);
    let post = turned(
        &smooth(
            &[
                Vec2::new(0.0, 0.0),
                Vec2::new(0.62, 0.0),
                Vec2::new(0.62, 0.0),
                Vec2::new(0.6, 0.2),
                Vec2::new(0.32, 0.45),
                Vec2::new(0.3, 0.75),
                Vec2::new(0.5, 1.05),
                Vec2::new(0.52, 1.3),
                Vec2::new(0.34, 1.55),
                Vec2::new(0.0, 1.62),
            ],
            2,
        ),
        14,
    );
    for side in [-1.0f32, 1.0] {
        let foot = Transform::from_xyz(side * reach, 0.0, -0.3);
        b.mesh(name, BRASS, &post, at * foot * out_of_front());
        let screw_at = at * Transform::from_xyz(side * (reach + 1.25), 0.0, -0.36);
        screw(b, name, BRASS, screw_at, 0.36);
    }
    // The loop hangs from the posts, thicker in the middle where the hand goes.
    let hang = Transform::from_xyz(0.0, 0.0, -1.5).with_rotation(Quat::from_rotation_x(0.12));
    let mut path = vec![Vec3::new(-reach - 0.02, 0.28, 0.0)];
    path.extend(arc_path(Vec3::ZERO, reach, PI, TAU, 16));
    path.push(Vec3::new(reach + 0.02, 0.28, 0.0));
    let last = (path.len() - 1) as f32;
    let radii: Vec<f32> = (0..path.len())
        .map(|i| 0.17 + 0.11 * (i as f32 / last * PI).sin().max(0.0).powf(1.5))
        .collect();
    b.mesh(name, BRASS, &tube(&path, &radii, 10, true), at * hang);
}

/// The plate behind a pull: a long shape with cut-in corners and a rounded edge.
fn back_plate(reach: f32) -> MeshData {
    let (w, h) = (reach + 2.1, 1.25);
    let mut outline = Vec::new();
    let quarter = [
        Vec2::new(w, 0.0),
        Vec2::new(w - 0.15, 0.55),
        Vec2::new(w - 0.75, 0.72),
        Vec2::new(w - 1.0, h - 0.2),
        Vec2::new(w - 1.6, h),
        Vec2::new(reach * 0.35, h - 0.25),
    ];
    outline.extend(quarter);
    outline.push(Vec2::new(0.0, h + 0.1));
    outline.extend(quarter.iter().rev().map(|p| Vec2::new(-p.x, p.y)));
    outline.extend(quarter.iter().skip(1).map(|p| Vec2::new(-p.x, -p.y)));
    outline.push(Vec2::new(0.0, -h - 0.1));
    outline.extend(quarter.iter().skip(1).rev().map(|p| Vec2::new(p.x, -p.y)));
    let mesh = extrude(&outline, 0.36, 0.14, 0, Vec2::ZERO);
    mesh.transformed(Transform::from_xyz(0.0, 0.0, -0.17))
}

/// A turned knob on a rose, for doors and drawers.
pub fn knob(b: &mut Build, name: &'static str, surface: Surface, at: Transform, radius: f32) {
    if !b.visuals() {
        return;
    }
    let r = radius;
    let profile = smooth(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(r * 0.95, 0.0),
            Vec2::new(r * 0.95, 0.0),
            Vec2::new(r * 0.92, r * 0.16),
            Vec2::new(r * 0.5, r * 0.3),
            Vec2::new(r * 0.36, r * 0.6),
            Vec2::new(r * 0.4, r * 0.85),
            Vec2::new(r * 0.8, r * 1.1),
            Vec2::new(r, r * 1.5),
            Vec2::new(r * 0.86, r * 1.95),
            Vec2::new(r * 0.45, r * 2.16),
            Vec2::new(0.0, r * 2.2),
        ],
        3,
    );
    b.mesh(name, surface, &turned(&profile, 28), at * out_of_front());
}

/// A butt hinge folded shut: the knuckle with its pin and ball tips, and the two leaves showing as
/// strips. Its length runs along local `Y`.
pub fn hinge(b: &mut Build, name: &'static str, at: Transform, length: f32) {
    if !b.visuals() {
        return;
    }
    let knuckles = 5;
    let pitch = length / knuckles as f32;
    for k in 0..knuckles {
        let y = -length / 2.0 + pitch * k as f32 + 0.02;
        let mesh = cylinder(0.55, pitch - 0.04, 0.06, 16);
        b.mesh(name, BRASS, &mesh, at * Transform::from_xyz(0.0, y, -0.35));
    }
    for end in [-1.0f32, 1.0] {
        let tip = Transform::from_xyz(0.0, end * (length / 2.0 + 0.16), -0.35);
        b.mesh(name, BRASS, &ball(0.36, 12, 8), at * tip);
        let leaf = slab(Vec3::new(0.9, length / 2.0, 0.1), 0.05, 1, Vec2::ZERO, 0);
        b.mesh(
            name,
            BRASS,
            &leaf,
            at * Transform::from_xyz(end * 1.1, 0.0, -0.06),
        );
        for k in [-0.36f32, 0.0, 0.36] {
            let place = Transform::from_xyz(end * 1.35, k * length, -0.15);
            screw(b, name, BRASS, at * place, 0.3);
        }
    }
}

/// A flat bracket or strap with round ends and screws, along local `X`.
pub fn strap(b: &mut Build, name: &'static str, surface: Surface, at: Transform, half: Vec2) {
    if !b.visuals() {
        return;
    }
    let outline = rounded_rect(half, half.y * 0.6, 4);
    let mesh = extrude(&outline, 0.24, 0.07, 0, Vec2::ZERO);
    b.mesh(
        name,
        surface,
        &mesh,
        at * Transform::from_xyz(0.0, 0.0, -0.11),
    );
    for side in [-1.0f32, 1.0] {
        let place = Transform::from_xyz(side * (half.x - half.y), 0.0, -0.22);
        screw(b, name, surface, at * place, half.y * 0.45);
    }
}
