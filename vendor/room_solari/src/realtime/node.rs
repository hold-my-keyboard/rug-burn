use super::outputs::{SOLARI_OUTPUT_FORMAT, SolariOutputs};
use super::prepare::{
    LIGHT_GRID_CELLS, SolariLightingResources, WORLD_CACHE_ACTIVE_CELLS_COUNT_OFFSET,
    WORLD_CACHE_SIZE,
};
use crate::scene::RaytracingSceneBindings;
use bevy_asset::{AssetServer, Handle, load_embedded_asset};
use bevy_core_pipeline::prepass::ViewPrepassTextures;
use bevy_ecs::{prelude::*, resource::Resource, system::Commands};
use bevy_pbr::Bluenoise;
use bevy_render::{
    diagnostic::RecordDiagnostics as _,
    render_asset::RenderAssets,
    render_resource::{
        BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
        CachedComputePipelineId, ComputePassDescriptor, ComputePipelineDescriptor, LoadOp,
        PipelineCache, RenderPassDescriptor, ShaderStages, StorageTextureAccess, TextureFormat,
        TextureSampleType,
        binding_types::{
            storage_buffer_sized, texture_2d, texture_2d_array, texture_depth_2d,
            texture_storage_2d, uniform_buffer, uniform_buffer_sized,
        },
    },
    renderer::{RenderContext, RenderDevice, ViewQuery},
    texture::GpuImage,
    view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
};
use bevy_shader::{Shader, ShaderDefVal};
use bevy_utils::default;

/// Resource holding the Solari lighting pipeline configuration.
#[derive(Resource)]
pub struct SolariLightingPipelines {
    bind_group_layout: BindGroupLayoutDescriptor,
    bind_group_layout_world_cache_active_cells_dispatch: BindGroupLayoutDescriptor,
    build_light_grid: CachedComputePipelineId,
    decay_world_cache: CachedComputePipelineId,
    compact_world_cache_single_block: CachedComputePipelineId,
    compact_world_cache_blocks: CachedComputePipelineId,
    compact_world_cache_write_active_cells: CachedComputePipelineId,
    update_world_cache: CachedComputePipelineId,
    light_pixels: CachedComputePipelineId,
}

pub fn solari_lighting(
    view: ViewQuery<(
        &SolariLightingResources,
        &ViewTarget,
        &ViewPrepassTextures,
        &ViewUniformOffset,
        Option<&SolariOutputs>,
    )>,
    pipelines: Option<Res<SolariLightingPipelines>>,
    pipeline_cache: Res<PipelineCache>,
    scene_bindings: Res<RaytracingSceneBindings>,
    view_uniforms: Res<ViewUniforms>,
    blue_noise: Res<Bluenoise>,
    images: Res<RenderAssets<GpuImage>>,
    render_device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (resources, view_target, prepass_textures, view_uniform_offset, outputs) =
        view.into_inner();
    let Some(pipelines) = pipelines else {
        return;
    };
    let (
        Some(build_light_grid),
        Some(decay_world_cache),
        Some(compact_world_cache_single_block),
        Some(compact_world_cache_blocks),
        Some(compact_world_cache_write_active_cells),
        Some(update_world_cache),
        Some(light_pixels),
        Some(scene_bind_group),
        Some(gbuffer),
        Some(depth_buffer),
        Some(view_uniforms_binding),
        Some(blue_noise),
    ) = (
        pipeline_cache.get_compute_pipeline(pipelines.build_light_grid),
        pipeline_cache.get_compute_pipeline(pipelines.decay_world_cache),
        pipeline_cache.get_compute_pipeline(pipelines.compact_world_cache_single_block),
        pipeline_cache.get_compute_pipeline(pipelines.compact_world_cache_blocks),
        pipeline_cache.get_compute_pipeline(pipelines.compact_world_cache_write_active_cells),
        pipeline_cache.get_compute_pipeline(pipelines.update_world_cache),
        pipeline_cache.get_compute_pipeline(pipelines.light_pixels),
        &scene_bindings.bind_group,
        prepass_textures.deferred_view(),
        prepass_textures.depth_only_view(),
        view_uniforms.uniforms.binding(),
        images.get(&blue_noise.texture),
    )
    else {
        return;
    };

    let view_target_attachment = view_target.get_unsampled_color_attachment();
    let (diffuse_output, specular_output) = match outputs {
        Some(outputs) => (
            &outputs.diffuse.default_view,
            &outputs.specular.default_view,
        ),
        None => (
            &resources.placeholder_diffuse_output.default_view,
            &resources.placeholder_specular_output.default_view,
        ),
    };
    let bind_group = render_device.create_bind_group(
        "solari_lighting_bind_group",
        &pipeline_cache.get_bind_group_layout(&pipelines.bind_group_layout),
        &BindGroupEntries::sequential((
            view_target_attachment.view,
            gbuffer,
            depth_buffer,
            view_uniforms_binding,
            resources.constants.as_entire_binding(),
            resources.world_cache.as_entire_binding(),
            resources.light_grid.as_entire_binding(),
            diffuse_output,
            specular_output,
            &blue_noise.texture_view,
        )),
    );
    let bind_group_world_cache_active_cells_dispatch = render_device.create_bind_group(
        "solari_lighting_bind_group_world_cache_active_cells_dispatch",
        &pipeline_cache
            .get_bind_group_layout(&pipelines.bind_group_layout_world_cache_active_cells_dispatch),
        &BindGroupEntries::single(
            resources
                .world_cache_active_cells_dispatch
                .as_entire_binding(),
        ),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();

    let command_encoder = ctx.command_encoder();

    // Clear the view target if we're the first node to write to it
    if matches!(view_target_attachment.ops.load, LoadOp::Clear(_)) {
        command_encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("solari_lighting_clear"),
            color_attachments: &[Some(view_target_attachment)],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    let mut pass = command_encoder.begin_compute_pass(&ComputePassDescriptor {
        label: Some("solari_lighting"),
        timestamp_writes: None,
    });
    pass.set_bind_group(0, scene_bind_group, &[]);
    pass.set_bind_group(1, &bind_group, &[view_uniform_offset.offset]);

    let d = diagnostics.time_span(&mut pass, "solari_lighting/light_grid");
    pass.set_pipeline(build_light_grid);
    pass.dispatch_workgroups(LIGHT_GRID_CELLS.div_ceil(64), 1, 1);
    d.end(&mut pass);

    let d = diagnostics.time_span(&mut pass, "solari_lighting/world_cache");
    let blocks = (WORLD_CACHE_SIZE / 1024) as u32;
    pass.set_bind_group(2, &bind_group_world_cache_active_cells_dispatch, &[]);
    for (pipeline, workgroups) in [
        (decay_world_cache, blocks),
        (compact_world_cache_single_block, blocks),
        (compact_world_cache_blocks, 1),
        (compact_world_cache_write_active_cells, blocks),
    ] {
        pass.set_pipeline(pipeline);
        pass.dispatch_workgroups(workgroups, 1, 1);
    }
    pass.set_bind_group(2, None, &[]);
    pass.set_pipeline(update_world_cache);
    pass.dispatch_workgroups_indirect(&resources.world_cache_active_cells_dispatch, 0);
    d.end(&mut pass);

    let d = diagnostics.time_span(&mut pass, "solari_lighting/lighting");
    pass.set_pipeline(light_pixels);
    pass.dispatch_workgroups(
        resources.view_size.x.div_ceil(8),
        resources.view_size.y.div_ceil(8),
        1,
    );
    d.end(&mut pass);

    drop(pass);

    // Active cell count readback.
    diagnostics.record_u32(
        ctx.command_encoder(),
        &resources.world_cache.slice(
            WORLD_CACHE_ACTIVE_CELLS_COUNT_OFFSET
                ..WORLD_CACHE_ACTIVE_CELLS_COUNT_OFFSET + size_of::<u32>() as u64,
        ),
        "solari_lighting/world_cache_active_cells_count",
    );
}

/// Initializes the Solari lighting pipelines at render startup.
pub fn init_solari_lighting_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    scene_bindings: Res<RaytracingSceneBindings>,
    asset_server: Res<AssetServer>,
) {
    let bind_group_layout = BindGroupLayoutDescriptor::new(
        "solari_lighting_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::ReadWrite),
                texture_2d(TextureSampleType::Uint),
                texture_depth_2d(),
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                texture_storage_2d(SOLARI_OUTPUT_FORMAT, StorageTextureAccess::WriteOnly),
                texture_storage_2d(SOLARI_OUTPUT_FORMAT, StorageTextureAccess::WriteOnly),
                texture_2d_array(TextureSampleType::Float { filterable: false }),
            ),
        ),
    );
    let bind_group_layout_world_cache_active_cells_dispatch = BindGroupLayoutDescriptor::new(
        "solari_lighting_bind_group_layout_world_cache_active_cells_dispatch",
        &BindGroupLayoutEntries::single(ShaderStages::COMPUTE, storage_buffer_sized(false, None)),
    );

    let create_pipeline =
        |entry_point: &'static str, shader: Handle<Shader>, writes_dispatch: bool| {
            let mut layout = vec![
                scene_bindings.bind_group_layout.clone(),
                bind_group_layout.clone(),
            ];
            let mut shader_defs = vec![ShaderDefVal::UInt(
                "WORLD_CACHE_SIZE".into(),
                WORLD_CACHE_SIZE as u32,
            )];
            if writes_dispatch {
                layout.push(bind_group_layout_world_cache_active_cells_dispatch.clone());
                shader_defs.push("WORLD_CACHE_NON_ATOMIC_LIFE_BUFFER".into());
            }

            pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some(format!("solari_lighting_{entry_point}_pipeline").into()),
                layout,
                shader,
                shader_defs,
                entry_point: Some(entry_point.into()),
                ..default()
            })
        };
    let compact = |entry_point| {
        create_pipeline(
            entry_point,
            load_embedded_asset!(asset_server.as_ref(), "world_cache_compact.wesl"),
            true,
        )
    };

    commands.insert_resource(SolariLightingPipelines {
        build_light_grid: create_pipeline(
            "build_light_grid",
            load_embedded_asset!(asset_server.as_ref(), "light_grid.wesl"),
            false,
        ),
        decay_world_cache: compact("decay_world_cache"),
        compact_world_cache_single_block: compact("compact_world_cache_single_block"),
        compact_world_cache_blocks: compact("compact_world_cache_blocks"),
        compact_world_cache_write_active_cells: compact("compact_world_cache_write_active_cells"),
        update_world_cache: create_pipeline(
            "update_world_cache",
            load_embedded_asset!(asset_server.as_ref(), "world_cache_update.wesl"),
            false,
        ),
        light_pixels: create_pipeline(
            "light_pixels",
            load_embedded_asset!(asset_server.as_ref(), "lighting.wesl"),
            false,
        ),
        bind_group_layout: bind_group_layout.clone(),
        bind_group_layout_world_cache_active_cells_dispatch:
            bind_group_layout_world_cache_active_cells_dispatch.clone(),
    });
}
