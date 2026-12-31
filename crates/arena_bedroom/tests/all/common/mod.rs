//! A crowd of test cars in the real room. Every car drives alone: they touch the room and pass
//! through each other, so one world tries hundreds of ways at once.

#![allow(dead_code, reason = "every test uses only a part of it")]

use arena_bedroom::ArenaPlugin;
use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use core_sim::layers::Layer;
use core_sim::prelude::*;
use core_sim::shells::Shell;
use core_sim::vehicle::vehicle_bundle;
use std::time::Duration;

pub struct Crowd {
    pub app: App,
}

/// The shells a test tries: the lowest, a middle one and the biggest, or those in `GAME_SHELLS` (`all` for all twelve).
pub fn wanted_shells() -> Vec<Shell> {
    let wanted = std::env::var("GAME_SHELLS").unwrap_or("dustmite,nightshift,longhaul".into());
    let slug = |shell: &Shell| shell.spec().name.to_lowercase().replace(' ', "_");
    Shell::ALL
        .into_iter()
        .filter(|shell| wanted == "all" || wanted.split(',').any(|w| w == slug(shell)))
        .collect()
}

/// Every shell does its share of the `work` on several threads, each of them in a room of its own. The cars do not touch
/// each other, so it makes no difference who drives with whom. Gives what each thread found, by shell.
pub fn side_by_side<T: Sync, R: Send>(
    shells: &[Shell],
    work: &[T],
    job: impl Fn(&[T], Shell) -> R + Sync,
) -> Vec<(Shell, R)> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parts = (cores / shells.len().max(1)).max(1);
    let size = work.len().div_ceil(parts).max(1);
    let job = &job;
    std::thread::scope(|threads| {
        let running: Vec<_> = shells
            .iter()
            .flat_map(|shell| work.chunks(size).map(move |part| (*shell, part)))
            .map(|(shell, part)| (shell, threads.spawn(move || job(part, shell))))
            .collect();
        let found = running.into_iter();
        found
            .map(|(shell, thread)| (shell, thread.join().expect("a thread of the test")))
            .collect()
    })
}

impl Crowd {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            bevy::state::app::StatesPlugin,
            PhysicsPlugins::default(),
            CoreSimPlugin,
            ArenaPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )));
        app.finish();
        app.cleanup();
        app.update();
        Self { app }
    }

    /// A car just above the ground at `at`, its nose along `ahead`, rolling at `speed`.
    pub fn spawn(&mut self, shell: Shell, at: Vec3, ahead: Vec3, speed: f32) -> Entity {
        let ahead = ahead.normalize_or(Vec3::NEG_Z);
        let turn = Transform::default().looking_to(ahead, Vec3::Y).rotation;
        let bundle = vehicle_bundle(SlotId(0), Loadout::stock(shell), at + Vec3::Y * 0.25, turn);
        self.app
            .world_mut()
            .spawn((bundle, Simulated))
            .insert((
                CollisionLayers::new(Layer::Vehicle, [Layer::World]),
                LinearVelocity(ahead * speed),
            ))
            // The box that other cars bump into and drive on.
            .despawn_related::<Children>()
            .id()
    }

    pub fn state(&self, id: Entity) -> Car {
        let w = self.app.world();
        let get = |v: Option<Vec3>| v.unwrap_or(Vec3::NAN);
        let turn = w.get::<Rotation>(id).map_or(Quat::IDENTITY, |r| r.0);
        Car {
            at: get(w.get::<Position>(id).map(|p| p.0)),
            up: turn * Vec3::Y,
            ahead: turn * Vec3::NEG_Z,
            velocity: get(w.get::<LinearVelocity>(id).map(|v| v.0)),
        }
    }

    pub fn drive(&mut self, id: Entity, change: impl FnOnce(&mut DriveInput)) {
        if let Some(mut input) = self.app.world_mut().get_mut::<DriveInput>(id) {
            change(&mut input);
        }
    }

    pub fn park(&mut self, id: Entity) {
        self.app.world_mut().despawn(id);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub at: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    pub velocity: Vec3,
}

impl Car {
    /// Steering towards a point, and the angle to it in radians, positive to the right.
    pub fn towards(&self, goal: Vec3) -> (f32, f32) {
        let to = (goal - self.at).with_y(0.0);
        let right = self.ahead.cross(self.up).with_y(0.0).normalize_or(Vec3::X);
        let ahead = self.ahead.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let angle = to.dot(right).atan2(to.dot(ahead));
        ((angle * 2.4).clamp(-1.0, 1.0), angle)
    }

    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.ahead)
    }
}
