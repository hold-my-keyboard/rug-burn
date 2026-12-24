//! Render world systems that run before the frame is drawn: they size the internal picture, move
//! the jitter along and make sure the buffers exist.

use super::jitter;
use super::pipelines::{AUX_FORMAT, COLOR_FORMAT, GEOMETRY_FORMAT};
use super::state::{
    Target, UpscaleFrame, UpscaleHistory, UpscaleView, Upscaler, previous_from_now,
};
use bevy::camera::{Camera, CameraMainTextureUsages, MainPassResolutionOverride};
use bevy::core_pipeline::prepass::PreviousViewData;
use bevy::diagnostic::FrameCount;
use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::MainWorld;
use bevy::render::camera::{ExtractedCamera, MipBias, TemporalJitter};
use bevy::render::render_resource::{
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use bevy::render::renderer::RenderDevice;
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::TextureCache;
use bevy::render::view::ExtractedView;

/// Copies the upscaler settings of every active camera into the render world.
pub(super) fn extract_upscaler(mut commands: Commands, mut main_world: ResMut<MainWorld>) {
    let mut cameras = main_world.query::<(RenderEntity, &Camera, Option<&mut Upscaler>)>();
    for (entity, camera, upscaler) in cameras.iter_mut(&mut main_world) {
        let Ok(mut entity) = commands.get_entity(entity) else {
            continue;
        };
        match upscaler {
            Some(mut upscaler) if camera.is_active => {
                entity.insert(upscaler.clone());
                upscaler.reset = false;
            }
            _ => {
                entity.remove::<super::state::RenderParts>();
            }
        }
    }
}

/// Picks this frame's internal size and jitter and tells the main passes to draw that small.
pub(super) fn prepare_views(
    mut commands: Commands,
    frame: Res<FrameCount>,
    mut views: Query<(
        Entity,
        &ExtractedCamera,
        &ExtractedView,
        &Upscaler,
        &mut TemporalJitter,
        &mut MipBias,
        &mut CameraMainTextureUsages,
        Option<&UpscaleHistory>,
        Option<&PreviousViewData>,
    )>,
) {
    for (entity, camera, view, upscaler, mut jitter, mut mip_bias, mut usages, history, previous) in
        &mut views
    {
        let Some(screen) = camera.physical_viewport_size else {
            continue;
        };
        if view.viewport.xy() != UVec2::ZERO {
            warn_once!("the upscaler needs a camera that fills its render target");
        }
        // The compute passes write the main texture directly.
        usages.0 |= TextureUsages::STORAGE_BINDING;

        let scale = upscaler.scale.clamp(0.25, 1.0);
        let max_scale = upscaler.max_scale.clamp(scale, 1.0);
        let picture = upscaler.picture_size(screen);
        let internal = jitter::internal_size(picture, scale);
        jitter.offset = jitter::offset(frame.0, scale);
        mip_bias.0 = jitter::mip_bias(scale);
        if upscaler.reset
            && let Some(history) = history
        {
            history.invalidate();
        }
        let near = view.clip_from_view.w_axis.z;
        let world_from_view = view.world_from_view.to_matrix();
        let previous_from_view = previous.map_or(view.clip_from_view, |previous| {
            previous.clip_from_world * world_from_view
        });
        commands.entity(entity).insert((
            MainPassResolutionOverride(internal),
            UpscaleView {
                internal,
                picture,
                screen,
                capacity: jitter::internal_size(picture, max_scale),
                jitter: jitter.offset,
                depth_near: near,
                sharpness: upscaler.sharpness.clamp(0.0, 1.0),
                max_accumulation: upscaler.max_accumulation.max(1.0),
                previous_from_now: previous_from_now(&view.clip_from_view, &previous_from_view),
            },
        ));
    }
}

fn target(
    device: &RenderDevice,
    label: &'static str,
    size: UVec2,
    format: TextureFormat,
) -> Target {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: size.to_extents(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::STORAGE_BINDING
            | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&TextureViewDescriptor::default());
    Target { view }
}

fn pair(
    device: &RenderDevice,
    label: &'static str,
    size: UVec2,
    format: TextureFormat,
) -> [Target; 2] {
    [
        target(device, label, size, format),
        target(device, label, size, format),
    ]
}

/// Makes the history when it is missing or the wrong size and the textures of this frame.
pub(super) fn prepare_textures(
    mut commands: Commands,
    device: Res<RenderDevice>,
    mut cache: ResMut<TextureCache>,
    views: Query<(
        Entity,
        &UpscaleView,
        &ExtractedView,
        Option<&UpscaleHistory>,
    )>,
) {
    for (entity, frame, view, history) in &views {
        let usable =
            history.is_some_and(|h| h.picture == frame.picture && h.capacity == frame.capacity);
        if !usable {
            commands.entity(entity).insert(UpscaleHistory::new(
                frame.picture,
                frame.capacity,
                pair(&device, "upscale_history", frame.picture, COLOR_FORMAT),
                pair(&device, "upscale_lock", frame.picture, AUX_FORMAT),
                pair(&device, "upscale_surface", frame.capacity, GEOMETRY_FORMAT),
            ));
        }
        let mut transient = |label: &'static str, format: TextureFormat| {
            cache.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: frame.capacity.to_extents(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING
                        | TextureUsages::STORAGE_BINDING
                        | TextureUsages::COPY_DST,
                    view_formats: &[],
                },
            )
        };
        commands.entity(entity).insert(UpscaleFrame {
            opaque: transient("upscale_opaque_color", view.target_format),
            picture: transient("upscale_picture", COLOR_FORMAT),
            path: transient("upscale_path", GEOMETRY_FORMAT),
        });
    }
}
