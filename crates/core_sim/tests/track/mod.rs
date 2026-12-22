//! The proving ground: window-less driving on a flat floor with whatever a test puts on it.
//!
//! Used by the driving tests and by the `driving_table` example.
#![allow(dead_code)]

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use core_sim::layers::{prop_layers, world_layers};
use core_sim::prelude::*;
use core_sim::vehicle::vehicle_bundle;
use std::time::Duration;

pub mod measure;
pub mod playground;

/// Distance between neighbouring cars that must not meet.
pub const LANE: f32 = 260.0;

/// The simulation on an endless hardwood floor at height 0.
pub fn arena() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::state::app::StatesPlugin,
        PhysicsPlugins::default(),
        CoreSimPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(16_000.0, 10.0, 8_000.0),
        Transform::from_xyz(0.0, -5.0, 0.0),
        GroundSurface::Hardwood,
        world_layers(),
    ));
    app.finish();
    app.cleanup();
    app
}

/// Something solid that does not move.
pub fn block(app: &mut App, size: Vec3, at: Transform, ground: GroundSurface) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
            at,
            ground,
            world_layers(),
        ))
        .id()
}

/// Something loose.
pub fn prop(
    app: &mut App,
    id: u16,
    kind: PropKind,
    shape: Collider,
    mass: f32,
    at: Transform,
) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            shape,
            Mass(mass),
            at,
            PropId(id),
            kind,
            GroundSurface::HardPlastic,
            prop_layers(),
        ))
        .id()
}

pub fn spawn_build(app: &mut App, slot: u8, loadout: Loadout, at: Vec3, yaw: f32) -> Entity {
    let bundle = vehicle_bundle(SlotId(slot), loadout, at, Quat::from_rotation_y(yaw));
    app.world_mut().spawn((bundle, Simulated)).id()
}

pub fn spawn(app: &mut App, slot: u8, shell: Shell, at: Vec3, yaw: f32) -> Entity {
    spawn_build(app, slot, Loadout::stock(shell), at, yaw)
}

/// For tests that crash cars again and again.
pub fn make_unbreakable(app: &mut App, id: Entity) {
    app.world_mut()
        .get_mut::<Health>(id)
        .expect("a vehicle")
        .current = 1e9;
}

pub fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * TICK_HZ as f32).round() as usize {
        app.update();
    }
}

pub fn set(app: &mut App, id: Entity, change: impl Fn(&mut DriveInput)) {
    change(
        &mut app
            .world_mut()
            .get_mut::<DriveInput>(id)
            .expect("a vehicle"),
    );
}

/// Where a car is and how it moves.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub state: VehicleState,
}

impl Pose {
    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn planar_speed(&self) -> f32 {
        self.velocity.with_y(0.0).length()
    }
}

pub fn pose(app: &App, id: Entity) -> Pose {
    let car = app.world().entity(id);
    Pose {
        at: car.get::<Position>().expect("a body").0,
        rotation: car.get::<Rotation>().expect("a body").0,
        velocity: car.get::<LinearVelocity>().expect("a body").0,
        spin: car.get::<AngularVelocity>().expect("a body").0,
        state: *car.get::<VehicleState>().expect("a vehicle"),
    }
}

pub fn stats(app: &App, id: Entity) -> VehicleStats {
    *app.world().get::<VehicleStats>(id).expect("a vehicle")
}

/// Every shell on every drivetrain it can legally carry, as close to the stock build as the budget
/// allows. The stock drivetrain comes first.
pub fn builds() -> Vec<Loadout> {
    let mut out = Vec::new();
    for shell in Shell::ALL {
        let stock = Loadout::stock(shell);
        out.push(stock.clone());
        for drivetrain in Drivetrain::ALL {
            if drivetrain == stock.drivetrain || !drivetrain.fits(shell) {
                continue;
            }
            let mut best: Option<(u32, Loadout)> = None;
            for primary in PrimaryWeapon::ALL {
                for secondary in SecondaryWeapon::ALL {
                    for core in PowerCore::ALL {
                        let build = Loadout {
                            drivetrain,
                            primary,
                            secondary,
                            core,
                            ..stock.clone()
                        };
                        let changes = u32::from(primary != stock.primary)
                            + u32::from(secondary != stock.secondary)
                            + 4 * u32::from(core != stock.core);
                        if build.is_legal() && best.as_ref().is_none_or(|(b, _)| changes < *b) {
                            best = Some((changes, build));
                        }
                    }
                }
            }
            out.extend(best.map(|(_, build)| build));
        }
    }
    out
}

pub fn title(build: &Loadout) -> String {
    let wheels = match build.drivetrain {
        Drivetrain::Slick => "slick",
        Drivetrain::Knobby => "knobby",
        Drivetrain::Treads => "treads",
        Drivetrain::HoverPads => "hover",
    };
    format!("{} {wheels}", build.shell.spec().name)
}

/// One car per build, side by side, all facing `-Z`, settled on their springs.
pub fn line_up(app: &mut App, builds: &[Loadout], z: f32) -> Vec<Entity> {
    let cars = builds
        .iter()
        .enumerate()
        .map(|(i, build)| {
            let at = Vec3::new(lane(i, builds.len()), 0.15, z);
            spawn_build(app, i as u8, build.clone(), at, 0.0)
        })
        .collect();
    run(app, 0.7);
    cars
}

/// Middle of a lane.
pub fn lane(index: usize, count: usize) -> f32 {
    (index as f32 - (count as f32 - 1.0) / 2.0) * LANE
}
