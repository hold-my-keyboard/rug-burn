//! What lies and stands on the bench, and where. The middle is kept free for the car; behind it
//! stand the colourful things, because the camera sees them as soft spots of light.

use super::Kit;
use super::bench::{MAT_TOP, pad, tray};
use super::cores::CORE_PAD;
use super::goods::{
    PAINTS, desk_lamp, jar_lid, nut, organiser, paint_jar, pot, screw, spray_can, spring, tape,
    toolbox,
};
use super::light::WINDOW;
use super::shapes::{Dice, block, cylinder};
use super::tools::{
    brush, hammer, hobby_knife, pencil, pliers, screwdriver, spanner, steel_ruler, tweezers,
};
use crate::mesh::rounded_box;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The three steps of paint jars behind the turntable: lowest and highest corner.
pub const JARS: (Vec3, Vec3) = (Vec3::new(-19.5, 0.0, -39.5), Vec3::new(17.5, 9.5, -27.0));
/// The desk lamp: foot, middle of the shade's opening, and the point it shines at. The game puts
/// its light there. It stands on the other side than the window and fills the shade of the car.
pub const LAMP_FOOT: Vec3 = Vec3::new(-37.0, 0.0, -13.0);
pub const LAMP_HEAD: Vec3 = Vec3::new(-19.0, 21.0, 10.0);
pub const LAMP_TARGET: Vec3 = Vec3::new(-1.0, 2.0, 1.0);

fn at(x: f32, y: f32, z: f32, turn: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn))
}

pub(super) fn add(kit: &mut Kit) {
    behind(kit);
    on_the_mat(kit);
    left(kit);
    right(kit);
    on_the_wall(kit);
}

fn behind(kit: &mut Kit) {
    // Three steps of paint, sorted like a rainbow.
    let wood = Surface::tinted(SurfaceKind::PineRaw, [238, 222, 200]);
    for step in 0..3 {
        let s = step as f32;
        let z = -29.0 - s * 4.0;
        if step > 0 {
            kit.add(
                &block(Vec3::new(37.0, s * 2.5, 4.0), 0.15),
                wood,
                Transform::from_xyz(-1.0, 0.0, z),
            );
        }
        for i in 0..10 {
            let color = PAINTS[(i * 9 / 10 + step * 4) % PAINTS.len()];
            let x = -1.0 + (i as f32 - 4.5) * 3.62;
            if step == 0 && (i == 3 || i == 8) {
                continue;
            }
            kit.place(
                &paint_jar(color, false),
                at(x, s * 2.5, z, i as f32 * 1.7 + s),
            );
        }
    }
    kit.place(
        &organiser(
            5,
            6,
            &[PAINTS[4], PAINTS[2], PAINTS[8], PAINTS[1], PAINTS[5]],
        ),
        at(-36.0, 0.0, -48.0, 0.06),
    );
    for (x, z, color) in [
        (-15.5, -48.0, PAINTS[1]),
        (-9.0, -50.5, PAINTS[4]),
        (-3.0, -47.8, PAINTS[8]),
        (3.2, -50.0, PAINTS[7]),
    ] {
        kit.place(&spray_can(color), at(x, 0.0, z, x));
    }
    kit.place(
        &toolbox([30, 98, 118], Vec3::new(34.0, 14.0, 16.0)),
        at(27.0, 0.0, -46.0, -0.10),
    );
    // Brushes and pencils in a pot, blue tape beside it.
    let glaze = Surface::tinted(SurfaceKind::EnamelMetal, [236, 232, 220]);
    kit.place(&pot(glaze, 4.0, 9.0), at(-27.0, 0.0, -29.0, 0.0));
    for i in 0..7 {
        let around = i as f32 / 7.0 * TAU + 0.4;
        let lean = Quat::from_rotation_y(around) * Quat::from_rotation_z(FRAC_PI_2 - 0.17);
        let foot = Vec3::new(-27.0, 0.6, -29.0) - Quat::from_rotation_y(around) * Vec3::X * 1.6;
        let place = Transform::from_translation(foot).with_rotation(lean);
        if i % 3 == 2 {
            kit.place(&pencil(PAINTS[2], 16.5 + i as f32 * 0.3), place);
        } else {
            let color = PAINTS[(i * 4 + 1) % PAINTS.len()];
            kit.place(&brush([32, 32, 38], color, 17.0 + i as f32 * 0.4), place);
        }
    }
    kit.place(&tape([64, 132, 206], 4.6, 2.5), at(23.0, 0.0, -28.5, 0.0));
    kit.place(&tape([226, 204, 150], 4.2, 1.9), at(22.6, 2.5, -28.9, 1.0));
}

fn on_the_mat(kit: &mut Kit) {
    let y = MAT_TOP;
    let mut dice = Dice::new(5);
    // The motor's pad, and a tray for the motors that are not in use.
    pad(kit, Vec3::new(CORE_PAD.x, y, CORE_PAD.z), 3.0);
    // A dish of screws, and the ones that missed it.
    let dish = Vec3::new(-15.6, y, 6.4);
    kit.place(
        &pot(SurfaceKind::BrushedSteel.into(), 3.1, 1.2),
        Transform::from_translation(dish),
    );
    let lay = |kit: &mut Kit, thing: &Kit, at: Vec3, dice: &mut Dice, thick: f32| {
        let turn = Quat::from_rotation_y(dice.between(0.0, TAU));
        let flat = Quat::from_rotation_z(FRAC_PI_2 + dice.between(-0.12, 0.05));
        kit.place(
            thing,
            Transform::from_translation(at + Vec3::Y * thick).with_rotation(turn * flat),
        );
    };
    for _ in 0..26 {
        let angle = dice.between(0.0, TAU);
        let r = dice.roll().sqrt() * 1.9;
        let spot = dish + Vec3::new(angle.cos() * r, 0.52 + dice.roll() * 0.4, angle.sin() * r);
        let one = screw(dice.between(0.9, 1.5));
        lay(kit, &one, spot, &mut dice, 0.22);
    }
    for (x, z) in [
        (-10.6, 9.8),
        (-9.2, 12.0),
        (-13.0, 11.6),
        (8.9, 13.2),
        (-11.8, -9.2),
    ] {
        let one = screw(dice.between(1.1, 1.7));
        lay(kit, &one, Vec3::new(x, y, z), &mut dice, 0.24);
    }
    for (x, z, size) in [
        (-10.2, 11.1, 0.8),
        (-7.6, 13.4, 0.62),
        (9.9, 12.2, 0.8),
        (11.6, -7.4, 1.0),
        (-12.6, -7.7, 0.8),
    ] {
        kit.place(&nut(size), at(x, y, z, x * z));
    }
    kit.add(
        &spring(0.42, 2.6, 9.0),
        Surface::from(SurfaceKind::Chrome),
        at(9.4, y, -11.4, 0.7),
    );
    kit.place(&tweezers(), at(-18.4, y, 13.0, 0.35));
    kit.place(&hobby_knife(), at(-19.8, y, -3.4, 1.15));
    // Orange was used last: open pot, brush across its lid.
    kit.place(&paint_jar(PAINTS[1], true), at(17.2, y, -8.6, 0.0));
    kit.place(&jar_lid(PAINTS[1]), at(14.2, y, -11.0, 0.8));
    kit.place(
        &brush([38, 70, 140], PAINTS[1], 16.0),
        Transform::from_xyz(22.6, y + 0.1, -11.6)
            .with_rotation(Quat::from_rotation_y(PI - 0.10) * Quat::from_rotation_z(0.072)),
    );
    kit.place(&steel_ruler(30), at(-14.5, 0.0, -16.6, 0.02));
}

fn left(kit: &mut Kit) {
    kit.place(
        &desk_lamp(
            [214, 74, 48],
            LAMP_HEAD - LAMP_FOOT,
            LAMP_TARGET - LAMP_FOOT,
        ),
        Transform::from_translation(LAMP_FOOT),
    );
    // A drawing somebody started, held down by a pencil.
    let paper = Surface::from(SurfaceKind::PaperSheet);
    for (x, z, turn) in [(-37.0, 14.5, 0.12), (-38.2, 13.4, -0.06)] {
        kit.add(
            &rounded_box(Vec3::new(10.5, 0.012, 14.8), 0.0, 1),
            paper,
            at(x, 0.02 + turn * 0.1 + 0.01, z, turn),
        );
    }
    kit.place(&pencil(PAINTS[0], 17.0), at(-45.0, 0.05, 17.0, 0.7));
    kit.place(&pliers([206, 60, 44]), at(-32.0, 0.0, 33.0, 0.5));
    let card = Surface::from(SurfaceKind::Cardboard);
    for (x, y, z, size, turn) in [
        (-74.0, 0.0, -43.0, Vec3::new(30.0, 17.0, 24.0), 0.08),
        (-72.0, 17.0, -44.0, Vec3::new(24.0, 11.0, 19.0), -0.10),
        (-98.0, 0.0, -38.0, Vec3::new(20.0, 26.0, 24.0), 0.0),
    ] {
        kit.add(&block(size, 0.25), card, at(x, y, z, turn));
        // The tape along the top seam.
        kit.add(
            &rounded_box(Vec3::new(size.x / 2.0 + 0.03, 0.02, 2.4), 0.0, 1),
            Surface::tinted(SurfaceKind::PaperEdge, [206, 172, 120]),
            at(x, y + size.y + 0.01, z, turn),
        );
    }
    let books = [
        ([34, 74, 120], Vec3::new(21.0, 3.0, 15.0), 0.05),
        ([206, 150, 40], Vec3::new(19.0, 2.4, 14.0), -0.08),
        ([150, 40, 44], Vec3::new(20.0, 3.6, 14.5), 0.12),
    ];
    let mut y = 0.0;
    for (color, size, turn) in books {
        let place = at(-68.0, y, -14.0, turn + 0.3);
        kit.add(
            &block(size - Vec3::new(0.6, 0.5, 0.6), 0.05),
            Surface::from(SurfaceKind::PaperEdge),
            place * Transform::from_xyz(0.0, 0.25, 0.0),
        );
        for side in [0.0, size.y - 0.28] {
            kit.add(
                &block(Vec3::new(size.x, 0.28, size.z), 0.08),
                Surface::tinted(SurfaceKind::BookCover, color),
                place * Transform::from_xyz(0.0, side, 0.0),
            );
        }
        kit.add(
            &block(Vec3::new(size.x, size.y, 0.3), 0.1),
            Surface::tinted(SurfaceKind::BookCover, color),
            place * Transform::from_xyz(0.0, 0.0, size.z / 2.0 - 0.1),
        );
        y += size.y;
    }
}

fn right(kit: &mut Kit) {
    for (color, length, thick, x, z, turn) in [
        (PAINTS[0], 17.0, 1.15, 27.0, 13.0, 1.72),
        (PAINTS[2], 14.0, 0.9, 30.6, 12.0, 1.62),
        (PAINTS[5], 11.5, 0.72, 33.6, 11.0, 1.50),
    ] {
        kit.place(&screwdriver(color, length, thick), at(x, 0.0, z, turn));
    }
    kit.place(&spanner(13.0), at(38.0, 0.0, 9.0, 1.4));
    // A sorted tray of nuts and screws.
    let pine = Surface::tinted(SurfaceKind::PineRaw, [226, 204, 170]);
    let place = at(41.0, 0.0, -14.0, -0.12);
    tray(kit, Vec3::new(20.0, 2.2, 14.0), pine, place);
    for x in [-3.2, 3.2] {
        kit.add(
            &block(Vec3::new(0.35, 2.0, 13.4), 0.08),
            pine,
            place * Transform::from_xyz(x, 0.1, 0.0),
        );
    }
    let mut dice = Dice::new(21);
    for i in 0..60 {
        let cell = i % 3;
        let spot = place
            * Transform::from_xyz(
                (cell as f32 - 1.0) * 6.4 + dice.between(-2.0, 2.0),
                0.4 + dice.roll() * 0.7,
                dice.between(-5.4, 5.4),
            )
            .with_rotation(Quat::from_rotation_y(dice.between(0.0, TAU)));
        if cell == 1 {
            kit.place(&nut(0.9), spot);
        } else {
            let flat =
                Transform::from_xyz(0.0, 0.22, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
            kit.place(&screw(if cell == 0 { 2.0 } else { 1.3 }), spot * flat);
        }
    }
    // A small cactus on the window sill, where its shadow is in nobody's way.
    let sill = Vec3::new(65.6, WINDOW.center.y - WINDOW.half.y, 46.0);
    kit.place(
        &pot(
            Surface::tinted(SurfaceKind::EnamelMetal, [196, 98, 62]),
            4.2,
            6.5,
        ),
        Transform::from_translation(sill),
    );
    let green = Surface::tinted(SurfaceKind::ColorPlastic, [70, 128, 62]);
    let body = rounded_box(Vec3::new(2.5, 4.6, 2.5), 2.4, 8);
    kit.add(
        &body,
        green,
        Transform::from_translation(sill + Vec3::Y * 9.6),
    );
    for i in 0..10 {
        let turn = Quat::from_rotation_y(i as f32 / 10.0 * TAU);
        kit.add(
            &rounded_box(Vec3::new(0.28, 3.7, 0.24), 0.2, 2),
            green,
            Transform::from_translation(sill + Vec3::Y * 9.6 + turn * Vec3::X * 2.45)
                .with_rotation(turn),
        );
    }
    kit.add(
        &cylinder(3.8, 0.4, 0.1, 24),
        Surface::tinted(SurfaceKind::Cardboard, [96, 66, 48]),
        Transform::from_translation(sill + Vec3::Y * 5.6),
    );
}

fn on_the_wall(kit: &mut Kit) {
    let z = -58.9;
    // Flat things turned up against the board, then hung by their heads.
    let hung = |x: f32, y: f32| {
        Transform::from_xyz(x, y, z)
            .with_rotation(Quat::from_rotation_z(-FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2))
    };
    for (i, length) in [22.0, 19.0, 16.5, 14.0, 12.0].into_iter().enumerate() {
        kit.place(&spanner(length), hung(-66.0 + i as f32 * 5.2, 44.0));
    }
    kit.place(&hammer(), {
        Transform::from_xyz(6.0, 18.0, z)
            .with_rotation(Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2))
    });
    kit.place(&pliers([30, 110, 170]), hung(14.0, 34.0));
    kit.place(&pliers([206, 160, 40]), hung(21.0, 34.0));
    for (i, color) in [PAINTS[3], PAINTS[0], PAINTS[2], PAINTS[5]]
        .into_iter()
        .enumerate()
    {
        kit.place(
            &screwdriver(color, 20.0 - i as f32 * 2.0, 1.2),
            hung(-34.0 + i as f32 * 5.0, 42.0),
        );
    }
}
