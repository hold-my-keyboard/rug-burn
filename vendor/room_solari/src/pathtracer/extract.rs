use super::{Pathtracer, prepare::PathtracerAccumulationTexture};
use bevy_camera::Camera;
use bevy_ecs::{
    entity::EntityHashMap,
    system::{Commands, Local, Query},
};
use bevy_math::{Affine3A, Mat4};
use bevy_render::{Extract, sync_world::RenderEntity};
use bevy_transform::components::GlobalTransform;

/// Hands the path tracer over to the render world, and starts it over whenever the camera looks
/// somewhere else.
pub fn extract_pathtracer(
    cameras_3d: Extract<Query<(RenderEntity, &Camera, &GlobalTransform, Option<&Pathtracer>)>>,
    mut last_views: Local<EntityHashMap<(Affine3A, Mat4)>>,
    mut commands: Commands,
) {
    for (entity, camera, transform, pathtracer) in &cameras_3d {
        let Ok(mut entity_commands) = commands.get_entity(entity) else {
            continue;
        };
        if let Some(pathtracer) = pathtracer
            && camera.is_active
        {
            // Compared by value: many camera systems write the same transform every frame.
            let view = (transform.affine(), camera.clip_from_view());
            let mut pathtracer = pathtracer.clone();
            pathtracer.reset |= last_views.insert(entity, view) != Some(view);
            entity_commands.insert(pathtracer);
        } else {
            last_views.remove(&entity);
            entity_commands.remove::<(Pathtracer, PathtracerAccumulationTexture)>();
        }
    }
}
