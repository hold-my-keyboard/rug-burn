use super::{
    RaytracingMaterial3d, RaytracingMesh3d, RaytracingSceneBindings, SkyPortal, types::hit_material,
};
use bevy_asset::{AssetEvent, AssetId, Assets, Handle};
use bevy_camera::{Camera, visibility::InheritedVisibility};
use bevy_color::ColorToComponents;
use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    lifecycle::RemovedComponents,
    message::MessageReader,
    query::{Added, Changed, Or, With},
    resource::Resource,
    system::{Commands, Query, Res, ResMut},
};
use bevy_image::Image;
use bevy_light::{
    DirectionalLight, EnvironmentMapLight, GeneratedEnvironmentMapLight, PointLight, SpotLight,
    SunDisk,
};
use bevy_math::{Quat, Vec3};
use bevy_pbr::{MeshMaterial3d, StandardMaterial};
use bevy_platform::collections::HashMap;
use bevy_render::{Extract, sync_world::RenderEntity};
use bevy_transform::components::GlobalTransform;
use bevy_utils::once;
use tracing::warn;

/// Whether rays see an instance. The render-world copy of [`InheritedVisibility`].
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct RaytracingVisible(pub bool);

impl RaytracingVisible {
    fn new(visibility: Option<&InheritedVisibility>) -> Self {
        Self(visibility.is_none_or(|v| v.get()))
    }
}

/// Creates or removes components in the render world related to raytracing instances.
pub fn extract_raytracing_scene_structural(
    new_instances: Extract<
        Query<
            (
                RenderEntity,
                &RaytracingMesh3d,
                Option<&RaytracingMaterial3d>,
                Option<&MeshMaterial3d<StandardMaterial>>,
                &GlobalTransform,
                Option<&InheritedVisibility>,
            ),
            Added<RaytracingMesh3d>,
        >,
    >,
    mut removed_raytracing_meshes: Extract<RemovedComponents<RaytracingMesh3d>>,
    render_entities: Extract<Query<RenderEntity>>,
    mut commands: Commands,
) {
    // Process removed components before additions, that way it properly handles same-frame removal->insertion
    for main_entity in removed_raytracing_meshes.read() {
        if let Ok(render_entity) = render_entities.get(main_entity) {
            commands.entity(render_entity).remove::<RaytracingMesh3d>();
        }
    }

    for (render_entity, mesh, own, raster, transform, visibility) in &new_instances {
        commands.entity(render_entity).insert((
            mesh.clone(),
            hit_material(own, raster).unwrap_or_default(),
            *transform,
            RaytracingVisible::new(visibility),
        ));
    }
}

/// Hides and shows existing raytracing instances.
pub fn extract_raytracing_scene_visibility(
    main_instances: Extract<
        Query<
            (RenderEntity, &InheritedVisibility),
            (Changed<InheritedVisibility>, With<RaytracingMesh3d>),
        >,
    >,
    mut render_instances: Query<&mut RaytracingVisible>,
) {
    for (render_entity, visibility) in &main_instances {
        if let Ok(mut visible) = render_instances.get_mut(render_entity) {
            visible.set_if_neq(RaytracingVisible(visibility.get()));
        }
    }
}

/// Copies the transforms of moved raytracing instances from the main world
/// straight into their GPU buffers.
pub fn extract_raytracing_scene_transforms(
    main_instances: Extract<
        Query<(RenderEntity, &GlobalTransform), (Changed<GlobalTransform>, With<RaytracingMesh3d>)>,
    >,
    bindings: Res<RaytracingSceneBindings>,
) {
    main_instances
        .par_iter()
        .for_each(|(render_entity, transform)| {
            bindings.move_instance(render_entity, transform);
        });
}

/// Updates the mesh and material of existing raytracing instances in the render world.
pub fn extract_raytracing_scene_meshes_and_materials(
    main_instances: Extract<
        Query<
            (
                RenderEntity,
                &RaytracingMesh3d,
                Option<&RaytracingMaterial3d>,
                Option<&MeshMaterial3d<StandardMaterial>>,
            ),
            Or<(
                Changed<RaytracingMesh3d>,
                Changed<RaytracingMaterial3d>,
                Changed<MeshMaterial3d<StandardMaterial>>,
            )>,
        >,
    >,
    mut render_instances: Query<(&mut RaytracingMesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (render_entity, new_mesh, own, raster) in &main_instances {
        if let Ok((mut mesh, mut material)) = render_instances.get_mut(render_entity) {
            *mesh = new_mesh.clone();
            *material = hit_material(own, raster).unwrap_or_default();
        }
    }
}

/// The set of [`StandardMaterial`] in the scene, mirrored into the render world.
#[derive(Resource, Default)]
pub struct StandardMaterialAssets {
    materials: HashMap<AssetId<StandardMaterial>, StandardMaterial>,
    /// Materials added or modified this frame.
    pub changed: Vec<AssetId<StandardMaterial>>,
    /// Materials removed this frame.
    pub removed: Vec<AssetId<StandardMaterial>>,
}

impl StandardMaterialAssets {
    pub fn get(&self, id: &AssetId<StandardMaterial>) -> Option<&StandardMaterial> {
        self.materials.get(id)
    }
}

/// Keeps [`StandardMaterialAssets`] up to date in the render world.
pub fn extract_raytracing_material_assets(
    main_materials: Extract<Res<Assets<StandardMaterial>>>,
    mut render_materials: ResMut<StandardMaterialAssets>,
    mut events: Extract<MessageReader<AssetEvent<StandardMaterial>>>,
) {
    let render_materials = &mut *render_materials;

    render_materials.changed.clear();
    render_materials.removed.clear();

    for event in events.read() {
        match event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                if let Some(material) = main_materials.get(*id) {
                    render_materials.materials.insert(*id, material.clone());
                    render_materials.changed.push(*id);
                }
            }
            AssetEvent::Removed { id } => {
                render_materials.materials.remove(id);
                render_materials.removed.push(*id);
            }
            AssetEvent::Unused { .. } | AssetEvent::LoadedWithDependencies { .. } => {}
        }
    }
}

/// A [`PointLight`] or [`SpotLight`], in world space.
pub struct ExtractedLamp {
    pub position: Vec3,
    /// Candela, coloured.
    pub intensity: Vec3,
    /// Light reaches no further than this.
    pub range: f32,
    /// Radius of the bulb: the larger, the softer the shadows.
    pub radius: f32,
    /// Direction and the inner and outer half angle of a spot light.
    pub cone: Option<(Vec3, f32, f32)>,
}

/// A [`DirectionalLight`].
pub struct ExtractedSun {
    /// Points from the scene to the sun.
    pub direction: Vec3,
    /// Lux, coloured.
    pub illuminance: Vec3,
    /// Half the angle the disc covers, in radians.
    pub angular_radius: f32,
}

/// Every light of the main world that rays have to know about, gathered anew each frame.
///
/// Bevy's own extraction is no help here: it drops lights that light nothing in view, but those
/// still show in reflections and in the light that bounces around.
#[derive(Resource, Default)]
pub struct ExtractedRaytracingLights {
    pub lamps: Vec<ExtractedLamp>,
    pub suns: Vec<ExtractedSun>,
    pub portals: Vec<(SkyPortal, GlobalTransform)>,
}

/// Fills [`ExtractedRaytracingLights`] with the lights that are switched on.
pub fn extract_raytracing_lights(
    point_lights: Extract<Query<(&PointLight, &GlobalTransform, Option<&InheritedVisibility>)>>,
    spot_lights: Extract<Query<(&SpotLight, &GlobalTransform, Option<&InheritedVisibility>)>>,
    directional_lights: Extract<
        Query<(
            &DirectionalLight,
            &GlobalTransform,
            Option<&InheritedVisibility>,
            Option<&SunDisk>,
        )>,
    >,
    portals: Extract<Query<(&SkyPortal, &GlobalTransform, Option<&InheritedVisibility>)>>,
    mut lights: ResMut<ExtractedRaytracingLights>,
) {
    let lights = &mut *lights;
    let on = |visibility: Option<&InheritedVisibility>| visibility.is_none_or(|v| v.get());
    let shines = |light: Vec3| light.is_finite() && light.max_element() > 0.0;

    lights.lamps.clear();
    for (light, transform, visibility) in &point_lights {
        let intensity = light.color.to_linear().to_vec3() * light.intensity / LUMENS_PER_CANDELA;
        if on(visibility) && shines(intensity) && light.range > 0.0 {
            lights.lamps.push(ExtractedLamp {
                position: transform.translation(),
                intensity,
                range: light.range,
                radius: light.radius,
                cone: None,
            });
        }
    }
    for (light, transform, visibility) in &spot_lights {
        let intensity = light.color.to_linear().to_vec3() * light.intensity / LUMENS_PER_CANDELA;
        if on(visibility) && shines(intensity) && light.range > 0.0 {
            lights.lamps.push(ExtractedLamp {
                position: transform.translation(),
                intensity,
                range: light.range,
                radius: light.radius,
                cone: Some((
                    transform.forward().into(),
                    light.inner_angle,
                    light.outer_angle,
                )),
            });
        }
    }

    lights.suns.clear();
    for (light, transform, visibility, disk) in &directional_lights {
        let illuminance = light.color.to_linear().to_vec3() * light.illuminance;
        if on(visibility) && shines(illuminance) {
            lights.suns.push(ExtractedSun {
                direction: transform.back().into(),
                illuminance,
                angular_radius: disk.map_or(SunDisk::EARTH.angular_size, |disk| disk.angular_size)
                    / 2.0,
            });
        }
    }

    lights.portals.clear();
    lights.portals.extend(
        portals
            .iter()
            .filter(|(.., visibility)| on(*visibility))
            .map(|(portal, transform, _)| (*portal, *transform)),
    );
}

/// Bevy spreads the lumens of a lamp over the whole sphere, for spot lights too.
const LUMENS_PER_CANDELA: f32 = 4.0 * core::f32::consts::PI;

#[derive(Resource, Default, Clone, PartialEq)]
pub struct ExtractedEnvironmentMapLight {
    pub cubemap: Option<Handle<Image>>,
    pub intensity: f32,
    pub rotation: Quat,
}

/// Finds the environment map light to use for the raytraced scene, if any.
pub fn extract_raytracing_environment_map_light(
    cameras: Extract<
        Query<(
            &Camera,
            Option<&GeneratedEnvironmentMapLight>,
            Option<&EnvironmentMapLight>,
        )>,
    >,
    mut environment_map_light: ResMut<ExtractedEnvironmentMapLight>,
) {
    let mut extracted_env_map_light = ExtractedEnvironmentMapLight::default();

    for (camera, generated, pregenerated) in &cameras {
        if !camera.is_active {
            continue;
        }

        let env_map_light = match (generated, pregenerated) {
            (Some(generated), _) => ExtractedEnvironmentMapLight {
                cubemap: Some(generated.environment_map.clone()),
                intensity: generated.intensity,
                rotation: generated.rotation,
            },
            (None, Some(pregenerated)) => ExtractedEnvironmentMapLight {
                cubemap: Some(pregenerated.specular_map.clone()),
                intensity: pregenerated.intensity,
                rotation: pregenerated.rotation,
            },
            (None, None) => continue,
        };

        if extracted_env_map_light.cubemap.is_none() {
            extracted_env_map_light = env_map_light;
        } else if extracted_env_map_light != env_map_light {
            once!(warn!(
                "bevy_solari only supports a single environment light for the whole scene, but \
                 multiple cameras have differing environment lights. Using the first one found."
            ));
        }
    }

    *environment_map_light = extracted_env_map_light;
}
