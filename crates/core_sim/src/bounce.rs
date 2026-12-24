//! Loose things bounce once for every time they hit something.
//!
//! The physics works out the speed of an impact together with the contact, and keeps both for as long as the two
//! hardly move against each other. A ball that hops by less than a quarter of a unit never gets a new contact, so every
//! time it touched the ground it was thrown back by the speed of its first fall, and hopped for ever.

use crate::vehicle::Vehicle;
use avian3d::prelude::*;
use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        PhysicsSchedule,
        impact_speeds
            .after(PhysicsStepSystems::NarrowPhase)
            .before(PhysicsStepSystems::Solver),
    );
}

/// The speed at which two things come together now, for everything that bounces. Cars crash by rules of their own.
fn impact_speeds(
    mut contacts: ResMut<ContactGraph>,
    bodies: Query<(&LinearVelocity, &AngularVelocity)>,
    cars: Query<(), With<Vehicle>>,
) {
    // What stands still for good has no speed.
    let motion = |body: Entity| {
        bodies
            .get(body)
            .map_or((Vec3::ZERO, Vec3::ZERO), |(v, w)| (v.0, w.0))
    };
    for pair in contacts.iter_active_touching_mut() {
        let (Some(one), Some(two)) = (pair.body1, pair.body2) else {
            continue;
        };
        if cars.contains(one) || cars.contains(two) {
            continue;
        }
        let ((v1, w1), (v2, w2)) = (motion(one), motion(two));
        for manifold in pair.manifolds.iter_mut().filter(|m| m.restitution > 0.0) {
            let normal = manifold.normal;
            for point in &mut manifold.points {
                let apart = v2 - v1 + w2.cross(point.anchor2) - w1.cross(point.anchor1);
                point.normal_speed = apart.dot(normal);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use avian3d::prelude::*;
    use bevy::asset::AssetPlugin;
    use bevy::prelude::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// The first bounce is as high as the material says, every other one is lower, and then the ball lies still.
    #[test]
    fn a_ball_bounces_and_comes_to_rest() {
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
        app.finish();
        app.cleanup();
        let (radius, fall, bounce) = (2.0, 8.0, 0.4);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(200.0, 2.0, 200.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
            Restitution::new(bounce),
        ));
        let ball = app
            .world_mut()
            .spawn((
                RigidBody::Dynamic,
                Collider::sphere(radius),
                Transform::from_xyz(0.0, radius + fall, 0.0),
                Restitution::new(bounce),
            ))
            .id();
        let mut heights = Vec::new();
        for _ in 0..(8.0 / TICK) as usize {
            app.update();
            let at = app.world().get::<Position>(ball).expect("a ball");
            heights.push(at.y - radius);
        }
        let tops: Vec<f32> = heights
            .windows(3)
            .filter(|h| h[1] > h[0] && h[1] >= h[2] && h[1] > 0.02)
            .map(|h| h[1])
            .collect();
        let expected = fall * bounce * bounce;
        assert!(
            tops.first()
                .is_some_and(|top| (top / expected - 1.0).abs() < 0.3),
            "bounces to {tops:?} instead of {expected}"
        );
        assert!(tops.len() < 6, "it goes on hopping: {tops:?}");
        assert!(app.world().get::<Sleeping>(ball).is_some(), "still awake");
    }
}
