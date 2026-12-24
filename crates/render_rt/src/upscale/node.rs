//! The render systems of the upscaler: one that keeps a copy of the picture before the transparent
//! pass, and the three compute passes that turn the internal picture into the output.

use super::pipelines::UpscalePipelines;
use super::state::{UpscaleFrame, UpscaleHistory, UpscaleParams, UpscaleView};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::{
    BindGroupEntries, ComputePassDescriptor, Extent3d, PipelineCache, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderQueue, ViewQuery};
use bevy::render::view::ViewTarget;

/// Keeps the opaque picture, so the upscaler can tell what the transparent pass added to it.
pub(super) fn copy_opaque(
    view: ViewQuery<(&ViewTarget, &UpscaleView, &UpscaleFrame)>,
    mut ctx: RenderContext,
) {
    let (target, frame, textures) = view.into_inner();
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "upscale_copy_opaque");
    ctx.command_encoder().copy_texture_to_texture(
        target.main_texture().as_image_copy(),
        textures.opaque.texture.as_image_copy(),
        Extent3d {
            width: frame.internal.x,
            height: frame.internal.y,
            depth_or_array_layers: 1,
        },
    );
    span.end(ctx.command_encoder());
}

pub(super) fn upscale(
    view: ViewQuery<(
        &ViewTarget,
        &ViewPrepassTextures,
        &UpscaleView,
        &UpscaleHistory,
        &UpscaleFrame,
    )>,
    pipelines: Option<Res<UpscalePipelines>>,
    cache: Res<PipelineCache>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (target, prepass, frame, history, textures) = view.into_inner();
    let Some(pipelines) = pipelines else { return };
    let (Some(prepare), Some(accumulate), Some(sharpen)) = (
        cache.get_compute_pipeline(pipelines.prepare),
        cache.get_compute_pipeline(pipelines.accumulate),
        cache.get_compute_pipeline(pipelines.sharpen),
    ) else {
        return;
    };
    let (Some(depth), Some(motion)) = (prepass.depth_only_view(), prepass.motion_vectors_view())
    else {
        return;
    };

    let read = history.read_index();
    let write = 1 - read;
    let mut uniform = UniformBuffer::from(UpscaleParams::new(frame, history));
    uniform.write_buffer(ctx.render_device(), &queue);
    let Some(params) = uniform.binding() else {
        return;
    };

    // Both main textures swap roles here: what was drawn is `source`, the output goes to
    // `destination` and is what the rest of the frame sees.
    let target = target.post_process_write();
    let device = ctx.render_device().clone();

    let prepare_group = device.create_bind_group(
        "upscale_prepare_group",
        &cache.get_bind_group_layout(&pipelines.prepare_layout),
        &BindGroupEntries::sequential((
            depth,
            motion,
            target.source,
            &textures.opaque.default_view,
            &history.surface[read].view,
            &textures.picture.default_view,
            &textures.path.default_view,
            &history.surface[write].view,
            params.clone(),
        )),
    );
    let accumulate_group = device.create_bind_group(
        "upscale_accumulate_group",
        &cache.get_bind_group_layout(&pipelines.accumulate_layout),
        &BindGroupEntries::sequential((
            &textures.picture.default_view,
            &textures.path.default_view,
            &history.color[read].view,
            &history.aux[read].view,
            &pipelines.linear_sampler,
            &history.color[write].view,
            &history.aux[write].view,
            params.clone(),
        )),
    );
    let sharpen_group = device.create_bind_group(
        "upscale_sharpen_group",
        &cache.get_bind_group_layout(&pipelines.sharpen_layout),
        &BindGroupEntries::sequential((&history.color[write].view, target.destination, params)),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let encoder = ctx.command_encoder();
    let total = diagnostics.time_span(encoder, "upscale");
    let mut pass = |label: &'static str, pipeline, group, size: UVec2| {
        let span = diagnostics.time_span(encoder, label);
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
        drop(pass);
        span.end(encoder);
    };
    pass("prepare", prepare, &prepare_group, frame.internal);
    pass("accumulate", accumulate, &accumulate_group, frame.picture);
    pass("sharpen", sharpen, &sharpen_group, frame.screen);
    total.end(encoder);

    history.finish_frame(frame.internal, frame.jitter);
}
