//! Dust motes that glint in the beams, see `shaders/motes.wesl`.

use super::node::AirKernels;
use super::view::{AirUniform, AirView};
use crate::lens::uniform::LensUniform;
use crate::lens::view::LensView;
use bevy::asset::{AssetServer, load_embedded_asset};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_3d, texture_depth_2d, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent,
    BlendFactor, BlendOperation, BlendState, CachedRenderPipelineId, ColorTargetState, ColorWrites,
    FragmentState, LoadOp, Operations, PipelineCache, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, SamplerBindingType, ShaderStages, StoreOp,
    TextureFormat, TextureSampleType, VertexState,
};
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};

/// Motes in the cube around the camera. Only those in a beam are drawn, a few dozen at a time.
const MOTES: u32 = 3_200;

/// The pipeline that draws the motes.
#[derive(Resource)]
pub(crate) struct MotePipeline {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedRenderPipelineId,
}

/// One plus one: light on top of light.
pub(super) const ADDITIVE: BlendComponent = BlendComponent {
    src_factor: BlendFactor::One,
    dst_factor: BlendFactor::One,
    operation: BlendOperation::Add,
};

pub(crate) fn init_motes(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
) {
    let shader = load_embedded_asset!(assets.as_ref(), "shaders/motes.wesl");
    let layout = BindGroupLayoutDescriptor::new(
        "air_motes",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<AirUniform>(false),
                uniform_buffer::<LensUniform>(false),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d(),
            ),
        ),
    );
    let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("air_motes".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            entry_point: Some("place".into()),
            ..default()
        },
        fragment: Some(FragmentState {
            shader,
            entry_point: Some("draw".into()),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: Some(BlendState {
                    color: ADDITIVE,
                    alpha: ADDITIVE,
                }),
                write_mask: ColorWrites::COLOR,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(MotePipeline { layout, pipeline });
}

/// Draws the motes into a layer that the lens adds to the picture.
pub(crate) fn motes(
    view: ViewQuery<(
        &AirView,
        &LensView,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    motes: Option<Res<MotePipeline>>,
    kernels: Option<Res<AirKernels>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ViewUniforms>,
    mut ctx: RenderContext,
) {
    let (air, lens, prepass, offset) = view.into_inner();
    let (Some(motes), Some(kernels)) = (motes, kernels) else {
        return;
    };
    let (Some(view), Some(air_uniform), Some(lens_uniform), Some(depth)) = (
        uniforms.uniforms.binding(),
        air.uniform.binding(),
        lens.uniform.binding(),
        prepass.depth_only_view(),
    ) else {
        return;
    };
    let device = ctx.render_device().clone();
    let group = device.create_bind_group(
        "air_motes",
        &cache.get_bind_group_layout(&motes.layout),
        &BindGroupEntries::sequential((
            view,
            air_uniform,
            lens_uniform,
            &air.sun_map,
            &kernels.pattern,
            &kernels.repeat,
            depth,
        )),
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let encoder = ctx.command_encoder();
    let span = diagnostics.time_span(encoder, "volumetrics/motes");
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("volumetrics/motes"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &lens.textures.motes,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(LinearRgba::NONE.into()),
                    store: StoreOp::Store,
                },
            })],
            ..default()
        });
        if let Some(pipeline) = cache
            .get_render_pipeline(motes.pipeline)
            .filter(|_| !air.empty)
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[offset.offset]);
            pass.draw(0..6, 0..MOTES);
        }
    }
    span.end(encoder);
}
