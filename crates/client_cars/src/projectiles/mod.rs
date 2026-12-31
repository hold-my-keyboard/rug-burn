//! What you see of things in flight or lying in wait: shells, saw blades, missiles, mines, globs.
//!
//! The simulation owns the [`Projectile`] entities and moves them. This module hangs a model on each
//! of them and adds the motion the simulation does not care about: shells spin, blades roll and lean,
//! globs wobble, mines blink ([`motion`]). Trails, lights and puddles belong to `vfx`.

mod models;
mod motion;
mod show;

use crate::viewer::AddViewerScene;
use asset_gen::weapons::{WeaponNode, WeaponPose};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use client_base::state::{LoadPhase, WARM_UP_SPOT, WarmUpEntity};
use core_sim::combat::MINE_WARNING;
use core_sim::prelude::*;
use models::ShotModel;
use motion::Flight;
use render_rt::prelude::*;

pub use models::ShotModels;

/// A flash has to be seen from across the room, also in the sun.
const FLASH: Glow = Glow(3.0);

/// A node of a projectile's model.
#[derive(Component)]
struct ShotPart;

/// The model hanging on a projectile.
#[derive(Component)]
struct Dressed {
    /// Carries the whole model: size, lean, wobble.
    root: Entity,
    /// Nodes that turn on their own, by their number in the model.
    turning: Vec<(usize, Entity)>,
}

/// A mesh of the blinking light on this projectile.
#[derive(Component)]
struct Lamp(Entity);

/// Hangs the model on projectiles that have none yet.
fn dress(
    mut commands: Commands,
    models: Res<ShotModels>,
    mut surfaces: Surfaces,
    bare: Query<(Entity, &Projectile), Without<Dressed>>,
) {
    for (entity, shot) in &bare {
        let Some(model) = models.get(shot.kind) else {
            continue;
        };
        let dressed = spawn(&mut commands, &mut surfaces, model, entity);
        commands
            .entity(entity)
            .insert((dressed, Flight::new(shot), Visibility::default()));
    }
}

fn spawn(
    commands: &mut Commands,
    surfaces: &mut Surfaces,
    model: &ShotModel,
    shot: Entity,
) -> Dressed {
    let root = commands
        .spawn((
            Name::new("Shot"),
            ShotPart,
            ChildOf(shot),
            Transform::from_scale(Vec3::splat(0.01)),
            Visibility::default(),
        ))
        .id();
    let mut entities: Vec<Entity> = Vec::with_capacity(model.parts.len());
    let mut turning = Vec::new();
    for (index, (node, parts)) in model.nodes.data.nodes.iter().zip(&model.parts).enumerate() {
        let parent = node.parent.map_or(root, |p| entities[p]);
        let entity = commands
            .spawn((
                Name::new(node.name.clone()),
                ShotPart,
                ChildOf(parent),
                node.transform,
                Visibility::default(),
            ))
            .id();
        let job = model.nodes.jobs[index];
        if matches!(job, WeaponNode::Spin { .. }) {
            turning.push((index, entity));
        }
        for mesh in parts {
            let surface = surfaces.get(mesh.surface);
            let mut drawn =
                commands.spawn((ChildOf(entity), mesh.visual(&surface), Transform::default()));
            if matches!(job, WeaponNode::Beacon(_)) {
                drawn.insert((Lamp(shot), Glow::OFF));
            }
        }
        entities.push(entity);
    }
    Dressed { root, turning }
}

fn animate(
    time: Res<Time>,
    models: Res<ShotModels>,
    mut shots: Query<(
        &Projectile,
        Option<&LinearVelocity>,
        &GlobalTransform,
        &mut Flight,
        &Dressed,
    )>,
    vehicles: Query<(&Vehicle, &GlobalTransform)>,
    mut parts: Query<&mut Transform, With<ShotPart>>,
) {
    let dt = time.delta_secs();
    for (shot, velocity, at, mut flight, dressed) in &mut shots {
        let velocity = velocity.map_or(Vec3::ZERO, |v| v.0);
        let alarmed = shot.kind == ProjectileKind::Mine
            && shot.armed
            && vehicles.iter().any(|(vehicle, car)| {
                let away = car.translation().distance_squared(at.translation());
                vehicle.slot != shot.owner && away < MINE_WARNING * MINE_WARNING
            });
        let look = flight.advance(shot, velocity, alarmed, dt);
        if let Ok(mut root) = parts.get_mut(dressed.root) {
            *root = look.at;
        }
        let Some(model) = models.get(shot.kind) else {
            continue;
        };
        let pose = WeaponPose {
            spin: look.spin,
            ..default()
        };
        for (node, entity) in &dressed.turning {
            if let Ok(mut transform) = parts.get_mut(*entity) {
                *transform = model.nodes.local(*node, &pose);
            }
        }
    }
}

/// Switches the lamps of the mines.
fn blink(shots: Query<&Flight>, mut lamps: Query<(&Lamp, &mut Glow)>) {
    for (lamp, mut glow) in &mut lamps {
        if let Ok(flight) = shots.get(lamp.0) {
            glow.set_if_neq(if flight.lamp { FLASH } else { Glow::OFF });
        }
    }
}

/// Draws one of each behind the loading screen, so that the first shot of a match does not stutter.
fn warm_up(mut commands: Commands, models: Res<ShotModels>, mut surfaces: Surfaces) {
    for (n, model) in models.all().enumerate() {
        let at = WARM_UP_SPOT + Vec3::new(n as f32 * 1.5 - 4.0, 0.0, 0.0);
        let holder = commands
            .spawn((
                WarmUpEntity,
                Transform::from_translation(at),
                Visibility::default(),
            ))
            .id();
        let dressed = spawn(&mut commands, &mut surfaces, model, holder);
        commands.entity(dressed.root).insert(Transform::default());
    }
}

pub fn plugin(app: &mut App) {
    app.add_viewer_scene("shots", show::show)
        .init_resource::<ShotModels>()
        .add_systems(OnEnter(LoadPhase::Assets), models::request)
        .add_systems(OnEnter(LoadPhase::WarmUp), warm_up)
        .add_systems(Update, (models::collect, dress, animate, blink).chain());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_lamp_follows_the_flight() {
        let mut world = World::new();
        let mut flight = Flight::default();
        flight.lamp = true;
        let shot = world.spawn(flight).id();
        let lamp = world.spawn((Lamp(shot), Glow::OFF)).id();
        let orphan = world.spawn((Lamp(Entity::PLACEHOLDER), Glow(0.5))).id();
        world.run_system_once(blink).unwrap();
        assert_eq!(world.get::<Glow>(lamp), Some(&FLASH));
        assert_eq!(world.get::<Glow>(orphan), Some(&Glow(0.5)));
        world.get_mut::<Flight>(shot).unwrap().lamp = false;
        world.run_system_once(blink).unwrap();
        assert_eq!(world.get::<Glow>(lamp), Some(&Glow::OFF));
    }
}
