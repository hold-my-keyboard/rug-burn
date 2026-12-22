//! The render system that runs the denoiser's compute passes.

use super::pipelines::{DenoisePipelines, Pass, STEPS};
use super::prepare::TILE;
use super::state::{DenoiseFrame, DenoiseHistory, DenoiseParams, DenoiseView};
use crate::lens::view::LensView;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, ComputePassDescriptor, ComputePipeline, PipelineCache,
    UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewTarget;
use room_solari::realtime::SolariOutputs;

/// Pixels a shader invocation group covers along each side.
const GROUP: u32 = 8;

pub(super) fn denoise(
    view: ViewQuery<(
        &ViewTarget,
        &ViewPrepassTextures,
        &SolariOutputs,
        &DenoiseView,
        &DenoiseHistory,
        &DenoiseFrame,
        Option<&LensView>,
    )>,
    pipelines: Option<Res<DenoisePipelines>>,
    cache: Res<PipelineCache>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (target, prepass, light, frame, history, textures, lens) = view.into_inner();
    let Some(pipelines) = pipelines else { return };
    let Some(ready) = pipelines.ready(&cache) else {
        return;
    };
    let (Some(gbuffer), Some(depth), Some(motion)) = (
        prepass.deferred_view(),
        prepass.depth_only_view(),
        prepass.motion_vectors_view(),
    ) else {
        return;
    };

    let (newest, before) = history.newest();
    let old = &history.generations[newest];
    let new = &history.generations[1 - newest];
    let mut uniform = UniformBuffer::from(DenoiseParams::new(frame, before));
    uniform.write_buffer(ctx.render_device(), &queue);
    let Some(params) = uniform.binding() else {
        return;
    };
    let rounds = pipelines.rounds.each_ref().map(|round| round.binding());
    let device = ctx.render_device().clone();
    let raw_diffuse = &light.diffuse.default_view;
    let raw_specular = &light.specular.default_view;
    let slope = &textures.slope.default_view;
    let [diffuse_a, diffuse_b] = textures.diffuse.each_ref().map(|t| &t.default_view);
    let [specular_a, specular_b] = textures.specular.each_ref().map(|t| &t.default_view);
    let facts = &textures.facts.default_view;
    let [tiles_d, tiles_s, spread] = textures.tile_sums.each_ref().map(|t| &t.default_view);
    let [change_d, change_s] = textures.change.each_ref().map(|t| &t.default_view);

    macro_rules! group {
        ($pass:expr, $($entry:expr),+ $(,)?) => {
            bind(&device, &cache, &$pass, &BindGroupEntries::sequential((params.clone(), $($entry),+)))
        };
    }
    let guides_group = group!(pipelines.guides, gbuffer, depth, motion, &new.guide, slope);
    let temporal_group = group!(
        pipelines.temporal,
        raw_diffuse,
        raw_specular,
        &new.guide,
        slope,
        motion,
        &old.guide,
        &old.diffuse,
        &old.specular,
        &old.facts,
        &pipelines.linear_sampler,
        diffuse_a,
        specular_a,
        facts,
    );
    let tiles_group = group!(
        pipelines.tiles,
        raw_diffuse,
        raw_specular,
        diffuse_a,
        specular_a,
        facts,
        tiles_d,
        tiles_s,
        spread,
    );
    let change_group = group!(
        pipelines.change,
        tiles_d,
        tiles_s,
        spread,
        change_d,
        change_s,
    );
    let repair_group = group!(
        pipelines.repair,
        &new.guide,
        slope,
        diffuse_a,
        specular_a,
        facts,
        change_d,
        change_s,
        &pipelines.linear_sampler,
        &new.diffuse,
        &new.specular,
        &new.facts,
    );
    // The blur starts from the new history and goes back and forth between the two pairs.
    let mut blur_groups = Vec::with_capacity(STEPS.len());
    let mut blurred = (&new.diffuse, &new.specular);
    let mut free = [(diffuse_a, specular_a), (diffuse_b, specular_b)];
    for round in rounds {
        let Some(round) = round else { return };
        let [to, next] = free;
        blur_groups.push(group!(
            pipelines.atrous,
            round,
            &new.guide,
            slope,
            &new.facts,
            blurred.0,
            blurred.1,
            to.0,
            to.1,
        ));
        blurred = to;
        free = [next, to];
    }
    let color = target.get_unsampled_color_attachment();
    let exposure = lens.map_or(&pipelines.no_lens, |lens| &lens.exposure);
    let composite_group = group!(
        pipelines.composite,
        gbuffer,
        depth,
        blurred.0,
        blurred.1,
        exposure.as_entire_binding(),
        color.view,
    );

    let size = frame.lens.size;
    let tiles = size.map(|side| side.div_ceil(TILE));
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let encoder = ctx.command_encoder();
    let total = diagnostics.time_span(encoder, "denoise");
    let mut run =
        |label: &'static str, pipeline: &ComputePipeline, groups: &[BindGroup], size: UVec2| {
            let span = diagnostics.time_span(encoder, label);
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some(label),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            for group in groups {
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(size.x.div_ceil(GROUP), size.y.div_ceil(GROUP), 1);
            }
            drop(pass);
            span.end(encoder);
        };
    run("guides", ready.guides, &[guides_group], size);
    run("temporal", ready.temporal, &[temporal_group], size);
    run("tiles", ready.tiles, &[tiles_group], tiles);
    run("change", ready.change, &[change_group], tiles);
    run("repair", ready.repair, &[repair_group], size);
    run("blur", ready.atrous, &blur_groups, size);
    run("composite", ready.composite, &[composite_group], size);
    total.end(encoder);

    history.finish_frame(frame.lens);
}

fn bind<const N: usize>(
    device: &RenderDevice,
    cache: &PipelineCache,
    pass: &Pass,
    entries: &BindGroupEntries<'_, N>,
) -> BindGroup {
    device.create_bind_group(None, &cache.get_bind_group_layout(&pass.layout), entries)
}
