//! A firing range without a window: a flat floor, cars that do what they are told, and a log of
//! every cue. Shared by the fighting tests and the balance harness.

#![allow(dead_code)]

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::ecs::schedule::SingleThreadedExecutor;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPoolBuilder};
use bevy::time::TimeUpdateStrategy;
use core_sim::arena::{Destructible, PropId, PropKind};
use core_sim::layers::{prop_layers, world_layers};
use core_sim::prelude::*;
use core_sim::vehicle::vehicle_bundle;

/// More damage than any car can take.
pub const GONE: f32 = 9999.0;

#[derive(Resource, Default)]
struct CueLog(Vec<FxCue>);

fn log_cues(mut cues: MessageReader<FxCue>, mut log: ResMut<CueLog>) {
    log.0.extend(cues.read().copied());
}

pub struct Range {
    pub app: App,
}

impl Range {
    pub fn new() -> Self {
        // Many small worlds run side by side, one per thread. A shared pool of helpers would only
        // make them wait for each other; with a single thread everything runs where it is called.
        ComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(1).build());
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
        // Exactly one tick per update.
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<CueLog>()
        .add_systems(FixedLast, log_cues);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(4000.0, 10.0, 4000.0),
            Transform::from_xyz(0.0, -5.0, 0.0),
            world_layers(),
        ));
        app.finish();
        app.cleanup();
        for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
        // The first update only sets up the clock.
        app.update();
        Self { app }
    }

    /// Yaw 0 faces `-Z`.
    pub fn car(&mut self, slot: u8, loadout: Loadout, at: Vec3, yaw: f32) -> Entity {
        let bundle = vehicle_bundle(SlotId(slot), loadout, at, Quat::from_rotation_y(yaw));
        self.app.world_mut().spawn((bundle, Simulated)).id()
    }

    pub fn stock(&mut self, slot: u8, shell: Shell, at: Vec3, yaw: f32) -> Entity {
        self.car(slot, Loadout::stock(shell), at, yaw)
    }

    /// A solid box, `at` in its middle.
    pub fn wall(&mut self, at: Vec3, size: Vec3) -> Entity {
        self.app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_translation(at),
                world_layers(),
            ))
            .id()
    }

    /// A loose block that breaks after `hit_points` of damage.
    pub fn block(&mut self, at: Vec3, size: f32, mass: f32, hit_points: f32) -> Entity {
        self.app
            .world_mut()
            .spawn((
                RigidBody::Dynamic,
                Collider::cuboid(size, size, size),
                Mass(mass),
                Transform::from_translation(at),
                prop_layers(),
                PropId(at.x.abs() as u16),
                PropKind::Cardboard,
                Destructible { hit_points },
            ))
            .id()
    }

    pub fn step(&mut self) {
        self.app.update();
    }

    pub fn run(&mut self, seconds: f32) {
        self.run_with(seconds, |_, _| {});
    }

    /// Runs `each` before every tick, with the seconds since the start of this run.
    pub fn run_with(&mut self, seconds: f32, mut each: impl FnMut(&mut Self, f32)) {
        for tick in 0..(seconds * TICK_HZ as f32).round() as usize {
            each(self, tick as f32 / TICK_HZ as f32);
            self.step();
        }
    }

    pub fn drive(&mut self, car: Entity, change: impl FnOnce(&mut DriveInput)) {
        if let Some(mut input) = self.app.world_mut().get_mut::<DriveInput>(car) {
            change(&mut input);
        }
    }

    /// Looks from the car's gun at a point.
    pub fn look_at(&mut self, car: Entity, point: Vec3) {
        let vehicle = *self.get::<Vehicle>(car);
        let gun = self.position(car)
            + self.get::<Rotation>(car).0 * (vehicle.spec().primary_mount + Vec3::Y * 0.4);
        self.drive(car, |i| i.look_along(point - gun));
    }

    pub fn get<C: Component>(&self, entity: Entity) -> &C {
        self.app
            .world()
            .get::<C>(entity)
            .unwrap_or_else(|| panic!("no {} there", std::any::type_name::<C>()))
    }

    pub fn change<C: Component<Mutability = bevy::ecs::component::Mutable>>(
        &mut self,
        entity: Entity,
        change: impl FnOnce(&mut C),
    ) {
        change(&mut self.app.world_mut().get_mut::<C>(entity).unwrap());
    }

    pub fn position(&self, entity: Entity) -> Vec3 {
        self.get::<Position>(entity).0
    }

    /// Middle of a car's body.
    pub fn center(&self, car: Entity) -> Vec3 {
        let half = self.get::<Vehicle>(car).spec().size.y / 2.0;
        self.position(car) + self.get::<Rotation>(car).0 * Vec3::Y * half
    }

    pub fn velocity(&self, entity: Entity) -> Vec3 {
        self.get::<LinearVelocity>(entity).0
    }

    /// Up direction of a car: 1 = on its wheels.
    pub fn upright(&self, car: Entity) -> f32 {
        (self.get::<Rotation>(car).0 * Vec3::Y).y
    }

    /// Hit points lost so far. A wreck has lost [`GONE`].
    pub fn lost(&self, car: Entity) -> f32 {
        match self.app.world().get::<Health>(car) {
            Some(health) if health.alive() => health.max - health.current,
            _ => GONE,
        }
    }

    pub fn alive(&self, entity: Entity) -> bool {
        self.app
            .world()
            .get::<Health>(entity)
            .is_some_and(|h| h.alive())
    }

    pub fn count<C: Component>(&mut self) -> usize {
        let world = self.app.world_mut();
        world.query::<&C>().iter(world).count()
    }

    pub fn all<C: Component + Clone>(&mut self) -> Vec<(Entity, C)> {
        let world = self.app.world_mut();
        world
            .query::<(Entity, &C)>()
            .iter(world)
            .map(|(e, c)| (e, c.clone()))
            .collect()
    }

    /// Everything that happened since the last call.
    pub fn cues(&mut self) -> Vec<FxCue> {
        std::mem::take(&mut self.app.world_mut().resource_mut::<CueLog>().0)
    }
}

/// A build with other weapons.
pub fn armed(shell: Shell, primary: PrimaryWeapon, secondary: SecondaryWeapon) -> Loadout {
    Loadout {
        primary,
        secondary,
        ..Loadout::stock(shell)
    }
}
