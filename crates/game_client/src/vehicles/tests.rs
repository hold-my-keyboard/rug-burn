//! Whole vehicles in an app without a window: everything between a [`Loadout`] and its entities.

use super::model::Role;
use super::rig::Rig;
use super::{Headlights, LostPart, PartOffsets, SmokeEmitter, VehicleAssets, VehicleModel};
use asset_gen::wheels::When;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use core_sim::prelude::*;
use render_rt::materials::toy::ToyMaterial;
use render_rt::prelude::*;
use render_rt::volumetrics::HazeFrom;
use std::time::Duration;

const FRAME: f32 = 1.0 / 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<ToyMaterial>()
        .init_resource::<SurfaceLibrary>()
        .add_message::<FxCue>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            FRAME,
        )))
        .add_plugins(super::plugin);
    // In the game the loading screen lets this happen, see `LoadPhase::Assets`.
    app.world_mut()
        .resource_mut::<VehicleAssets>()
        .request_all();
    app
}

/// Runs frames until every model that was asked for is there.
fn load(app: &mut App) {
    for _ in 0..12_000 {
        app.update();
        let loading = app.world().resource::<VehicleAssets>().progress();
        if loading.ready == loading.total {
            app.update();
            app.update();
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the models did not finish loading within a minute");
}

/// A simulated vehicle without physics, ready to be looked at.
fn spawn(app: &mut App, shell: Shell) -> Entity {
    let slot = SlotId(3);
    app.world_mut()
        .spawn((
            Vehicle { slot, shell },
            Loadout::stock(shell),
            Health::full(100.0),
            Transform::default(),
        ))
        .id()
}

fn rig(app: &App, car: Entity) -> &Rig {
    app.world().get::<Rig>(car).expect("the car has its meshes")
}

/// The visible meshes of the node with this role in the body or the wheels.
fn meshes(app: &App, car: Entity, role: Role) -> Vec<Entity> {
    let rig = rig(app, car);
    [&rig.body, &rig.gear]
        .into_iter()
        .flat_map(|i| i.nodes.iter().zip(&i.model.nodes))
        .filter(|(_, asset)| asset.role == role)
        .flat_map(|(node, _)| &node.visuals)
        .map(|v| v.entity)
        .filter(|e| app.world().get::<Visibility>(*e) != Some(&Visibility::Hidden))
        .collect()
}

/// The visible meshes of the wheels that are only there when a tyre is whole, or only when it is flat.
fn tyres(app: &App, car: Entity, when: When) -> usize {
    let gear = &rig(app, car).gear;
    let parts = &gear.model.gear.as_ref().unwrap().parts;
    let nodes = gear.nodes.iter().zip(&gear.model.nodes);
    nodes
        .filter(|(_, asset)| match asset.role {
            Role::Gear(part) => parts[usize::from(part)].when == when,
            _ => false,
        })
        .flat_map(|(node, _)| &node.visuals)
        .filter(|v| app.world().get::<Visibility>(v.entity) != Some(&Visibility::Hidden))
        .count()
}

#[test]
fn every_shell_shows_all_its_parts() {
    let mut app = app();
    let cars = Shell::ALL.map(|shell| (shell, spawn(&mut app, shell)));
    load(&mut app);
    for (shell, car) in cars {
        assert!(!meshes(&app, car, Role::Body).is_empty(), "{shell:?}");
        for part in PartId::ALL.into_iter().filter(|p| p.node_name().is_some()) {
            let shown = meshes(&app, car, Role::Part(part));
            assert!(!shown.is_empty(), "{shell:?} lacks {part:?}");
        }
        let rig = rig(&app, car);
        for instance in rig.instances() {
            for visual in instance.nodes.iter().flat_map(|n| &n.visuals) {
                let lods = app.world().get::<Lods>(visual.entity).unwrap();
                assert!(!lods.meshes.is_empty(), "{shell:?}");
            }
        }
        let wheels = shell.spec().wheels.len();
        let pivots = rig.gear.model.nodes.iter();
        let pivots = pivots.filter(|n| matches!(n.role, Role::Wheel(_))).count();
        assert_eq!(pivots, wheels, "{shell:?}");
    }
}

#[test]
fn a_lost_part_flies_once_and_a_repair_puts_it_back() {
    let mut app = app();
    let car = spawn(&mut app, Shell::Brickhouse);
    load(&mut app);
    let hood = Role::Part(PartId::Hood);
    assert!(!meshes(&app, car, hood).is_empty());

    app.world_mut()
        .get_mut::<Parts>(car)
        .unwrap()
        .lose(PartId::Hood);
    app.world_mut().write_message(FxCue::PartLost {
        slot: SlotId(3),
        part: PartId::Hood,
        point: Vec3::ZERO,
        velocity: Vec3::Y * 20.0,
    });
    app.update();
    let mut lost = app.world_mut().resource_mut::<Messages<LostPart>>();
    let lost: Vec<LostPart> = lost.drain().collect();
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].part, PartId::Hood);
    assert!(!lost[0].meshes.is_empty() && lost[0].half.min_element() > 0.0);
    let at = lost[0].transform.translation;
    assert!(
        at.y > 0.5 && at.z < 0.0,
        "it starts where the hood was: {at}"
    );
    assert!(
        meshes(&app, car, hood).is_empty(),
        "and is gone from the car"
    );

    let mut parts = app.world_mut().get_mut::<Parts>(car).unwrap();
    parts.restore(PartId::Hood, 1.0);
    app.update();
    assert!(
        !meshes(&app, car, hood).is_empty(),
        "a repair brings it back"
    );
    let messages = app.world().resource::<Messages<LostPart>>();
    assert!(messages.is_empty(), "nothing flies twice");
}

#[test]
fn a_wheel_that_is_shot_off_can_roll_away() {
    let mut app = app();
    let car = spawn(&mut app, Shell::Brickhouse);
    load(&mut app);
    let whole = tyres(&app, car, When::Inflated);
    let mut parts = app.world_mut().get_mut::<Parts>(car).unwrap();
    parts.lose(PartId::HubFrontLeft);
    app.world_mut().write_message(FxCue::PartLost {
        slot: SlotId(3),
        part: PartId::HubFrontLeft,
        point: Vec3::ZERO,
        velocity: Vec3::X * -10.0,
    });
    app.update();
    let mut lost = app.world_mut().resource_mut::<Messages<LostPart>>();
    let lost: Vec<LostPart> = lost.drain().collect();
    assert_eq!(lost.len(), 1);
    let radius = lost[0].wheel.expect("it is round");
    let real = Shell::Brickhouse.spec().wheels[0].radius;
    assert!(
        (radius - real).abs() < real * 0.1,
        "{radius} against {real}"
    );
    assert_eq!(tyres(&app, car, When::Inflated), whole * 3 / 4);
}

#[test]
fn a_popped_tyre_goes_flat() {
    let mut app = app();
    let car = spawn(&mut app, Shell::Brickhouse);
    load(&mut app);
    assert_eq!(tyres(&app, car, When::Popped), 0);
    let whole = tyres(&app, car, When::Inflated);
    app.world_mut().get_mut::<Status>(car).unwrap().popped = 0b10;
    app.update();
    assert_eq!(tyres(&app, car, When::Inflated), whole * 3 / 4);
    assert!(tyres(&app, car, When::Popped) > 0);
}

#[test]
fn hits_crumple_panels_and_then_the_body() {
    let mut app = app();
    let car = spawn(&mut app, Shell::Thimble);
    load(&mut app);
    let look = |app: &App, role: Role| -> Vec<AssetId<Mesh>> {
        meshes(app, car, role)
            .into_iter()
            .map(|e| app.world().get::<Lods>(e).unwrap().meshes[0].id())
            .collect()
    };
    let bumper = Role::Part(PartId::FrontBumper);
    let (panel, body) = (look(&app, bumper), look(&app, Role::Body));
    let mut parts = app.world_mut().get_mut::<Parts>(car).unwrap();
    parts.integrity[PartId::FrontBumper as usize] = 0.4;
    app.update();
    assert_ne!(look(&app, bumper), panel);
    assert_eq!(look(&app, Role::Body), body, "the rest is still fine");
    app.world_mut().get_mut::<Health>(car).unwrap().current = 20.0;
    app.update();
    assert_ne!(look(&app, Role::Body), body);
    let mut smoke = app.world_mut().query::<&SmokeEmitter>();
    let smoke: Vec<_> = smoke.iter(app.world()).collect();
    assert_eq!(smoke.len(), 1);
    assert!(smoke[0].smoke > 0.4, "{smoke:?}");
}

#[test]
fn the_gun_of_a_tank_sinks_in_with_the_top_of_its_turret() {
    let mut app = app();
    let shell = Shell::Thimble;
    let car = spawn(&mut app, shell);
    load(&mut app);
    let foot = |app: &App| {
        let gun = &rig(app, car).primary;
        let base = gun.nodes.iter().find_map(|n| n.entity).unwrap();
        app.world().get::<Transform>(base).unwrap().translation
    };
    let before = foot(&app);
    app.world_mut().get_mut::<Health>(car).unwrap().current = 20.0;
    app.update();
    let body = &rig(&app, car).body.model;
    let turret = body.with_role(Role::Turret).unwrap();
    let pivot = body.nodes[turret].rest_global.translation;
    let given_way = body.sink_on_turret(shell.spec().primary_mount - pivot);
    let moved = foot(&app) - before;
    assert!(moved.distance(given_way) < 1e-4, "{moved}, not {given_way}");
}

#[test]
fn the_claw_leaves_the_boom_and_comes_back() {
    let mut app = app();
    let car = spawn(&mut app, Shell::Skiff);
    load(&mut app);
    let jaws = meshes(&app, car, Role::Claw).len();
    assert!(jaws > 0);
    for shown in [false, true] {
        let world = app.world_mut();
        world
            .run_system_once(move |mut commands: Commands, mut cars: Query<&mut Rig>| {
                for mut rig in &mut cars {
                    rig.show_claw(&mut commands, shown);
                }
            })
            .unwrap();
        let left = meshes(&app, car, Role::Claw).len();
        assert_eq!(left, if shown { jaws } else { 0 });
    }
}

#[test]
fn an_item_at_the_bow_takes_the_place_of_forks_and_claw() {
    let mut app = app();
    let cars = [(Shell::Forkful, Role::Forks), (Shell::Skiff, Role::Claw)].map(|(shell, tool)| {
        let mut coil = Loadout::stock(shell);
        coil.secondary = SecondaryWeapon::EmpShock;
        let mut car = |loadout| app.world_mut().spawn(VehicleModel(loadout)).id();
        (tool, car(Loadout::stock(shell)), car(coil))
    });
    load(&mut app);
    for (tool, bare, armed) in cars {
        assert!(!meshes(&app, bare, tool).is_empty(), "{tool:?}");
        assert!(meshes(&app, armed, tool).is_empty(), "{tool:?}");
    }
    // Also when the line of the claw comes back.
    let world = app.world_mut();
    world
        .run_system_once(|mut commands: Commands, mut cars: Query<&mut Rig>| {
            for mut rig in &mut cars {
                rig.show_claw(&mut commands, true);
            }
        })
        .unwrap();
    assert!(meshes(&app, cars[1].2, Role::Claw).is_empty());
}

#[test]
fn new_paint_keeps_the_rig_and_new_parts_replace_it() {
    let mut app = app();
    let car = app
        .world_mut()
        .spawn((
            VehicleModel(Loadout::stock(Shell::Dustmite)),
            PartOffsets::default(),
        ))
        .id();
    load(&mut app);
    let root = rig(&app, car).root;
    let mut model = app.world_mut().get_mut::<VehicleModel>(car).unwrap();
    model.0.paint.base = [10, 200, 90];
    app.update();
    assert_eq!(rig(&app, car).root, root);
    let mut model = app.world_mut().get_mut::<VehicleModel>(car).unwrap();
    model.0.primary = PrimaryWeapon::SawLauncher;
    app.update();
    assert_ne!(rig(&app, car).root, root);
    assert!(app.world().get_entity(root).is_err(), "the old one is gone");
}

#[test]
fn an_offset_lifts_the_wheels_of_a_display_model() {
    let mut app = app();
    let car = app
        .world_mut()
        .spawn(VehicleModel(Loadout::stock(Shell::Dustmite)))
        .id();
    load(&mut app);
    let height = |app: &App| {
        let rig = rig(app, car);
        let wheel = rig.gear.model.with_role(Role::Wheel(0)).unwrap();
        let entity = rig.gear.nodes[wheel].entity.unwrap();
        app.world().get::<Transform>(entity).unwrap().translation.y
    };
    let before = height(&app);
    app.world_mut().entity_mut(car).insert(PartOffsets {
        wheels: Transform::from_xyz(0.0, 2.0, 0.0),
        ..default()
    });
    app.update();
    assert!((height(&app) - before - 2.0).abs() < 1e-4);
}

#[test]
fn headlights_shine_past_what_is_mounted_on_the_nose() {
    let mut app = app();
    let shell = Shell::Brickhouse;
    let car = spawn(&mut app, shell);
    app.world_mut().entity_mut(car).insert((
        Loadout {
            secondary: SecondaryWeapon::RamPlow,
            ..Loadout::stock(shell)
        },
        Headlights::On,
    ));
    load(&mut app);
    for _ in 0..60 {
        app.update();
    }
    let plow = SecondaryWeapon::RamPlow.mount(shell).z;
    let mut lights = app
        .world_mut()
        .query::<(&SpotLight, &GlobalTransform, &HazeFrom, &Visibility)>();
    let lights: Vec<_> = lights.iter(app.world()).collect();
    let lamps = shell.spec().headlights;
    assert_eq!(lights.len(), 2 * lamps.len());
    for (light, at, haze, shown) in lights {
        assert!(light.intensity > 1.0e5 && *shown != Visibility::Hidden);
        assert!(at.translation().z < plow, "behind the plow: {at:?}");
        let ahead = at.forward();
        assert!(ahead.z < -0.9 && ahead.y < 0.0, "{ahead:?}");
        // The glow in the air starts at the glass of the lamp, however high the light hangs.
        let from = at.transform_point(haze.0);
        let straight = |lamp: &Vec3| from.xy().distance(lamp.xy()) < 0.05 && from.z < lamp.z + 0.05;
        assert!(lamps.iter().any(straight), "no lamp behind {from}");
    }
}
