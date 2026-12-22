//! The compute pipelines of the denoiser and their bind group layouts.

use super::state::DenoiseParams;
use bevy::asset::{AssetServer, load_embedded_asset};
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only_sized, texture_2d, texture_depth_2d, texture_storage_2d,
    uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupLayoutDescriptor, BindGroupLayoutEntries, BindGroupLayoutEntryBuilder, Buffer,
    BufferInitDescriptor, BufferUsages, CachedComputePipelineId, ComputePipeline,
    ComputePipelineDescriptor, FilterMode, IntoBindGroupLayoutEntryBuilderArray, PipelineCache,
    Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, StorageTextureAccess,
    TextureFormat, TextureSampleType, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::shader::Shader;

/// Formats of the textures between the passes.
pub(super) const GUIDE_FORMAT: TextureFormat = TextureFormat::Rg32Uint;
pub(super) const SLOPE_FORMAT: TextureFormat = TextureFormat::Rg16Float;
pub(super) const LIGHT_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
pub(super) const FACTS_FORMAT: TextureFormat = TextureFormat::R32Uint;
pub(super) const SUMS_FORMAT: TextureFormat = TextureFormat::Rgba32Float;

/// How many pixels far each round of the blur looks.
pub(super) const STEPS: [i32; 4] = [1, 3, 7, 15];

/// One round of the blur, see `atrous.wesl`.
#[derive(Clone, Copy, Debug, ShaderType)]
pub(super) struct Round {
    pub step: i32,
    pub number: u32,
}

/// A pass: its pipeline and the layout of its only bind group.
pub(super) struct Pass {
    pub layout: BindGroupLayoutDescriptor,
    pub pipeline: CachedComputePipelineId,
}

#[derive(Resource)]
pub(super) struct DenoisePipelines {
    pub guides: Pass,
    pub temporal: Pass,
    pub tiles: Pass,
    pub change: Pass,
    pub repair: Pass,
    pub atrous: Pass,
    pub composite: Pass,
    pub rounds: [UniformBuffer<Round>; STEPS.len()],
    pub linear_sampler: Sampler,
    /// Stands in for the exposure of a view without a lens: it changes nothing.
    pub no_lens: Buffer,
}

/// The compiled pipelines, once all of them are ready.
pub(super) struct Ready<'a> {
    pub guides: &'a ComputePipeline,
    pub temporal: &'a ComputePipeline,
    pub tiles: &'a ComputePipeline,
    pub change: &'a ComputePipeline,
    pub repair: &'a ComputePipeline,
    pub atrous: &'a ComputePipeline,
    pub composite: &'a ComputePipeline,
}

impl DenoisePipelines {
    pub(super) fn ready<'a>(&self, cache: &'a PipelineCache) -> Option<Ready<'a>> {
        let get = |pass: &Pass| cache.get_compute_pipeline(pass.pipeline);
        Some(Ready {
            guides: get(&self.guides)?,
            temporal: get(&self.temporal)?,
            tiles: get(&self.tiles)?,
            change: get(&self.change)?,
            repair: get(&self.repair)?,
            atrous: get(&self.atrous)?,
            composite: get(&self.composite)?,
        })
    }
}

fn smooth() -> BindGroupLayoutEntryBuilder {
    texture_2d(TextureSampleType::Float { filterable: true })
}

fn exact() -> BindGroupLayoutEntryBuilder {
    texture_2d(TextureSampleType::Float { filterable: false })
}

fn bits() -> BindGroupLayoutEntryBuilder {
    texture_2d(TextureSampleType::Uint)
}

fn write(format: TextureFormat) -> BindGroupLayoutEntryBuilder {
    texture_storage_2d(format, StorageTextureAccess::WriteOnly)
}

fn params() -> BindGroupLayoutEntryBuilder {
    uniform_buffer::<DenoiseParams>(false)
}

fn pass<const N: usize>(
    cache: &PipelineCache,
    name: &'static str,
    shader: Handle<Shader>,
    entries: impl IntoBindGroupLayoutEntryBuilderArray<N>,
) -> Pass {
    let layout = BindGroupLayoutDescriptor::new(
        format!("denoise_{name}_layout"),
        &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, entries),
    );
    let pipeline = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some(format!("denoise_{name}").into()),
        layout: vec![layout.clone()],
        shader,
        entry_point: Some(name.into()),
        ..default()
    });
    Pass { layout, pipeline }
}

pub(super) fn init_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    assets: Res<AssetServer>,
) {
    let assets = assets.as_ref();
    let guides = pass(
        &cache,
        "guides",
        load_embedded_asset!(assets, "guides.wesl"),
        (
            params(),
            bits(),
            texture_depth_2d(),
            exact(),
            write(GUIDE_FORMAT),
            write(SLOPE_FORMAT),
        ),
    );
    let temporal = pass(
        &cache,
        "temporal",
        load_embedded_asset!(assets, "temporal.wesl"),
        (
            params(),
            exact(),
            exact(),
            bits(),
            exact(),
            exact(),
            bits(),
            smooth(),
            smooth(),
            bits(),
            sampler(SamplerBindingType::Filtering),
            write(LIGHT_FORMAT),
            write(LIGHT_FORMAT),
            write(FACTS_FORMAT),
        ),
    );
    let tiles = pass(
        &cache,
        "tiles",
        load_embedded_asset!(assets, "tiles.wesl"),
        (
            params(),
            exact(),
            exact(),
            exact(),
            exact(),
            bits(),
            write(SUMS_FORMAT),
            write(SUMS_FORMAT),
            write(SUMS_FORMAT),
        ),
    );
    let change = pass(
        &cache,
        "change",
        load_embedded_asset!(assets, "change.wesl"),
        (
            params(),
            exact(),
            exact(),
            exact(),
            write(LIGHT_FORMAT),
            write(LIGHT_FORMAT),
        ),
    );
    let repair = pass(
        &cache,
        "repair",
        load_embedded_asset!(assets, "repair.wesl"),
        (
            params(),
            bits(),
            exact(),
            exact(),
            exact(),
            bits(),
            smooth(),
            smooth(),
            sampler(SamplerBindingType::Filtering),
            write(LIGHT_FORMAT),
            write(LIGHT_FORMAT),
            write(FACTS_FORMAT),
        ),
    );
    let atrous = pass(
        &cache,
        "atrous",
        load_embedded_asset!(assets, "atrous.wesl"),
        (
            params(),
            uniform_buffer::<Round>(false),
            bits(),
            exact(),
            bits(),
            exact(),
            exact(),
            write(LIGHT_FORMAT),
            write(LIGHT_FORMAT),
        ),
    );
    let composite = pass(
        &cache,
        "composite",
        load_embedded_asset!(assets, "composite.wesl"),
        (
            params(),
            bits(),
            texture_depth_2d(),
            exact(),
            exact(),
            storage_buffer_read_only_sized(false, None),
            write(LIGHT_FORMAT),
        ),
    );

    let rounds = std::array::from_fn(|number| {
        let mut buffer = UniformBuffer::from(Round {
            step: STEPS[number],
            number: number as u32,
        });
        buffer.write_buffer(&device, &queue);
        buffer
    });
    let linear_sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("denoise_history_sampler"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    let no_lens = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("denoise_no_lens"),
        contents: &[0; 16],
        usage: BufferUsages::STORAGE,
    });
    commands.insert_resource(DenoisePipelines {
        guides,
        temporal,
        tiles,
        change,
        repair,
        atrous,
        composite,
        rounds,
        linear_sampler,
        no_lens,
    });
}
