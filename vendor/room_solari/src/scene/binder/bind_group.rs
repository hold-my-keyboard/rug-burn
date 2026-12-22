use super::{RaytracingSceneBindings, TlasInstanceSetupPipeline, allocator::RetainedBindingArray};
use crate::scene::extract::ExtractedEnvironmentMapLight;
use bevy_ecs::system::{Res, ResMut};
use bevy_math::Mat3;
use bevy_render::{
    render_asset::RenderAssets,
    render_resource::{
        BindGroup, BindGroupEntries, BindGroupLayout, Buffer, BufferBinding, BufferDescriptor,
        BufferId, BufferUsages, PipelineCache, ShaderType, SparseBufferUpdateBindGroups,
        SparseBufferUpdateJobs, SparseBufferUpdatePipelines, StorageBuffer, TextureView,
        TextureViewId,
    },
    renderer::{RenderDevice, RenderQueue},
    texture::{FallbackImage, GpuImage},
};
use core::ops::Deref;
use tracing::info_span;

pub struct BindGroupCacheState {
    cached: Option<BindGroup>,
    pub invalid: bool,
    last_buffer_ids: [Option<BufferId>; 7],
    last_environment_map_light_id: Option<TextureViewId>,
    pub dummy_buffer: Buffer,
}

impl BindGroupCacheState {
    pub fn new(render_device: &RenderDevice) -> Self {
        // Binding arrays are dense, so freed slots still need something valid bound into them
        let dummy_buffer = render_device.create_buffer(&BufferDescriptor {
            label: Some("solari_dummy_binding_array_buffer"),
            size: 48,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });

        Self {
            cached: None,
            invalid: true,
            last_buffer_ids: [None; 7],
            last_environment_map_light_id: None,
            dummy_buffer,
        }
    }
}

fn buffer_bindings<'a>(
    buffers: &'a RetainedBindingArray<BufferId, Buffer>,
    dummy: &'a Buffer,
) -> Vec<BufferBinding<'a>> {
    buffers
        .iter()
        .map(|buffer| buffer.unwrap_or(dummy).as_entire_buffer_binding())
        .collect()
}

impl RaytracingSceneBindings {
    /// Each buffer's GPU buffer id, or `None` where it has not been created yet.
    fn buffer_ids(&self) -> [Option<BufferId>; 7] {
        [
            self.assets.materials.buffer().map(Buffer::id),
            self.instances.transforms.buffer().map(Buffer::id),
            self.instances.geometry_ids.buffer().map(Buffer::id),
            self.instances.material_ids.buffer().map(Buffer::id),
            self.instances.flags.buffer().map(Buffer::id),
            self.instances.blas_refs.buffer().map(Buffer::id),
            self.environment_map_light_buffer.buffer().map(Buffer::id),
        ]
    }

    fn take_bind_group_invalidation(&mut self, environment_map_light: &TextureView) -> bool {
        let mut invalid = self.bind_groups.invalid;
        self.bind_groups.invalid = false;

        for dirty in [
            &mut self.instances.vertex_buffers.dirty,
            &mut self.instances.index_buffers.dirty,
            &mut self.assets.textures.dirty,
        ] {
            invalid |= core::mem::replace(dirty, false);
        }

        let buffer_ids = self.buffer_ids();
        if self.bind_groups.last_buffer_ids != buffer_ids {
            self.bind_groups.last_buffer_ids = buffer_ids;
            invalid = true;
        }

        let environment_map_light_id = Some(environment_map_light.id());
        if self.bind_groups.last_environment_map_light_id != environment_map_light_id {
            self.bind_groups.last_environment_map_light_id = environment_map_light_id;
            invalid = true;
        }

        invalid
    }

    /// `None` while one of the buffers does not exist yet.
    fn create_bind_group(
        &self,
        render_device: &RenderDevice,
        layout: &BindGroupLayout,
        fallback_texture: &FallbackImage,
        environment_map_light: &TextureView,
    ) -> Option<BindGroup> {
        let _span = info_span!("create_bind_group").entered();
        let dummy = &self.bind_groups.dummy_buffer;
        let vertex_buffers = buffer_bindings(&self.instances.vertex_buffers, dummy);
        let index_buffers = buffer_bindings(&self.instances.index_buffers, dummy);

        let (mut textures, mut samplers): (Vec<_>, Vec<_>) = self
            .assets
            .textures
            .iter()
            .map(|texture| match texture {
                Some((view, sampler)) => (view.deref(), sampler.deref()),
                None => (
                    fallback_texture.d2.texture_view.deref(),
                    fallback_texture.d2.sampler.deref(),
                ),
            })
            .unzip();
        if textures.is_empty() {
            textures.push(fallback_texture.d2.texture_view.deref());
            samplers.push(fallback_texture.d2.sampler.deref());
        }

        Some(
            render_device.create_bind_group(
                "raytracing_scene_bind_group",
                layout,
                &BindGroupEntries::sequential((
                    vertex_buffers.as_slice(),
                    index_buffers.as_slice(),
                    textures.as_slice(),
                    samplers.as_slice(),
                    self.assets.materials.buffer()?.as_entire_buffer_binding(),
                    self.tlas.structure.as_ref()?.as_binding(),
                    self.instances
                        .transforms
                        .buffer()?
                        .as_entire_buffer_binding(),
                    self.instances
                        .geometry_ids
                        .buffer()?
                        .as_entire_buffer_binding(),
                    self.instances
                        .material_ids
                        .buffer()?
                        .as_entire_buffer_binding(),
                    self.instances.flags.buffer()?.as_entire_buffer_binding(),
                    self.lights.buffer.as_entire_buffer_binding(),
                    environment_map_light,
                    &self.environment_map_light_sampler,
                    self.environment_map_light_buffer
                        .buffer()?
                        .as_entire_buffer_binding(),
                )),
            ),
        )
    }
}

/// Finalizes sparse uploads and selects the cached bind group for this frame's TLAS.
pub fn prepare_raytracing_scene_bind_group(
    texture_assets: Res<RenderAssets<GpuImage>>,
    fallback_texture: Res<FallbackImage>,
    extracted_environment_map_light: Res<ExtractedEnvironmentMapLight>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    pipeline_cache: Res<PipelineCache>,
    sparse_buffer_update_pipelines: Res<SparseBufferUpdatePipelines>,
    instance_setup_pipeline: Res<TlasInstanceSetupPipeline>,
    mut sparse_buffer_update_jobs: ResMut<SparseBufferUpdateJobs>,
    mut sparse_buffer_update_bind_groups: ResMut<SparseBufferUpdateBindGroups>,
    mut bindings: ResMut<RaytracingSceneBindings>,
) {
    let bindings = &mut *bindings;

    prepare_sparse_uploads(
        bindings,
        &render_device,
        &pipeline_cache,
        &mut sparse_buffer_update_jobs,
        &mut sparse_buffer_update_bind_groups,
        &sparse_buffer_update_pipelines,
    );

    bindings.tlas.update_instance_setup_bind_group(
        &bindings.instances,
        &render_device,
        &pipeline_cache,
        &instance_setup_pipeline,
    );
    bindings.bind_group = None;

    if bindings.instances.live_count == 0 || bindings.tlas.structure.is_none() {
        return;
    }

    let environment_map_light = prepare_environment_map_light(
        &extracted_environment_map_light,
        &texture_assets,
        &fallback_texture,
        &mut bindings.environment_map_light_buffer,
        &render_device,
        &render_queue,
    );

    if bindings.take_bind_group_invalidation(environment_map_light) {
        bindings.bind_groups.cached = None;
    }
    if bindings.bind_groups.cached.is_none() {
        // Only resolve the layout on a miss, as it locks and hashes the whole descriptor
        let layout = pipeline_cache.get_bind_group_layout(&bindings.bind_group_layout);
        bindings.bind_groups.cached = bindings.create_bind_group(
            &render_device,
            &layout,
            &fallback_texture,
            environment_map_light,
        );
    }
    bindings.bind_group = bindings.bind_groups.cached.clone();
}

#[derive(ShaderType, Default)]
pub struct GpuEnvironmentMapLight {
    pub light_from_world: Mat3,
    pub intensity: f32,
}

fn prepare_environment_map_light<'a>(
    extracted_environment_map_light: &ExtractedEnvironmentMapLight,
    texture_assets: &'a RenderAssets<GpuImage>,
    fallback_texture: &'a FallbackImage,
    buffer: &mut StorageBuffer<GpuEnvironmentMapLight>,
    render_device: &RenderDevice,
    render_queue: &RenderQueue,
) -> &'a TextureView {
    let cubemap = extracted_environment_map_light
        .cubemap
        .as_ref()
        .and_then(|cubemap| texture_assets.get(cubemap));

    let (texture, uniform) = match cubemap {
        Some(cubemap) => (
            &cubemap.texture_view,
            GpuEnvironmentMapLight {
                light_from_world: Mat3::from_quat(
                    extracted_environment_map_light.rotation.inverse(),
                ),
                intensity: extracted_environment_map_light.intensity,
            },
        ),
        None => (
            &fallback_texture.cube.texture_view,
            GpuEnvironmentMapLight::default(),
        ),
    };

    buffer.set(uniform);
    buffer.write_buffer(render_device, render_queue);
    texture
}

/// Queues the compute jobs that scatter each buffer's staged elements into its GPU buffer.
fn prepare_sparse_uploads(
    bindings: &mut RaytracingSceneBindings,
    device: &RenderDevice,
    cache: &PipelineCache,
    jobs: &mut SparseBufferUpdateJobs,
    groups: &mut SparseBufferUpdateBindGroups,
    pipelines: &SparseBufferUpdatePipelines,
) {
    let _span = info_span!("prepare_sparse_uploads").entered();

    bindings
        .assets
        .materials
        .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);

    let instances = &mut bindings.instances;
    instances
        .transforms
        .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);
    instances
        .flags
        .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);
    instances
        .geometry_ids
        .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);
    instances
        .material_ids
        .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);
    if bindings.tlas.uses_raw_build() {
        instances
            .blas_refs
            .prepare_to_populate_buffers(device, cache, jobs, groups, pipelines);
    }
}
