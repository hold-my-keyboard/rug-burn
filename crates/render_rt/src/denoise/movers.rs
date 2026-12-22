//! Keeps track of what moves in the scene.
//!
//! A car's shadow, its headlights on the floor and its reflection there move with the car, not with
//! the floor. To find them in last frame's picture the denoiser needs the car's own movement.

use super::state::{MOVERS, MoverParams};
use bevy::camera::primitives::Aabb;
use bevy::ecs::entity::EntityHashMap;
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;

/// Movement below this (world units, over the size of the thing) is none.
const STILL: f32 = 1.0e-3;

/// Something that moves as a whole: a car with everything on it, a ball, the blades of a fan.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mover {
    pub center: Vec3,
    pub radius: f32,
    /// Takes a point fixed to the thing from where it is to where it was last frame.
    pub back: Affine3A,
}

/// Everything that moved since the last frame.
#[derive(Resource, Clone, Debug, Default, ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub(super) struct Movers(Vec<Mover>);

impl Movers {
    /// The movers that matter most for a camera at `eye`: large and near ones. Positions become
    /// relative to it.
    pub(super) fn for_view(&self, eye: Vec3) -> ([MoverParams; MOVERS], u32) {
        let importance = |m: &Mover| m.radius / (m.center.distance(eye) + 1.0);
        let mut best: Vec<&Mover> = self.0.iter().collect();
        best.sort_by(|a, b| importance(b).total_cmp(&importance(a)));
        let count = best.len().min(MOVERS);
        let mut params = [MoverParams::default(); MOVERS];
        for (slot, mover) in params.iter_mut().zip(best) {
            let to_eye = Affine3A::from_translation(-eye);
            let back = to_eye * mover.back * to_eye.inverse();
            let rows = back.matrix3.transpose();
            *slot = MoverParams {
                center: (mover.center - eye).extend(mover.radius),
                back_x: Vec3::from(rows.x_axis).extend(back.translation.x),
                back_y: Vec3::from(rows.y_axis).extend(back.translation.y),
                back_z: Vec3::from(rows.z_axis).extend(back.translation.z),
            };
        }
        (params, count as u32)
    }
}

/// Finds the root of every mesh that moved (the topmost parent that moved too) and its step.
pub(super) fn track_movers(
    mut movers: ResMut<Movers>,
    mut before: Local<EntityHashMap<Affine3A>>,
    mut sizes: Local<EntityHashMap<f32>>,
    moved: Query<
        (Entity, &GlobalTransform, Option<&Aabb>),
        (With<Mesh3d>, Changed<GlobalTransform>),
    >,
    tree: Query<(Ref<GlobalTransform>, Option<&ChildOf>)>,
) {
    sizes.clear();
    for (entity, place, bounds) in &moved {
        let mut root = entity;
        let mut at = entity;
        while let Ok((_, Some(child_of))) = tree.get(at) {
            at = child_of.parent();
            if tree
                .get(at)
                .is_ok_and(|(transform, _)| transform.is_changed())
            {
                root = at;
            }
        }
        let Ok((root_place, _)) = tree.get(root) else {
            continue;
        };
        let own = bounds.map_or(0.0, |b| {
            Vec3::from(b.center).length() + Vec3::from(b.half_extents).length()
        }) * place.scale().max_element();
        let reach = place.translation().distance(root_place.translation()) + own;
        let size = sizes.entry(root).or_default();
        *size = size.max(reach);
    }

    movers.0.clear();
    let mut now = EntityHashMap::default();
    for (&root, &radius) in sizes.iter() {
        let Ok((place, _)) = tree.get(root) else {
            continue;
        };
        let place = place.affine();
        now.insert(root, place);
        let Some(last) = before.get(&root) else {
            continue;
        };
        let back = *last * place.inverse();
        let center = Vec3::from(place.translation);
        let step = back.transform_point3(center).distance(center);
        let turn = Vec3::from(back.matrix3.x_axis).distance(Vec3::X)
            + Vec3::from(back.matrix3.y_axis).distance(Vec3::Y);
        if back.is_finite() && step + turn * radius > STILL {
            movers.0.push(Mover {
                center,
                radius,
                back,
            });
        }
    }
    *before = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<Movers>()
            .add_systems(Last, track_movers);
        app
    }

    #[test]
    fn a_car_is_one_mover_with_its_exact_step() {
        let mut app = app();
        let car = app
            .world_mut()
            .spawn(Transform::from_xyz(10.0, 0.0, 0.0))
            .id();
        let wheel = app
            .world_mut()
            .spawn((
                Mesh3d::default(),
                Transform::from_xyz(2.0, 1.0, 0.0),
                ChildOf(car),
            ))
            .id();
        app.world_mut()
            .spawn((Mesh3d::default(), Transform::default()));
        app.update();
        for step in 1..4 {
            let world = app.world_mut();
            *world.get_mut::<Transform>(car).unwrap() =
                Transform::from_xyz(10.0 + step as f32, 0.0, 0.0);
            world.get_mut::<Transform>(wheel).unwrap().rotate_x(0.5);
            app.update();
        }
        let movers = app.world().resource::<Movers>();
        assert_eq!(movers.0.len(), 1);
        let back = movers.0[0].back;
        let point = Vec3::new(13.0, 0.0, 5.0);
        assert!((back.transform_point3(point) - Vec3::new(12.0, 0.0, 5.0)).length() < 1.0e-4);

        let eye = Vec3::new(100.0, 50.0, -20.0);
        let (params, count) = movers.for_view(eye);
        assert_eq!(count, 1);
        let p = (point - eye).extend(1.0);
        let m = params[0];
        let there = Vec3::new(m.back_x.dot(p), m.back_y.dot(p), m.back_z.dot(p)) + eye;
        assert!((there - Vec3::new(12.0, 0.0, 5.0)).length() < 1.0e-3);
    }

    #[test]
    fn things_that_stopped_are_forgotten() {
        let mut app = app();
        let ball = app
            .world_mut()
            .spawn((Mesh3d::default(), Transform::default()))
            .id();
        app.update();
        app.world_mut()
            .get_mut::<Transform>(ball)
            .unwrap()
            .translation
            .x = 1.0;
        app.update();
        assert_eq!(app.world().resource::<Movers>().0.len(), 1);
        app.update();
        app.update();
        assert!(app.world().resource::<Movers>().0.is_empty());
    }
}
