//! Shows the clothes in the closet. How they hang and swing is worked out in `clothes.rs`.

use crate::ArenaEntity;
use crate::clothes::Clothes;
use asset_gen::prelude::*;
use asset_gen::soft;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use core_sim::prelude::Vehicle;
use render_rt::prelude::*;

/// Levels of detail of every part: most of the time the closet is far away.
const LEVELS: usize = 4;
/// The picture starts to be sharp this much in front of the car: that is how the camera sets its `LensFocus`.
const SHARP_BEFORE_CAR: f32 = 5.0;
/// Nobody looks at a car from further away. Such a view shows the room.
const FARTHEST: f32 = 60.0;

/// The clothes, and the entity that shows each of them.
#[derive(Resource)]
struct Closet {
    clothes: Clothes,
    shown: Vec<Entity>,
}

/// The lens and the car that the player looks at.
fn line_of_sight(eye: &GlobalTransform, focus: &LensFocus) -> [Vec3; 2] {
    let far = (focus.distance - focus.range + SHARP_BEFORE_CAR).clamp(0.0, FARTHEST);
    [eye.translation(), eye.translation() + eye.forward() * far]
}

/// A server that is built together with the game has this too, but no surfaces and nobody to see it.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn.run_if(resource_exists::<SurfaceLibrary>))
        .add_systems(Update, swing.run_if(resource_exists::<Closet>));
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    let clothes = Clothes::hung();
    let mut shown = Vec::new();
    for cloth in &clothes.0 {
        let garment = commands
            .spawn((
                Name::new(cloth.name),
                ArenaEntity,
                cloth.place(0.0, 0.0),
                Visibility::default(),
            ))
            .id();
        for part in soft::piece(cloth.name, Detail::Full).parts {
            let kind = part.surface.kind;
            let (levels, radius) = lod_meshes(&mut meshes, &part.mesh, kind, LEVELS);
            let look = visual_lods(levels, radius, &surfaces.get(part.surface));
            commands.spawn((look, part.transform, ChildOf(garment)));
        }
        shown.push(garment);
    }
    commands.insert_resource(Closet { clothes, shown });
}

fn swing(
    time: Res<Time>,
    cars: Query<(&GlobalTransform, &LinearVelocity), With<Vehicle>>,
    cameras: Query<(&GlobalTransform, &LensFocus), With<GameCamera>>,
    mut closet: ResMut<Closet>,
    mut places: Query<&mut Transform>,
) {
    let cars: Vec<(Vec3, Vec3)> = cars
        .iter()
        .map(|(car, velocity)| (car.translation(), velocity.0))
        .collect();
    let sight = cameras
        .iter()
        .next()
        .map(|(eye, focus)| line_of_sight(eye, focus));
    let Closet { clothes, shown } = &mut *closet;
    clothes.step(&cars, sight, time.delta_secs());
    for (cloth, garment) in clothes.0.iter().zip(shown) {
        if let Ok(mut at) = places.get_mut(*garment) {
            at.set_if_neq(cloth.place(cloth.angle, cloth.lift));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_car_stands_where_the_picture_starts_to_be_sharp() {
        let eye = GlobalTransform::from(
            Transform::from_xyz(0.0, 14.0, 20.0).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
        );
        let focus = LensFocus {
            distance: 40.0,
            range: 24.0,
            ..default()
        };
        let [lens, car] = line_of_sight(&eye, &focus);
        assert_eq!(lens, eye.translation());
        assert!((lens.distance(car) - 21.0).abs() < 1e-3);
        assert!(car.z.abs() < 3.0, "{car}");
    }
}
