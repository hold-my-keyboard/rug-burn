//! The Baseline tier: the lighting of the raster mode, with rays in place of shadow maps and of what
//! can be found on the screen.
//!
//! `trace.wesl` sends a handful of rays from every fourth pixel through the scene that
//! `room_solari` keeps for the full ray tracer. The half resolution stage of the raster mode
//! (`raster::half`) averages and spreads them, and its lighting pass uses the result for the
//! shadows of sun and lamps, for light and shade between things, and for reflections.

use crate::camera::LightingMode;
use crate::raster::RoomLightingSystems;
use crate::raster::bake::RoomLight;
use crate::raster::half::{HalfLight, LIGHT_FORMAT, groups};
use crate::raster::lighting::{RoomPipeline, RoomView, room_entries, room_textures};
use crate::settings::RtMode;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::Core3d;
use bevy::pbr::Bluenoise;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    storage_buffer, storage_buffer_read_only, texture_2d, texture_2d_array, texture_depth_2d,
    texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::texture::{FallbackImage, GpuImage};
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{RenderApp, RenderStartup, init_gpu_resource};
use room_solari::scene::RaytracingSceneBindings;

/// Exists only on cards that can trace rays from shaders.
#[derive(Resource)]
struct TracePipeline {
    layout: BindGroupLayoutDescriptor,
    room_layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}

fn start(
    mut commands: Commands,
    scene: Option<Res<RaytracingSceneBindings>>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
) {
    let Some(scene) = scene else { return };
    let compute = ShaderStages::COMPUTE;
    let read = || texture_2d(TextureSampleType::Float { filterable: false });
    let write = || texture_storage_2d(LIGHT_FORMAT, StorageTextureAccess::WriteOnly);
    let layout = BindGroupLayoutDescriptor::new(
        "hybrid_trace_layout",
        &BindGroupLayoutEntries::sequential(
            compute,
            (
                uniform_buffer::<ViewUniform>(true),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Uint),
                texture_2d_array(TextureSampleType::Float { filterable: false }),
                write(),
                write(),
                write(),
                write(),
                read(),
                read(),
                storage_buffer::<u32>(false),
                storage_buffer_read_only::<u32>(false),
            ),
        ),
    );
    let [a, b, c, d, e] = room_entries();
    let room_layout = BindGroupLayoutDescriptor::new(
        "hybrid_room_layout",
        &BindGroupLayoutEntries::sequential(compute, (a, b, c, d, e)),
    );
    let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("hybrid_trace".into()),
        layout: vec![
            scene.bind_group_layout.clone(),
            layout.clone(),
            room_layout.clone(),
        ],
        shader: load_embedded_asset!(assets.as_ref(), "trace.wesl"),
        entry_point: Some("trace".into()),
        ..default()
    });
    commands.insert_resource(TracePipeline {
        layout,
        room_layout,
        id,
    });
}

fn trace(
    view: ViewQuery<(
        &LightingMode,
        &HalfLight,
        &RoomView,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    pipeline: Option<Res<TracePipeline>>,
    scene: Option<Res<RaytracingSceneBindings>>,
    room: (
        Res<RoomPipeline>,
        Option<Res<RoomLight>>,
        Res<FallbackImage>,
    ),
    views: Res<ViewUniforms>,
    noise: Res<Bluenoise>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (mode, light, room_view, prepass, offset) = view.into_inner();
    let (RtMode::Hybrid, Some(pipeline), Some(scene)) = (mode.0, pipeline, scene) else {
        return;
    };
    let (room, baked, fallback) = room;
    let (
        Some(ready),
        Some(scene),
        Some(view_uniform),
        Some(room_uniform),
        Some(depth),
        Some(gbuffer),
        Some(motion),
        Some(noise),
        Some([mirror, shadow]),
    ) = (
        cache.get_compute_pipeline(pipeline.id),
        &scene.bind_group,
        views.uniforms.binding(),
        room_view.uniform.binding(),
        prepass.depth_only_view(),
        prepass.deferred_view(),
        prepass.motion_vectors_view(),
        images.get(&noise.texture),
        light.traced_targets(),
    )
    else {
        return;
    };
    let [guide, near] = light.trace_targets();
    let [fresh, fresh_before] = light.fresh();
    let group = ctx.render_device().create_bind_group(
        "hybrid_trace",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            view_uniform,
            depth,
            gbuffer,
            &noise.texture_view,
            guide,
            near,
            mirror,
            shadow,
            motion,
            light.guide_before(),
            fresh.as_entire_buffer_binding(),
            fresh_before.as_entire_buffer_binding(),
        )),
    );
    let textures = room_textures(baked.as_deref(), &images, &fallback, &room);
    let room_group = ctx.render_device().create_bind_group(
        "hybrid_room",
        &cache.get_bind_group_layout(&pipeline.room_layout),
        &BindGroupEntries::sequential((
            room_uniform,
            textures.light,
            textures.reach,
            textures.probes,
            &room.smooth,
        )),
    );
    ctx.command_encoder().clear_buffer(fresh, 0, None);
    let count = groups(room_view.internal, 16);
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("hybrid_trace"),
            timestamp_writes: None,
        });
    let span = diagnostics.pass_span(&mut pass, "hybrid_trace");
    pass.set_pipeline(ready);
    pass.set_bind_group(0, scene, &[]);
    pass.set_bind_group(1, &group, &[offset.offset]);
    pass.set_bind_group(2, &room_group, &[]);
    pass.dispatch_workgroups(count.x, count.y, 1);
    span.end(&mut pass);
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "trace.wesl");
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(
            RenderStartup,
            start.after(init_gpu_resource::<RaytracingSceneBindings>),
        )
        .add_systems(Core3d, trace.in_set(RoomLightingSystems::Trace));
}
