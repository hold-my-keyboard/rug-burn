//! When the server corrects our own car, the ticks since then run again. Wrecks and torn-off parts fly on
//! this computer only and nobody corrects them, so they sit those ticks out. Without this they would leap
//! ahead with every correction.

use avian3d::interpolation::TransformEasingSystems;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::Layer;
use net_sync::replaying;

type Moving = (
    Entity,
    &'static CollisionLayers,
    &'static mut Transform,
    &'static mut Position,
    &'static mut Rotation,
    &'static mut LinearVelocity,
    &'static mut AngularVelocity,
);

type State = (
    Transform,
    Position,
    Rotation,
    LinearVelocity,
    AngularVelocity,
);

/// Where the loose bodies were when the repeated tick began.
#[derive(Resource, Default)]
struct Held(Vec<(Entity, State)>);

fn hold(mut held: ResMut<Held>, bodies: Query<Moving>) {
    held.0.clear();
    for (body, layers, at, position, rotation, speed, turning) in &bodies {
        if layers.memberships.has_all(Layer::Debris) {
            let state = (*at, *position, *rotation, *speed, *turning);
            held.0.push((body, state));
        }
    }
}

fn put_back(held: Res<Held>, mut bodies: Query<Moving>) {
    for (body, state) in &held.0 {
        if let Ok((_, _, mut at, mut position, mut rotation, mut speed, mut turning)) =
            bodies.get_mut(*body)
        {
            (*at, *position, *rotation, *speed, *turning) = *state;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Held>()
        .add_systems(
            FixedFirst,
            hold.after(TransformEasingSystems::UpdateStart)
                .run_if(replaying),
        )
        .add_systems(
            FixedLast,
            put_back
                .before(TransformEasingSystems::UpdateEnd)
                .run_if(replaying),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::layers::{debris_layers, prop_layers};

    #[test]
    fn only_loose_bodies_sit_a_repeated_tick_out() {
        fn push(mut bodies: Query<(&mut Position, &mut LinearVelocity)>) {
            for (mut position, mut speed) in &mut bodies {
                position.y -= 1.0;
                speed.y -= 1.0;
            }
        }
        let mut app = App::new();
        app.init_resource::<Held>()
            .add_systems(Update, (hold, push, put_back).chain());
        let body = |layers: CollisionLayers| {
            (
                layers,
                Transform::from_xyz(0.0, 5.0, 0.0),
                Position(Vec3::Y * 5.0),
                Rotation::default(),
                LinearVelocity(Vec3::X * 9.0),
                AngularVelocity::ZERO,
            )
        };
        let wreck = app.world_mut().spawn(body(debris_layers())).id();
        let block = app.world_mut().spawn(body(prop_layers())).id();
        app.update();
        let height = |app: &App, e: Entity| app.world().get::<Position>(e).unwrap().y;
        assert_eq!(height(&app, wreck), 5.0);
        assert_eq!(height(&app, block), 4.0);
        let speed = app.world().get::<LinearVelocity>(wreck).unwrap();
        assert_eq!(speed.0, Vec3::X * 9.0);
    }
}
