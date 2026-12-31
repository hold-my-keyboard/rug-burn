//! The viewer scenes about vehicles.

use super::studio::{Studio, Turntable};
use super::{AddViewerScene, scene_details};
use crate::vehicles::{Headlights, VehicleModel, Wreck};
use asset_gen::prelude::*;
use asset_gen::wheels::same_name;
use bevy::prelude::*;
use client_base::cli::Args;
use core_sim::prelude::*;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use render_rt::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Room for the weapon above the body.
const HEADROOM: f32 = 1.0;
/// Where the camera stands for a single car: front left, a little above.
const THREE_QUARTERS: Vec3 = Vec3::new(-0.75, 0.34, 1.0);

/// Every colour a random car can have: strong toy colours with a second one that suits them.
const PAINTS: [([u8; 3], [u8; 3]); 8] = [
    ([206, 32, 28], [246, 240, 226]),
    ([22, 78, 176], [250, 196, 28]),
    ([244, 172, 20], [28, 30, 34]),
    ([34, 128, 74], [240, 236, 220]),
    ([232, 98, 22], [24, 60, 112]),
    ([242, 240, 232], [200, 32, 40]),
    ([98, 48, 142], [120, 226, 200]),
    ([26, 30, 36], [255, 96, 36]),
];

fn random_build(shell: Shell, seed: u64) -> Loadout {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut build = Loadout::stock(shell);
    let wheels: Vec<_> = Drivetrain::ALL
        .into_iter()
        .filter(|d| d.fits(shell))
        .collect();
    let items: Vec<_> = SecondaryWeapon::ALL
        .into_iter()
        .filter(|s| s.fits(shell))
        .collect();
    build.drivetrain = *wheels.choose(&mut rng).unwrap_or(&build.drivetrain);
    build.primary = *PrimaryWeapon::ALL
        .choose(&mut rng)
        .unwrap_or(&build.primary);
    build.secondary = *items.choose(&mut rng).unwrap_or(&build.secondary);
    build.paint = paint(rng.random_range(0..PAINTS.len()), rng.random_range(1..99));
    build
}

fn paint(index: usize, number: u8) -> PaintJob {
    let (base, accent) = PAINTS[index % PAINTS.len()];
    PaintJob {
        base,
        accent,
        number,
        ..default()
    }
}

/// The words after the name of the scene.
fn words(args: &Args) -> Vec<&str> {
    scene_details(args)
        .split(',')
        .chain(args.shell.map(Shell::slug))
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .collect()
}

/// What a car on show is going through: any of these words next to its parts.
const MOODS: [&str; 5] = ["lights", "hurt", "wreck", "shield", "flat"];

/// Gives a display car the state its words ask for.
fn put_in_mood(car: &mut EntityCommands, args: &Args) {
    for word in words(args) {
        match word {
            "lights" => {
                car.insert(Headlights::On);
            }
            "hurt" => {
                let mut parts = Parts {
                    integrity: [0.35; PartId::COUNT],
                    ..default()
                };
                parts.lose(PartId::FrontBumper);
                let health = Health {
                    current: 24.0,
                    max: 100.0,
                };
                car.insert((parts, health));
            }
            "wreck" => {
                let gone = Health {
                    current: 0.0,
                    max: 1.0,
                };
                car.insert((Wreck::on_show(), gone));
            }
            "shield" => {
                car.insert(Status {
                    shielded: 1e6,
                    ..default()
                });
            }
            "flat" => {
                car.insert(Status {
                    popped: 0b0101,
                    ..default()
                });
            }
            _ => {}
        }
    }
}

/// The build named on the command line: `<shell>,<drivetrain>,<primary>,<secondary>`, all optional, in
/// any order and any spelling.
fn requested(args: &Args) -> Loadout {
    let words = words(args);
    let seed = args.seed.unwrap_or(0);
    let named = |name: &str| words.iter().any(|w| same_name(w, name));
    let shell = Shell::ALL.into_iter().find(|s| named(s.slug()));
    let mut build = match shell {
        Some(shell) if args.seed.is_none() => Loadout::stock(shell),
        Some(shell) => random_build(shell, seed),
        None => random_build(Shell::ALL[seed as usize % Shell::ALL.len()], seed),
    };
    let wheels = Drivetrain::ALL
        .into_iter()
        .find(|d| named(&format!("{d:?}")));
    build.drivetrain = wheels.unwrap_or(build.drivetrain);
    let primary = PrimaryWeapon::ALL.into_iter().find(|p| named(p.slug()));
    build.primary = primary.unwrap_or(build.primary);
    let secondary = SecondaryWeapon::ALL.into_iter().find(|s| named(s.slug()));
    build.secondary = secondary.unwrap_or(build.secondary);
    for word in words {
        let known = [
            shell.map(|s| s.slug().to_owned()),
            wheels.map(|d| format!("{d:?}")),
            primary.map(|p| p.slug().to_owned()),
            secondary.map(|s| s.slug().to_owned()),
        ];
        let part = known.iter().flatten().any(|k| same_name(k, word));
        if !part && !MOODS.contains(&word) {
            warn!("the viewer does not know `{word}`");
        }
    }
    build
}

/// The box a build fits in, standing on the ground at the origin.
fn room(shell: Shell) -> (Vec3, Vec3) {
    let size = shell.spec().size;
    let half = Vec3::new(size.x, 0.0, size.z) / 2.0;
    (-half, half + Vec3::Y * (size.y + HEADROOM))
}

/// One complete vehicle on the turntable.
fn show_build(mut studio: Studio) {
    let build = requested(&studio.args);
    let (lo, hi) = room(build.shell);
    info!(
        "{}: {:?}, {:?}, {:?}",
        build.shell.spec().name,
        build.drivetrain,
        build.primary,
        build.secondary
    );
    studio.set(lo, hi, THREE_QUARTERS);
    let Studio { commands, args, .. } = &mut studio;
    let mut car = commands.spawn((
        Turntable,
        VehicleModel(build),
        // The camera stands at +Z, the front of a car is at -Z.
        Transform::from_rotation(Quat::from_rotation_y(PI)),
    ));
    put_in_mood(&mut car, args);
}

/// The same vehicle from the front, from behind, from above and from below, for finding faults.
fn show_sheet(mut studio: Studio) {
    let build = requested(&studio.args);
    let size = build.shell.spec().size;
    let height = size.y + HEADROOM;
    let (across, up) = (size.x.max(size.z) * 0.62, size.z.max(height) * 0.62);
    let turns = [
        (-across, up, Quat::from_rotation_y(PI + 0.7), 0.18),
        (across, up, Quat::from_rotation_y(0.7), 0.18),
        (-across, -up, Quat::from_rotation_y(FRAC_PI_2), FRAC_PI_2),
        (across, -up, Quat::from_rotation_y(FRAC_PI_2), -FRAC_PI_2),
    ];
    let reach = Vec3::new(across * 2.0, up * 1.9, 0.5);
    let middle = Vec3::Y * up * 2.2;
    studio.set(middle - reach, middle + reach, Vec3::Z);
    for (x, y, facing, tilt) in turns {
        let turn = Quat::from_rotation_x(tilt) * facing;
        let center = Vec3::Y * height * 0.45;
        let Studio { commands, args, .. } = &mut studio;
        let mut car = commands.spawn((
            VehicleModel(build.clone()),
            Transform {
                translation: middle + Vec3::new(x, y, 0.0) - turn * center,
                rotation: turn,
                ..default()
            },
        ));
        put_in_mood(&mut car, args);
    }
}

/// All shells side by side, one column per class.
fn show_lineup(mut studio: Studio) {
    let (step, depth) = (6.4, 9.6);
    let mut place = 0;
    for (column, class) in VehicleClass::ALL.into_iter().enumerate() {
        for (row, shell) in class.shells().into_iter().enumerate() {
            let mut build = Loadout::stock(shell);
            build.paint = paint(place, 7 * place as u8 + 11);
            place += 1;
            let at = Vec3::new(
                (column as f32 - 2.5) * step,
                0.0,
                (0.5 - row as f32) * depth,
            );
            studio.commands.spawn((
                VehicleModel(build),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(PI - 0.55)),
            ));
        }
    }
    let reach = Vec3::new(step * 2.8, 0.0, depth * 0.62);
    studio.set(-reach, reach + Vec3::Y * 3.0, Vec3::new(-0.12, 0.5, 1.0));
}

/// A model file without wheels or weapons, as Blender wrote it, or running gear made by code
/// (`wheels:big_gulch:knobby`).
fn show_file(mut studio: Studio) {
    let Some(name) = studio.args.model.clone() else {
        return;
    };
    let path = asset_gen::assets_dir().join("models").join(&name);
    let made = asset_gen::wheels::preview(&name);
    let model = match made.map_or_else(|| load_glb(&path), Ok) {
        Ok(model) => model,
        Err(error) => {
            error!("{error}");
            return;
        }
    };
    let (lo, hi) = model.bounds().unwrap_or((Vec3::NEG_ONE, Vec3::ONE));
    let triangles = model.triangle_count(0);
    info!("{name}: {lo} to {hi}, {triangles} triangles");
    studio.set(lo, hi, THREE_QUARTERS);
    let job = PaintJob::default();
    let table = studio
        .commands
        .spawn((
            Turntable,
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            Visibility::default(),
        ))
        .id();
    for (index, node) in model.nodes.iter().enumerate() {
        for primitive in node.lods.first().into_iter().flatten() {
            let surface = studio.surfaces.paint(primitive.surface, &job, hi - lo);
            let mesh = studio
                .meshes
                .add(primitive.mesh.mesh(primitive.surface.kind));
            studio.commands.spawn((
                Name::new(node.name.clone()),
                ChildOf(table),
                visual(mesh, &surface),
                model.global(index),
            ));
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_viewer_scene("build", show_build)
        .add_viewer_scene("sheet", show_sheet)
        .add_viewer_scene("lineup", show_lineup)
        .add_viewer_scene("file", show_file)
        .add_viewer_scene("wheels", show_file);
}

#[cfg(test)]
mod tests {
    use super::*;
    use argh::FromArgs;

    #[test]
    fn a_build_may_be_spelled_in_any_way() {
        for name in ["big_gulch,treads,emp_shock", "BigGulch, TREADS, emp-shock"] {
            let model = format!("build:{name}");
            let args = Args::from_args(&["rug_burn"], &["--model", &model]).unwrap();
            let build = requested(&args);
            assert_eq!(build.shell, Shell::BigGulch, "{name}");
            assert_eq!(build.drivetrain, Drivetrain::Treads, "{name}");
            assert_eq!(build.secondary, SecondaryWeapon::EmpShock, "{name}");
        }
    }

    #[test]
    fn random_builds_always_fit_together() {
        for shell in Shell::ALL {
            for seed in 0..40 {
                let build = random_build(shell, seed);
                assert!(build.drivetrain.fits(shell) && build.secondary.fits(shell));
            }
        }
    }
}
