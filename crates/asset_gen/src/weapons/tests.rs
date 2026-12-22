//! What the weapon models have to keep.

use super::*;
use core_sim::combat::muzzle;
use core_sim::shells::Shell;
use core_sim::vehicle::{SlotId, Turret, Vehicle};

#[test]
fn shots_leave_from_where_the_simulation_says() {
    for weapon in PrimaryWeapon::ALL {
        let gun = WeaponModel::primary(weapon).unwrap();
        for shell in [Shell::Dustmite, Shell::Longhaul, Shell::Bulwark] {
            let spec = shell.spec();
            let vehicle = Vehicle {
                slot: SlotId(0),
                shell,
            };
            let mount = Transform::from_translation(spec.primary_mount)
                .with_scale(Vec3::splat(spec.mount_scale));
            for (yaw, pitch) in [(0.0, 0.0), (0.8, 0.4), (-2.0, -0.15)] {
                let turret = Turret { yaw, pitch };
                let (at, direction) = muzzle(&vehicle, &turret, Vec3::ZERO, Quat::IDENTITY);
                let pose = WeaponPose {
                    yaw,
                    pitch,
                    ..default()
                };
                let model = mount * gun.muzzle(0, &pose);
                let off = model.translation.distance(at);
                assert!(off < 0.02, "{weapon:?} on {shell:?}: {off} units off");
                assert!(model.forward().dot(direction) > 0.9999, "{weapon:?}");
            }
        }
    }
}

#[test]
fn primaries_keep_the_art_contract() {
    for weapon in PrimaryWeapon::ALL {
        let gun = WeaponModel::primary(weapon).unwrap();
        for name in ["Base", "Yaw", "Pitch", "Recoil", "Muzzle_0"] {
            assert!(gun.data.find(name).is_some(), "{weapon:?} has no {name}");
        }
        let (lo, hi) = gun.data.bounds().unwrap();
        let size = hi - lo;
        assert!(
            size.x <= 1.7 && hi.y <= 1.5 && size.z <= 3.0 && lo.y > -0.05,
            "{weapon:?} is too big: {lo} to {hi}"
        );
        let levels: Vec<_> = (0..4).map(|l| gun.data.triangle_count(l)).collect();
        assert!(
            (5_000..=25_500).contains(&levels[0]),
            "{weapon:?} {levels:?}"
        );
        assert!(levels[1] < levels[0] / 2, "{weapon:?} {levels:?}");
        assert!(levels[2] < levels[0] / 4, "{weapon:?} {levels:?}");
        assert!(levels[3] < levels[0] / 12, "{weapon:?} {levels:?}");
    }
}

#[test]
fn wheels_idle_and_barrels_stand_still() {
    let speed = |weapon, charge, recoil| {
        let pose = WeaponPose {
            charge,
            recoil,
            ..default()
        };
        WeaponModel::primary(weapon).unwrap().spin_speed(&pose)
    };
    assert_eq!(speed(PrimaryWeapon::NailGatling, 0.0, 0.0), 0.0);
    assert!(speed(PrimaryWeapon::NailGatling, 1.0, 0.0) > 30.0);
    let idle = speed(PrimaryWeapon::SawLauncher, 0.0, 0.0);
    assert!(idle > 5.0 && speed(PrimaryWeapon::SawLauncher, 0.0, 1.0) > idle * 2.0);
    assert_eq!(speed(PrimaryWeapon::Torch, 1.0, 1.0), 0.0);
}

#[test]
fn spinning_parts_turn_on_the_spot() {
    for weapon in PrimaryWeapon::ALL {
        let gun = WeaponModel::primary(weapon).unwrap();
        for (node, job) in gun.moving() {
            let WeaponNode::Spin { axis, .. } = job else {
                continue;
            };
            let pose = WeaponPose {
                spin: 1.3,
                ..default()
            };
            let (rest, turned) = (
                gun.local(node, &WeaponPose::default()),
                gun.local(node, &pose),
            );
            assert_eq!(rest.translation, turned.translation);
            assert!((rest.rotation * axis).distance(turned.rotation * axis) < 1e-3);
            assert!(rest.rotation.angle_between(turned.rotation) > 0.1);
        }
    }
}

fn named(names: &[&str]) -> WeaponModel {
    let nodes = names
        .iter()
        .map(|name| crate::model::ModelNode {
            name: (*name).into(),
            ..default()
        })
        .collect();
    WeaponModel::from_data("test", ModelData { nodes, ..default() })
}

#[test]
fn coils_light_up_one_after_the_other() {
    let gun = named(&["Glow_0", "Glow_1", "Glow_2", "Glow_3", "Base"]);
    let at = |charge: f32, recoil: f32| {
        let pose = WeaponPose {
            charge,
            recoil,
            ..default()
        };
        (0..4)
            .map(|n| gun.glow(n, &pose).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(at(0.0, 0.0), [COIL_IDLE; 4]);
    assert_eq!(at(0.5, 0.0), [1.0, 1.0, COIL_IDLE, COIL_IDLE]);
    assert_eq!(at(1.0, 0.0), [1.0; 4]);
    assert_eq!(at(0.0, 1.0), [1.0; 4], "they flare up with the shot");
    assert_eq!(gun.glow(4, &WeaponPose::default()), None);
}

#[test]
fn a_magazine_empties_round_by_round() {
    let rack = named(&["Ammo_0", "Ammo_1", "Ammo_2", "Ammo_3"]);
    let left = |ammo: f32| {
        let pose = WeaponPose { ammo, ..default() };
        (0..4).filter(|n| rack.shown(*n, &pose)).count()
    };
    assert_eq!(left(1.0), 4);
    assert_eq!(left(0.75), 3);
    assert_eq!(left(0.2), 1);
    assert_eq!(left(0.0), 0);
}

#[test]
fn a_part_goes_to_its_open_and_low_places() {
    let mut item = named(&["Lid", "Lid_Open", "Stack", "Stack_Low"]);
    item.data.nodes[1].transform.translation = Vec3::Y;
    item.data.nodes[3].transform.translation = Vec3::NEG_Y * 2.0;
    let pose = WeaponPose {
        open: 0.5,
        ammo: 0.25,
        ..default()
    };
    assert_eq!(item.local(0, &pose).translation, Vec3::Y * 0.5);
    assert_eq!(item.local(2, &pose).translation, Vec3::NEG_Y * 1.5);
    let moving: Vec<_> = item.moving().map(|(node, _)| node).collect();
    assert_eq!(moving, [0, 2]);
}

#[test]
fn a_fired_round_is_replaced_from_behind() {
    let gun = named(&["Loaded"]);
    let at = |recoil: f32| {
        let pose = WeaponPose {
            recoil,
            ..default()
        };
        gun.shown(0, &pose)
            .then(|| gun.local(0, &pose).translation.z)
    };
    assert_eq!(at(1.0), None);
    assert!(at(0.3).unwrap() > at(0.1).unwrap());
    assert_eq!(at(0.0), Some(0.0));
}

/// The items of the tactical slot use the same names, so nothing extra is needed for them.
#[test]
fn every_finished_model_loads() {
    let dir = assets_dir().join("models/weapons");
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "glb") {
            let slug = path.file_stem().unwrap().to_string_lossy().into_owned();
            let model = WeaponModel::load(&slug).unwrap();
            assert!(model.data.triangle_count(0) > 100, "{slug} is empty");
            for (node, _) in model.moving() {
                assert!(model.local(node, &WeaponPose::default()).is_finite());
            }
        }
    }
    assert!(WeaponModel::load("no_such_thing").is_err());
}

#[test]
fn names_decide_the_job() {
    assert_eq!(job_of("Muzzle_2", &[]), WeaponNode::Muzzle(2));
    assert_eq!(job_of("Hot_Tip", &[]), WeaponNode::Hot);
    assert_eq!(job_of("Turntable", &[]), WeaponNode::Fixed);
    let ratio = job_of("Spin_Y_WheelL", &[("Spin_Y_WheelL", -1.0)]);
    assert_eq!(
        ratio,
        WeaponNode::Spin {
            axis: Vec3::Y,
            ratio: -1.0
        }
    );
}
