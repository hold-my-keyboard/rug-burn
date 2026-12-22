use super::{SolariLighting, outputs::placeholder_output};
use bevy_camera::MainPassResolutionOverride;
use bevy_diagnostic::FrameCount;
use bevy_ecs::{
    component::Component,
    entity::Entity,
    system::{Commands, Query, Res},
};
use bevy_math::UVec2;
use bevy_render::{
    camera::ExtractedCamera,
    render_resource::{Buffer, BufferDescriptor, BufferInitDescriptor, BufferUsages},
    renderer::{RenderDevice, RenderQueue},
    texture::CachedTexture,
    view::ExtractedView,
};
use bytemuck::{Pod, Zeroable};

/// Cells of the light grid: four grids of 16 x 16 x 16. Keep in sync with `light_grid.wesl`.
pub const LIGHT_GRID_CELLS: u32 = 4 * 16 * 16 * 16;
/// Size of the `LightCell` shader struct in bytes.
const LIGHT_CELL_STRUCT_SIZE: u64 = 160;

/// Amount of entries in the world cache (must be a power of 2, and between 2^10 and 2^20)
pub const WORLD_CACHE_SIZE: u64 = 2u64.pow(19);
/// Sum of per-cell field sizes in `WorldCache`. Keep in sync with `bindings.wesl`.
const WORLD_CACHE_ENTRY_SIZE: u64 = 80;
/// Size of the fixed `b` array.
const WORLD_CACHE_B_SIZE: u64 = 1024 * size_of::<u32>() as u64;
/// Offset of `active_cells_count`.
pub const WORLD_CACHE_ACTIVE_CELLS_COUNT_OFFSET: u64 =
    WORLD_CACHE_SIZE * WORLD_CACHE_ENTRY_SIZE + WORLD_CACHE_B_SIZE;
/// Must stay under wgpu's default `max_storage_buffer_binding_size` (128 MiB or 2^27 bytes).
const WORLD_CACHE_BUFFER_SIZE: u64 =
    (WORLD_CACHE_ACTIVE_CELLS_COUNT_OFFSET + size_of::<u32>() as u64).next_multiple_of(16);

/// GPU representation of the user-configurable [`SolariLighting`] settings, plus
/// per-frame state.
///
/// Field order and types must match the `SolariLightingSettings` struct in `bindings.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SolariLightingUniforms {
    light_samples: u32,
    max_bounces: u32,
    frame: u32,
    reset: u32,
    world_cache_max_temporal_samples: f32,
    world_cache_light_samples: u32,
    world_cache_max_gi_ray_distance: f32,
    world_cache_cell_updates_soft_target: u32,
    world_cache_position_base_cell_size: f32,
    world_cache_position_lod_scale: f32,
    split_output: u32,
    pixel_angle: f32,
    bounce_samples: u32,
}

/// Pictures of up to this many pixels take twice the rays.
const SMALL_PICTURE: u32 = 1_100_000;

/// Least rays per pixel towards lamps, and rays for bounced light, for a picture of this size on the
/// screen. In a small one the same car has a quarter of the pixels to share its noise between, and each
/// of them counts more. It still takes fewer rays than a large one, whose lighting is already the most
/// expensive part of the frame.
///
/// The internal resolution must not matter here. It follows the time the picture takes, and that would
/// chase its own tail.
fn rays_per_pixel(output: UVec2) -> u32 {
    if output.element_product() <= SMALL_PICTURE {
        2
    } else {
        1
    }
}

impl SolariLightingUniforms {
    fn new(
        settings: &SolariLighting,
        frame: u32,
        reset: bool,
        pixel_angle: f32,
        output: UVec2,
    ) -> Self {
        let rays = rays_per_pixel(output);
        Self {
            light_samples: settings.light_samples.max(rays),
            max_bounces: settings.max_bounces,
            frame,
            reset: u32::from(reset),
            world_cache_max_temporal_samples: settings.world_cache_max_temporal_samples,
            world_cache_light_samples: settings.world_cache_light_samples,
            world_cache_max_gi_ray_distance: settings.world_cache_max_gi_ray_distance,
            world_cache_cell_updates_soft_target: settings.world_cache_cell_updates_soft_target,
            world_cache_position_base_cell_size: settings.world_cache_position_base_cell_size,
            world_cache_position_lod_scale: settings.world_cache_position_lod_scale,
            split_output: u32::from(settings.split_output),
            pixel_angle,
            bounce_samples: rays,
        }
    }
}

/// Internal rendering resources used for Solari lighting.
#[derive(Component)]
pub struct SolariLightingResources {
    pub constants: Buffer,
    pub light_grid: Buffer,
    pub world_cache: Buffer,
    pub world_cache_active_cells_dispatch: Buffer,
    /// Bound in place of [`SolariOutputs`](super::SolariOutputs) while nothing is split.
    pub placeholder_diffuse_output: CachedTexture,
    pub placeholder_specular_output: CachedTexture,
    /// The internal resolution the pass works at this frame.
    pub view_size: UVec2,
}

pub fn prepare_solari_lighting_resources(
    mut views: Query<(
        Entity,
        &ExtractedCamera,
        &ExtractedView,
        &SolariLighting,
        Option<&mut SolariLightingResources>,
        Option<&MainPassResolutionOverride>,
    )>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    frame_count: Res<FrameCount>,
    mut commands: Commands,
) {
    for (entity, camera, view, solari_lighting, resources, resolution_override) in &mut views {
        let Some(full_size) = camera.physical_viewport_size else {
            continue;
        };
        let view_size = resolution_override.map_or(full_size, |size| size.0.min(full_size));
        // Twice the tangent of half the field of view, over the pixels it covers.
        let pixel_angle = 2.0 / (view.clip_from_view.y_axis.y * view_size.y.max(1) as f32);
        let uniforms = SolariLightingUniforms::new(
            solari_lighting,
            frame_count.0,
            solari_lighting.reset || resources.is_none(),
            pixel_angle,
            full_size,
        );

        // Nothing here depends on the resolution, so the light gathered so far survives its
        // changes, which happen all the time.
        if let Some(mut resources) = resources {
            resources.view_size = view_size;
            render_queue.write_buffer(&resources.constants, 0, bytemuck::bytes_of(&uniforms));
            continue;
        }

        let buffer = |label, size, usage| {
            render_device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        commands.entity(entity).insert(SolariLightingResources {
            constants: render_device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("solari_lighting_constants"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            }),
            light_grid: buffer(
                "solari_lighting_light_grid",
                u64::from(LIGHT_GRID_CELLS) * LIGHT_CELL_STRUCT_SIZE,
                BufferUsages::STORAGE,
            ),
            world_cache: buffer(
                "solari_lighting_world_cache",
                WORLD_CACHE_BUFFER_SIZE,
                BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            ),
            world_cache_active_cells_dispatch: buffer(
                "solari_lighting_world_cache_active_cells_dispatch",
                size_of::<[u32; 3]>() as u64,
                BufferUsages::INDIRECT | BufferUsages::STORAGE,
            ),
            placeholder_diffuse_output: placeholder_output(
                &render_device,
                "solari_placeholder_diffuse",
            ),
            placeholder_specular_output: placeholder_output(
                &render_device,
                "solari_placeholder_specular",
            ),
            view_size,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_pictures_get_more_rays_and_large_ones_stay_cheap() {
        let rays = |x, y| rays_per_pixel(UVec2::new(x, y));
        assert_eq!(rays(1280, 720), 2);
        assert_eq!(rays(1920, 1080), 1);
        assert_eq!(rays(7680, 4320), 1);
    }

    #[test]
    fn a_tier_that_asks_for_more_light_samples_gets_them() {
        let settings = SolariLighting {
            light_samples: 5,
            ..Default::default()
        };
        let small = UVec2::new(1280, 720);
        let uniforms = SolariLightingUniforms::new(&settings, 0, false, 0.001, small);
        assert_eq!((uniforms.light_samples, uniforms.bounce_samples), (5, 2));
    }
}
