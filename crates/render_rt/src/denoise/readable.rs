//! Keeps the player's own car readable where the room has no light for it.
//!
//! Under the bed or behind the dresser a dark car in front of the bright room is a hole in the picture.
//! `composite.wesl` gives everything inside the box around that one car a little soft light and a thin
//! rim, and less of both the more light it gets anyway. The room around it stays as dark as it is.

use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;

/// Put this on the car the player drives. Only the first one found counts.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct KeepReadable {
    /// Width, height and length of the box around the car, weapons included. It stands on the entity's
    /// origin, `y` points up and `z` along the car.
    pub size: Vec3,
}

/// From the world into the box of the player's car, where every side is one unit from the middle.
#[derive(Resource, Clone, Copy, Debug, Default, ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub(super) struct ReadableBox(Option<Affine3A>);

impl ReadableBox {
    /// Rows of the matrix for points relative to a camera at `eye`. All zero without a car.
    pub(super) fn for_view(&self, eye: Vec3) -> [Vec4; 3] {
        let Some(box_from_world) = self.0 else {
            return [Vec4::ZERO; 3];
        };
        let box_from_view = box_from_world * Affine3A::from_translation(eye);
        let rows = box_from_view.matrix3.transpose();
        let shift = box_from_view.translation;
        [
            Vec3::from(rows.x_axis).extend(shift.x),
            Vec3::from(rows.y_axis).extend(shift.y),
            Vec3::from(rows.z_axis).extend(shift.z),
        ]
    }
}

/// Notes where the car is drawn this frame.
pub(super) fn track_readable(
    mut readable: ResMut<ReadableBox>,
    cars: Query<(&KeepReadable, &GlobalTransform)>,
) {
    readable.0 = cars.iter().next().and_then(|(car, place)| {
        let half = car.size / 2.0;
        let world_from_box = place.affine()
            * Affine3A::from_scale_rotation_translation(half, Quat::IDENTITY, Vec3::Y * half.y);
        // A car without height, or one that has just been scaled to nothing, has no inside.
        let volume = world_from_box.matrix3.determinant().abs();
        (volume > 1.0e-6 && volume.is_finite()).then(|| world_from_box.inverse())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn into_box(rows: [Vec4; 3], point: Vec3) -> Vec3 {
        let p = point.extend(1.0);
        Vec3::new(rows[0].dot(p), rows[1].dot(p), rows[2].dot(p))
    }

    #[test]
    fn the_box_stands_on_the_ground_and_turns_with_the_car() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<ReadableBox>()
            .add_systems(Last, track_readable);
        let eye = Vec3::new(50.0, 20.0, -10.0);
        app.update();
        let nobody = app.world().resource::<ReadableBox>().for_view(eye);
        assert_eq!(nobody, [Vec4::ZERO; 3]);

        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        app.world_mut().spawn((
            KeepReadable {
                size: Vec3::new(4.0, 3.0, 8.0),
            },
            Transform::from_xyz(10.0, 1.0, 5.0).with_rotation(quarter),
        ));
        app.update();
        let rows = app.world().resource::<ReadableBox>().for_view(eye);
        // Its own forward end on the ground, which after the turn lies along x.
        let nose = Vec3::new(10.0, 1.0, 5.0) + quarter * Vec3::new(0.0, 0.0, -4.0);
        assert!(into_box(rows, nose - eye).distance(Vec3::new(0.0, -1.0, -1.0)) < 1.0e-4);
        let roof = Vec3::new(10.0, 4.0, 5.0) + quarter * Vec3::new(2.0, 0.0, 0.0);
        assert!(into_box(rows, roof - eye).distance(Vec3::new(1.0, 1.0, 0.0)) < 1.0e-4);
    }

    #[test]
    fn a_flat_car_is_no_car() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<ReadableBox>()
            .add_systems(Last, track_readable);
        app.world_mut()
            .spawn((KeepReadable { size: Vec3::ZERO }, Transform::default()));
        app.update();
        let rows = app.world().resource::<ReadableBox>().for_view(Vec3::ZERO);
        assert_eq!(rows, [Vec4::ZERO; 3]);
    }
}
