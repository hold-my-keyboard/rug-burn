//! The wind-up robot.

use super::{at, plastic, v};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::Rng;
use crate::toys::geom::poly::{arc, circle, rounded_rect, stadium};
use crate::toys::geom::shapes::{cylinder, dome, extrude, sphere, torus, tube};
use crate::toys::toy::Toy;
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// A robot of plastic and tin, 18 high with its antenna.
pub fn robot(seed: u32, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Brick, 34.0).tough(90.0);
    let ground = GroundSurface::HardPlastic;
    let mut block = |center: Vec3, half: Vec3| {
        toy.solid(
            SolidShape::Box { half },
            Transform::from_translation(center),
            ground,
        );
    };
    block(Vec3::new(0.0, 0.75, -0.3), Vec3::new(3.6, 0.75, 2.1));
    block(Vec3::new(0.0, 2.9, 0.0), Vec3::new(2.9, 1.6, 1.0));
    block(Vec3::new(0.0, 8.0, 0.0), Vec3::new(3.7, 3.8, 2.3));
    block(Vec3::new(0.0, 14.1, 0.0), Vec3::new(2.6, 1.8, 2.0));
    for side in [-1.0, 1.0] {
        block(Vec3::new(side * 5.0, 8.2, -0.4), Vec3::new(0.95, 3.2, 1.4));
    }
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0x0B07);
    let sets = [
        [[38, 148, 160], [240, 132, 40], [250, 214, 70]],
        [[204, 54, 48], [236, 226, 206], [70, 160, 210]],
        [[126, 150, 62], [226, 196, 60], [214, 70, 50]],
        [[92, 88, 150], [244, 170, 60], [90, 210, 190]],
    ];
    let [body, limb, light] = sets[seed as usize % sets.len()];
    let [mut shell, mut limbs, mut metal, mut dark, mut glow] =
        [(); 5].map(|()| MeshData::default());

    // Feet with treads, legs with rubber bellows.
    let lying = Quat::from_rotation_x(FRAC_PI_2);
    let foot = rounded_box(Vec3::new(1.55, 0.62, 2.1), 0.32, 3);
    let sole = rounded_box(Vec3::new(1.45, 0.18, 2.0), 0.10, 1);
    let rib = rounded_box(Vec3::new(1.52, 0.09, 0.14), 0.05, 1);
    let bellow = torus(0.72, 0.26, 18, 6);
    let core = cylinder(0.74, 3.4, 0.05, 20);
    for side in [-1.0, 1.0] {
        limbs.append(&foot, at(side * 1.95, 0.80, -0.3));
        dark.append(&sole, at(side * 1.95, 0.20, -0.3));
        for k in 0..6 {
            dark.append(&rib, at(side * 1.95, 0.09, -2.05 + k as f32 * 0.70));
        }
        dark.append(&core, at(side * 1.95, 1.2, 0.0));
        for k in 0..7 {
            dark.append(&bellow, at(side * 1.95, 1.62 + k as f32 * 0.42, 0.0));
        }
    }
    shell.append(
        &rounded_box(Vec3::new(3.0, 0.55, 1.75), 0.28, 3),
        at(0.0, 4.85, 0.0),
    );

    // Body with a sunk front: a frame around a panel with a dial, lamps and a grille.
    let outline = rounded_rect(v(-3.7, -3.2), v(3.7, 3.2), 0.75, 6);
    let mut hole = rounded_rect(v(-2.9, -2.45), v(2.9, 2.45), 0.45, 5);
    hole.reverse();
    let frame = extrude(&outline, &[hole], 1.85, 2.35, 0.16, 0.0, 3);
    let rest = extrude(&outline, &[], -2.35, 1.95, 0.0, 0.45, 4);
    // The drawings look at their front: `x` right, `y` up, thickness towards the viewer, which is `-Z`.
    let front = Quat::from_rotation_y(PI);
    let middle = at(0.0, 8.35, 0.0).with_rotation(front);
    shell.append(&frame, middle);
    shell.append(&rest, middle);
    let on_panel = |x: f32, y: f32| middle * at(x, y, 1.93);
    let turned = Quat::from_rotation_x(FRAC_PI_2);
    let ring = tube(1.25, 1.02, 0.30, 0.07, 36);
    metal.append(&ring, on_panel(-1.35, 0.95).with_rotation(front * turned));
    let dial = cylinder(1.06, 0.10, 0.0, 36);
    let mut faces = dial.transformed(on_panel(-1.35, 0.95).with_rotation(front * turned));
    let needle = extrude(&stadium(0.42, 0.055, 3), &[], 0.08, 0.16, 0.0, 0.0, 1);
    let lean = Quat::from_rotation_z(rng.range(0.4, 2.6));
    dark.append(
        &needle,
        on_panel(-1.35, 0.95) * Transform::from_rotation(lean) * at(0.30, 0.0, 0.0),
    );
    for k in 0..9 {
        let a = PI * (-0.15 + 1.3 * k as f32 / 8.0);
        let tick = extrude(&stadium(0.10, 0.03, 2), &[], 0.08, 0.13, 0.0, 0.0, 1);
        let place = on_panel(-1.35, 0.95) * Transform::from_rotation(Quat::from_rotation_z(a));
        dark.append(&tick, place * at(0.84, 0.0, 0.0));
    }
    let lamp = dome(0.40, 0.34, 20);
    let seat = tube(0.54, 0.36, 0.20, 0.05, 24);
    for k in 0..3 {
        let place = on_panel(0.75 + k as f32 * 0.0, 1.55 - k as f32 * 1.12);
        let place = Transform {
            rotation: front * turned,
            ..place
        };
        metal.append(&seat, place);
        let out = if k == 1 { &mut limbs } else { &mut glow };
        out.append(&lamp, place * at(0.0, 0.05, 0.0));
        let key = rounded_box(Vec3::new(0.42, 0.24, 0.16), 0.08, 1);
        let more = on_panel(2.05, 1.55 - k as f32 * 1.12);
        faces.append(&key, more * at(0.0, 0.0, 0.10));
    }
    for k in 0..5 {
        let slot = extrude(&stadium(0.95, 0.10, 4), &[], 0.0, 0.10, 0.03, 0.0, 1);
        dark.append(&slot, on_panel(-1.35, -0.85 - k as f32 * 0.30));
    }
    // Rivets around the front.
    let rivet = dome(0.13, 0.08, 10);
    for (x, y) in [
        (-3.3, 2.8),
        (0.0, 2.82),
        (3.3, 2.8),
        (-3.3, -2.8),
        (0.0, -2.82),
        (3.3, -2.8),
    ] {
        let place = middle * at(x, y, 2.34);
        metal.append(
            &rivet,
            Transform {
                rotation: front * turned,
                ..place
            },
        );
    }

    // Shoulders, arms with elbows, claws.
    let sideways = Quat::from_rotation_z(-FRAC_PI_2);
    let shoulder = cylinder(0.95, 0.9, 0.18, 28);
    let joint = sphere(0.88, 24);
    let ring = torus(0.52, 0.17, 16, 6);
    let cuff = cylinder(0.86, 0.95, 0.16, 26);
    let claw = {
        let mut ring = arc(Vec2::ZERO, 0.98, -0.30, 2.25, 14);
        ring.extend(arc(v(0.05, 0.04), 0.58, 2.10, -0.45, 12));
        extrude(&ring, &[], -0.24, 0.24, 0.07, 0.07, 2)
    };
    for side in [-1.0, 1.0] {
        let turn = if side > 0.0 {
            sideways
        } else {
            sideways.inverse()
        };
        metal.append(&shoulder, at(side * 3.55, 10.2, 0.0).with_rotation(turn));
        limbs.append(&joint, at(side * 5.0, 10.2, 0.0));
        let bend = rng.range(0.05, 0.45);
        let down = at(side * 5.0, 10.2, 0.0).with_rotation(Quat::from_rotation_x(bend));
        dark.append(&cylinder(0.50, 2.6, 0.0, 18), down * at(0.0, -2.9, 0.0));
        for k in 0..6 {
            dark.append(&ring, down * at(0.0, -0.98 - k as f32 * 0.32, 0.0));
        }
        let elbow = down * at(0.0, -3.25, 0.0);
        let fore = elbow * Transform::from_rotation(Quat::from_rotation_x(0.35));
        limbs.append(&sphere(0.74, 20), elbow);
        limbs.append(&cuff, fore * at(0.0, -1.75, 0.0));
        let hand = fore * at(0.0, -2.55, 0.0);
        for flip in [0.0, PI] {
            let half = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2 + flip));
            metal.append(
                &claw,
                hand * half * Transform::from_rotation(Quat::from_rotation_z(-2.0)),
            );
        }
        metal.append(&cylinder(0.30, 0.9, 0.05, 16), fore * at(0.0, -2.2, 0.0));
    }

    // Neck and head with lamp eyes, a grille and an antenna.
    dark.append(&cylinder(0.95, 1.2, 0.0, 24), at(0.0, 11.4, 0.0));
    for k in 0..3 {
        dark.append(
            &torus(0.95, 0.17, 22, 6),
            at(0.0, 11.75 + k as f32 * 0.32, 0.0),
        );
    }
    let head = rounded_box(Vec3::new(2.6, 1.75, 2.0), 0.55, 4);
    shell.append(&head, at(0.0, 14.15, 0.0));
    let socket = tube(0.86, 0.60, 0.42, 0.10, 30);
    let eye = dome(0.62, 0.42, 26);
    for side in [-1.0, 1.0] {
        let place = at(side * 1.12, 14.55, -1.92).with_rotation(front * turned);
        metal.append(&socket, place);
        glow.append(&eye, place * at(0.0, 0.04, 0.0));
        let turn = if side > 0.0 {
            sideways
        } else {
            sideways.inverse()
        };
        let ear = cylinder(0.62, 0.42, 0.12, 24);
        limbs.append(&ear, at(side * 2.55, 14.2, 0.0).with_rotation(turn));
        metal.append(
            &cylinder(0.26, 0.30, 0.10, 16),
            at(side * 2.94, 14.2, 0.0).with_rotation(turn),
        );
    }
    let mouth = rounded_rect(v(-1.35, -0.32), v(1.35, 0.32), 0.14, 3);
    metal.append(
        &extrude(&mouth, &[], 0.0, 0.16, 0.05, 0.0, 2),
        at(0.0, 13.15, -1.94).with_rotation(front),
    );
    for k in 0..7 {
        let bar = extrude(&stadium(0.20, 0.055, 3), &[], 0.10, 0.20, 0.0, 0.0, 1);
        let upright = Quat::from_rotation_z(FRAC_PI_2);
        let place =
            at(0.0, 13.15, -1.94).with_rotation(front) * at(-1.05 + k as f32 * 0.35, 0.0, 0.0);
        dark.append(&bar, place * Transform::from_rotation(upright));
    }
    metal.append(&cylinder(0.48, 0.24, 0.08, 20), at(0.0, 15.82, 0.0));
    metal.append(&cylinder(0.09, 1.75, 0.0, 10), at(0.0, 15.9, 0.0));
    glow.append(&sphere(0.34, 20), at(0.0, 17.72, 0.0));

    // The key on its back, which never stops being fun.
    let back = Quat::from_rotation_x(FRAC_PI_2);
    metal.append(
        &cylinder(0.24, 1.5, 0.05, 14),
        at(0.0, 8.6, 2.2).with_rotation(back),
    );
    let mut wing = circle(Vec2::ZERO, 0.62, 24);
    wing.reverse();
    let grip = [-0.95, 0.95].map(|x| circle(v(x, 0.0), 1.02, 30));
    let mut wing_mesh = MeshData::default();
    for ring in &grip {
        let center = ring.iter().sum::<Vec2>() / ring.len() as f32;
        let hole: Vec<Vec2> = wing.iter().map(|p| *p + center).collect();
        wing_mesh.append(
            &extrude(ring, &[hole], -0.13, 0.13, 0.05, 0.05, 2),
            Transform::IDENTITY,
        );
    }
    let turn = Quat::from_rotation_z(rng.range(0.0, PI)) * Quat::from_rotation_y(FRAC_PI_2);
    let lie = Quat::from_rotation_y(-FRAC_PI_2);
    metal.append(
        &wing_mesh,
        at(0.0, 8.6, 3.95).with_rotation(turn * lie * lying * lie),
    );

    toy.part("body", shell, plastic(body));
    toy.part("limbs", limbs, plastic(limb));
    toy.part("metal", metal, SurfaceKind::BrushedSteel);
    toy.part("rubber", dark, SurfaceKind::BlackPlastic);
    toy.part("dials", faces, plastic([240, 236, 222]));
    toy.part(
        "lamps",
        glow,
        Surface::tinted(SurfaceKind::GlowPlastic, light),
    );
    toy
}
