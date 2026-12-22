//! Light and shade from things next to a pixel, found on the screen (`near_light.wesl`): the
//! ambient occlusion of the raster mode, with the light that bounces off the neighbours.

use super::half::{HalfLight, LIGHT_FORMAT, groups};
use super::lighting::{PreviousPicture, RoomLightingSystems, RoomPipeline, RoomUniform, RoomView};
use crate::camera::LightingMode;
use crate::settings::RtMode;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::Core3d;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{RenderApp, RenderStartup};

#[derive(Resource)]
struct NearPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}

fn start(mut commands: Commands, cache: Res<PipelineCache>, assets: Res<AssetServer>) {
    let write = || texture_storage_2d(LIGHT_FORMAT, StorageTextureAccess::WriteOnly);
    let layout = BindGroupLayoutDescriptor::new(
        "near_light_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<RoomUniform>(false),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Uint),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                write(),
                write(),
            ),
        ),
    );
    let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("near_light".into()),
        layout: vec![layout.clone()],
        shader: load_embedded_asset!(assets.as_ref(), "near_light.wesl"),
        entry_point: Some("near_light".into()),
        ..default()
    });
    commands.insert_resource(NearPipeline { layout, id });
}

fn near_light(
    view: ViewQuery<(
        &LightingMode,
        &HalfLight,
        &RoomView,
        &PreviousPicture,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    pipeline: Res<NearPipeline>,
    room: Res<RoomPipeline>,
    views: Res<ViewUniforms>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (mode, light, room_view, previous, prepass, offset) = view.into_inner();
    if mode.0 != RtMode::Off {
        return;
    }
    let (Some(ready), Some(view_uniform), Some(uniform), Some(depth), Some(gbuffer), Some(motion)) = (
        cache.get_compute_pipeline(pipeline.id),
        views.uniforms.binding(),
        room_view.uniform.binding(),
        prepass.depth_only_view(),
        prepass.deferred_view(),
        prepass.motion_vectors_view(),
    ) else {
        return;
    };
    let [guide, near] = light.trace_targets();
    let group = ctx.render_device().create_bind_group(
        "near_light",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            view_uniform,
            uniform,
            depth,
            gbuffer,
            motion,
            &previous.view,
            &room.smooth,
            guide,
            near,
        )),
    );
    let count = groups(room_view.internal, 16);
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("near_light"),
            timestamp_writes: None,
        });
    let span = diagnostics.pass_span(&mut pass, "near_light");
    pass.set_pipeline(ready);
    pass.set_bind_group(0, &group, &[offset.offset]);
    pass.dispatch_workgroups(count.x, count.y, 1);
    span.end(&mut pass);
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "near_light.wesl");
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, start)
        .add_systems(Core3d, near_light.in_set(RoomLightingSystems::Trace));
}
