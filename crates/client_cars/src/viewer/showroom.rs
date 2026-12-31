//! The scene of our reference render, `showroom.blend`: the same eight cars on the same spots in the same
//! colours, seen by the same camera. Take it at 2560 x 1080 and lay it next to the reference.

use super::studio::Studio;
use crate::vehicles::VehicleModel;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Shell, place on the floor (x, z), turn in degrees and paint.
const CARS: [(Shell, Vec2, f32, [u8; 3]); 8] = [
    (
        Shell::Brickhouse,
        Vec2::new(0.4, -4.6),
        -28.0,
        [196, 29, 34],
    ),
    (Shell::Dustmite, Vec2::new(-6.4, -6.0), 24.0, [249, 173, 39]),
    (Shell::Zipline, Vec2::new(6.6, -6.4), -40.0, [0, 173, 188]),
    (Shell::BigGulch, Vec2::new(-7.4, 4.4), 22.0, [29, 89, 196]),
    (Shell::Thimble, Vec2::new(0.6, 6.2), 14.0, [111, 129, 63]),
    (Shell::Forkful, Vec2::new(8.4, 3.6), -26.0, [243, 188, 25]),
    (Shell::Longhaul, Vec2::new(-5.0, 18.0), 30.0, [89, 33, 124]),
    (Shell::Skiff, Vec2::new(8.6, 14.5), -24.0, [231, 234, 236]),
];

const EYE: Vec3 = Vec3::new(-3.4, 5.6, -23.5);
const FACING: Quat = Quat::from_xyzw(-0.00671, -0.99322, -0.0879, 0.0758);
/// Half of the horizontal field of view, as a tangent.
const HALF_WIDTH: f32 = 0.5806;
/// Distance of the sharp plane.
const FOCUS: f32 = 18.1;

/// Glossy metallic paint without stripes, numbers or scratches.
fn plain(base: [u8; 3]) -> PaintJob {
    PaintJob {
        base,
        flake: 140,
        roughness: 76,
        clearcoat: 255,
        weathering: 0,
        stripes: default(),
        decals: default(),
        ..default()
    }
}

/// `--scene viewer --model showroom --size 2560x1080 --rt reference`
pub fn show(mut studio: Studio) {
    studio.build(Transform::IDENTITY);
    let size = studio.args.output_size().as_vec2();
    let view_angle = 2.0 * (HALF_WIDTH * size.y / size.x).atan();
    let eye = Transform::from_translation(EYE).with_rotation(FACING);
    studio.aim(eye, view_angle, EYE + eye.forward() * FOCUS, 0.0);
    for (shell, place, turn, base) in CARS {
        let mut build = Loadout::stock(shell);
        build.paint = plain(base);
        studio.commands.spawn((
            VehicleModel(build),
            Transform::from_xyz(place.x, 0.0, place.y)
                .with_rotation(Quat::from_rotation_y(turn.to_radians())),
        ));
    }
}
