//! Render world system that runs before the frame is drawn: it notes how the camera sees and makes
//! sure the textures exist.

use super::movers::Movers;
use super::pipelines::{FACTS_FORMAT, GUIDE_FORMAT, LIGHT_FORMAT, SLOPE_FORMAT, SUMS_FORMAT};
use super::readable::ReadableBox;
use super::state::{
    DenoiseFrame, DenoiseHistory, DenoiseView, Denoiser, Generation, Lens, internal_size,
};
use crate::upscale::{UpscaleView, Upscaler};
use bevy::camera::MainPassResolutionOverride;
use bevy::diagnostic::FrameCount;
use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, TemporalJitter};
use bevy::render::render_resource::{
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};
use bevy::render::renderer::RenderDevice;
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::ExtractedView;

/// Side of a tile in pixels, as `TILE` in `common.wesl`.
pub(super) const TILE: u32 = 8;

fn descriptor(
    label: &'static str,
    size: UVec2,
    format: TextureFormat,
) -> TextureDescriptor<'static> {
    TextureDescriptor {
        label: Some(label),
        size: size.to_extents(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    }
}

fn generation(device: &RenderDevice, size: UVec2) -> Generation {
    let make = |label: &'static str, format: TextureFormat| -> TextureView {
        device
            .create_texture(&descriptor(label, size, format))
            .create_view(&TextureViewDescriptor::default())
    };
    Generation {
        guide: make("denoise_guide", GUIDE_FORMAT),
        diffuse: make("denoise_diffuse_history", LIGHT_FORMAT),
        specular: make("denoise_specular_history", LIGHT_FORMAT),
        facts: make("denoise_facts_history", FACTS_FORMAT),
    }
}

/// Makes the history when it is missing or the wrong size and the textures of this frame.
pub(super) fn prepare_textures(
    mut commands: Commands,
    device: Res<RenderDevice>,
    frame: Res<FrameCount>,
    movers: Res<Movers>,
    readable: Res<ReadableBox>,
    mut cache: ResMut<TextureCache>,
    views: Query<
        (
            Entity,
            &ExtractedCamera,
            &ExtractedView,
            Option<&MainPassResolutionOverride>,
            Option<&TemporalJitter>,
            Option<&Upscaler>,
            Option<&UpscaleView>,
            Option<&DenoiseHistory>,
        ),
        With<Denoiser>,
    >,
) {
    for (entity, camera, view, smaller, jitter, upscaler, upscale, history) in &views {
        let Some(viewport) = camera.physical_viewport_size else {
            continue;
        };
        let size = internal_size(viewport, smaller);
        let capacity = upscale.map_or(size, |u| u.capacity).max(size);
        let lens = Lens::new(
            &view.clip_from_view,
            &view.world_from_view,
            size,
            jitter.map_or(Vec2::ZERO, |j| j.offset),
            camera.exposure,
        );
        match history {
            Some(history) if history.capacity == capacity => {
                if upscaler.is_some_and(|u| u.reset) {
                    history.forget();
                }
            }
            _ => {
                commands.entity(entity).insert(DenoiseHistory::new(
                    capacity,
                    std::array::from_fn(|_| generation(&device, capacity)),
                ));
            }
        }
        let mut make = |label: &'static str, size: UVec2, format: TextureFormat| -> CachedTexture {
            cache.get(&device, descriptor(label, size, format))
        };
        let tiles = capacity.map(|side| side.div_ceil(TILE));
        commands.entity(entity).insert((
            DenoiseView {
                lens,
                capacity,
                frame: frame.0,
                movers: movers.for_view(lens.position),
                own_car: readable.for_view(lens.position),
            },
            DenoiseFrame {
                slope: make("denoise_slope", capacity, SLOPE_FORMAT),
                diffuse: [
                    make("denoise_diffuse_a", capacity, LIGHT_FORMAT),
                    make("denoise_diffuse_b", capacity, LIGHT_FORMAT),
                ],
                specular: [
                    make("denoise_specular_a", capacity, LIGHT_FORMAT),
                    make("denoise_specular_b", capacity, LIGHT_FORMAT),
                ],
                facts: make("denoise_facts", capacity, FACTS_FORMAT),
                tile_sums: [
                    make("denoise_tiles_diffuse", tiles, SUMS_FORMAT),
                    make("denoise_tiles_specular", tiles, SUMS_FORMAT),
                    make("denoise_tiles_spread", tiles, SUMS_FORMAT),
                ],
                change: [
                    make("denoise_change_diffuse", tiles, LIGHT_FORMAT),
                    make("denoise_change_specular", tiles, LIGHT_FORMAT),
                ],
            },
        ));
    }
}
