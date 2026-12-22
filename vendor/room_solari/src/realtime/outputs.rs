//! The two light textures the lighting pass writes when [`SolariLighting::split_output`] is on.

use super::SolariLighting;
use bevy_camera::MainPassResolutionOverride;
use bevy_ecs::{
    component::Component,
    entity::Entity,
    system::{Commands, Query, Res, ResMut},
};
use bevy_math::UVec2;
use bevy_render::{
    camera::ExtractedCamera,
    render_resource::{
        Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
        TextureViewDescriptor,
    },
    renderer::RenderDevice,
    texture::{CachedTexture, TextureCache},
};

/// Format of both textures of [`SolariOutputs`].
pub const SOLARI_OUTPUT_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// What the lighting pass produced, for a denoiser to clean up and composite. A render-world
/// component on the view, present only while [`SolariLighting::split_output`] is on.
///
/// Both textures are [`SOLARI_OUTPUT_FORMAT`], as large as the camera's viewport, and filled only in
/// the top left corner of `size` pixels (the internal resolution, see `MainPassResolutionOverride`).
/// Pixels with no surface (the sky) hold zero. The emission of surfaces is in neither: the
/// composite adds it from the G-buffer and multiplies the textures by the colours that
/// `lobe_albedos` in `room_solari::realtime::surface` returns for the pixel. The lighting pass
/// divides by the same function, so the two always match.
///
/// The textures are recycled every frame: use them in the frame they were made.
#[derive(Component, Clone)]
pub struct SolariOutputs {
    /// `rgb`: light the diffuse lobe reflects, divided by the diffuse albedo, multiplied by
    /// `view.exposure`. `a`: how far the ray that sampled the diffuse lobe travelled this frame, in
    /// world units; `60000` if it left the scene. `0` means this frame's ray went to the other lobe:
    /// the colour still counts, only the distance is unknown.
    pub diffuse: CachedTexture,
    /// `rgb`: light the specular lobe reflects, divided by the split-sum reflectance, multiplied by
    /// `view.exposure`. `a`: like `diffuse`, for the ray that sampled the specular lobe.
    pub specular: CachedTexture,
    /// Resolution the lighting pass worked at this frame.
    pub size: UVec2,
}

fn output_texture(
    texture_cache: &mut TextureCache,
    render_device: &RenderDevice,
    label: &'static str,
    size: UVec2,
) -> CachedTexture {
    texture_cache.get(
        render_device,
        TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: SOLARI_OUTPUT_FORMAT,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
    )
}

/// Hands the view this frame's pair of output textures, or takes them away again.
pub fn prepare_solari_outputs(
    views: Query<(
        Entity,
        &ExtractedCamera,
        &SolariLighting,
        Option<&MainPassResolutionOverride>,
    )>,
    mut texture_cache: ResMut<TextureCache>,
    render_device: Res<RenderDevice>,
    mut commands: Commands,
) {
    for (entity, camera, solari_lighting, resolution_override) in &views {
        let Some(full_size) = camera.physical_viewport_size else {
            continue;
        };
        if !solari_lighting.split_output {
            commands.entity(entity).remove::<SolariOutputs>();
            continue;
        }
        let size = resolution_override
            .map_or(full_size, |o| o.0)
            .min(full_size);
        commands.entity(entity).insert(SolariOutputs {
            diffuse: output_texture(
                &mut texture_cache,
                &render_device,
                "solari_output_diffuse",
                full_size,
            ),
            specular: output_texture(
                &mut texture_cache,
                &render_device,
                "solari_output_specular",
                full_size,
            ),
            size,
        });
    }
}

/// One-pixel textures for the output bindings while nothing is split: the bind group layout is the
/// same either way and a binding cannot be empty.
pub fn placeholder_output(render_device: &RenderDevice, label: &'static str) -> CachedTexture {
    let texture = render_device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: SOLARI_OUTPUT_FORMAT,
        usage: TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    });
    let default_view = texture.create_view(&TextureViewDescriptor::default());
    CachedTexture {
        texture,
        default_view,
    }
}
