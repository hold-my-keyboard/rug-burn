//! The three compute pipelines of the upscaler and their bind group layouts.

use super::state::UpscaleParams;
use bevy::asset::{AssetServer, load_embedded_asset};
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedComputePipelineId,
    ComputePipelineDescriptor, FilterMode, PipelineCache, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderStages, StorageTextureAccess, TextureFormat, TextureSampleType,
};
use bevy::render::renderer::RenderDevice;

/// Format of every picture between the passes, and of the finished one.
pub(super) const COLOR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Format of what is known about the thing a pixel shows: its distance, its movement, the trust in
/// its history.
pub(super) const GEOMETRY_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Format of the locks and what they are watched by.
pub(super) const AUX_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

#[derive(Resource)]
pub(super) struct UpscalePipelines {
    pub prepare_layout: BindGroupLayoutDescriptor,
    pub accumulate_layout: BindGroupLayoutDescriptor,
    pub sharpen_layout: BindGroupLayoutDescriptor,
    pub prepare: CachedComputePipelineId,
    pub accumulate: CachedComputePipelineId,
    pub sharpen: CachedComputePipelineId,
    pub linear_sampler: Sampler,
}

pub(super) fn init_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
) {
    let unfiltered = || texture_2d(TextureSampleType::Float { filterable: false });
    let filtered = || texture_2d(TextureSampleType::Float { filterable: true });
    let write = |format| texture_storage_2d(format, StorageTextureAccess::WriteOnly);

    let prepare_layout = BindGroupLayoutDescriptor::new(
        "upscale_prepare_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_depth_2d(),
                unfiltered(),
                unfiltered(),
                unfiltered(),
                unfiltered(),
                write(COLOR_FORMAT),
                write(GEOMETRY_FORMAT),
                write(GEOMETRY_FORMAT),
                uniform_buffer::<UpscaleParams>(false),
            ),
        ),
    );
    let accumulate_layout = BindGroupLayoutDescriptor::new(
        "upscale_accumulate_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                filtered(),
                unfiltered(),
                filtered(),
                filtered(),
                sampler(SamplerBindingType::Filtering),
                write(COLOR_FORMAT),
                write(AUX_FORMAT),
                uniform_buffer::<UpscaleParams>(false),
            ),
        ),
    );
    let sharpen_layout = BindGroupLayoutDescriptor::new(
        "upscale_sharpen_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                unfiltered(),
                write(COLOR_FORMAT),
                uniform_buffer::<UpscaleParams>(false),
            ),
        ),
    );

    let queue = |label: &'static str, layout: &BindGroupLayoutDescriptor, shader, entry| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            shader,
            entry_point: Some(entry),
            ..default()
        })
    };
    let prepare = queue(
        "upscale_prepare",
        &prepare_layout,
        load_embedded_asset!(assets.as_ref(), "prepare.wesl"),
        "prepare".into(),
    );
    let accumulate = queue(
        "upscale_accumulate",
        &accumulate_layout,
        load_embedded_asset!(assets.as_ref(), "accumulate.wesl"),
        "accumulate".into(),
    );
    let sharpen = queue(
        "upscale_sharpen",
        &sharpen_layout,
        load_embedded_asset!(assets.as_ref(), "sharpen.wesl"),
        "sharpen".into(),
    );

    let linear_sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("upscale_history_sampler"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(UpscalePipelines {
        prepare_layout,
        accumulate_layout,
        sharpen_layout,
        prepare,
        accumulate,
        sharpen,
        linear_sampler,
    });
}
