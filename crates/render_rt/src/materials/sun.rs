//! Tells car paint where the sun stands: metal flakes glitter around its reflection.

use super::toy::ToyMaterial;
use crate::surfaces::SurfaceLibrary;
use bevy::prelude::*;

/// Hands the direction towards the brightest sun to every paint job that does not know it yet. Zero
/// stands for a room without sun.
fn follow_sun(
    suns: Query<(&DirectionalLight, &GlobalTransform)>,
    library: Res<SurfaceLibrary>,
    mut toys: ResMut<Assets<ToyMaterial>>,
    mut known: Local<Vec3>,
) {
    let sun = suns
        .iter()
        .filter(|(light, _)| light.illuminance > 0.0)
        .max_by(|(a, _), (b, _)| a.illuminance.total_cmp(&b.illuminance))
        .map_or(Vec3::ZERO, |(_, place)| *place.back());
    if *known != sun || library.is_changed() {
        *known = sun;
        library.show_sun(sun, &mut toys);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, follow_sun.after(TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surfaces::Surfaces;
    use asset_gen::prelude::*;
    use bevy::ecs::system::RunSystemOnce;
    use core_sim::loadout::PaintJob;

    #[test]
    fn paint_learns_where_the_sun_is() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<ToyMaterial>()
            .init_asset::<StandardMaterial>()
            .init_resource::<SurfaceLibrary>()
            .add_systems(PostUpdate, follow_sun);
        let paint = app
            .world_mut()
            .run_system_once(|mut surfaces: Surfaces| {
                surfaces.paint(
                    SurfaceKind::BodyPaint.into(),
                    &PaintJob::default(),
                    Vec3::ONE,
                )
            })
            .expect("the system runs");
        let sun_of = |app: &App| {
            let toys = app.world().resource::<Assets<ToyMaterial>>();
            toys.get(&paint.toy).expect("the material").uniform.sun
        };
        app.update();
        assert_eq!(sun_of(&app), Vec4::ZERO, "no sun yet");
        let down = Transform::default().looking_to(Vec3::NEG_Y, Vec3::Z);
        app.world_mut()
            .spawn((DirectionalLight::default(), GlobalTransform::from(down)));
        let dark = DirectionalLight {
            illuminance: 0.0,
            ..default()
        };
        app.world_mut().spawn((dark, GlobalTransform::IDENTITY));
        app.update();
        assert!(sun_of(&app).distance(Vec4::Y) < 1e-4);
    }
}
