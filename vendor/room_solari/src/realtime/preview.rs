//! A quick look at [`SolariOutputs`](super::SolariOutputs) without a denoiser.

use super::{SolariLighting, SolariOutputs};
use bevy_asset::{AssetServer, load_embedded_asset};
use bevy_core_pipeline::prepass::ViewPrepassTextures;
use bevy_ecs::{prelude::*, resource::Resource, system::Commands};
use bevy_reflect::{Reflect, std_traits::ReflectDefault};
use bevy_render::{
    render_resource::{
        BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
        CachedComputePipelineId, ComputePassDescriptor, ComputePipelineDescriptor, PipelineCache,
        ShaderStages, StorageTextureAccess, TextureFormat, TextureSampleType,
        binding_types::{texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer},
    },
    renderer::{RenderContext, RenderDevice, ViewQuery},
    view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
};
use bevy_shader::ShaderDefVal;
use bevy_utils::default;

/// What [`SolariLighting::split_preview`] draws into the view target.
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[reflect(Default, Clone, PartialEq)]
pub enum SplitPreviewMode {
    /// Nothing: the view target is left alone.
    #[default]
    Off,
    /// Light times surface colour plus emission, as a denoiser's composite would make it.
    Composite,
    /// The diffuse light alone.
    Diffuse,
    /// The specular light alone.
    Specular,
    /// Distance of the diffuse ray, white at 200 units.
    DiffuseDistance,
    /// Distance of the specular ray, white at 200 units.
    SpecularDistance,
}

impl SplitPreviewMode {
    const ALL: [Self; 5] = [
        Self::Composite,
        Self::Diffuse,
        Self::Specular,
        Self::DiffuseDistance,
        Self::SpecularDistance,
    ];

    fn shader_def(self) -> Option<&'static str> {
        match self {
            Self::Off | Self::Composite => None,
            Self::Diffuse => Some("PREVIEW_DIFFUSE"),
            Self::Specular => Some("PREVIEW_SPECULAR"),
            Self::DiffuseDistance => Some("PREVIEW_DIFFUSE_DISTANCE"),
            Self::SpecularDistance => Some("PREVIEW_SPECULAR_DISTANCE"),
        }
    }
}

#[derive(Resource)]
pub struct SplitPreviewPipeline {
    layout: BindGroupLayoutDescriptor,
    pipelines: Vec<(SplitPreviewMode, CachedComputePipelineId)>,
}

pub fn init_split_preview_pipeline(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    asset_server: Res<AssetServer>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "solari_split_preview_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::ReadWrite),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_2d(TextureSampleType::Uint),
                texture_depth_2d(),
                uniform_buffer::<ViewUniform>(true),
            ),
        ),
    );
    let pipelines = SplitPreviewMode::ALL
        .into_iter()
        .map(|mode| {
            let shader_defs: Vec<ShaderDefVal> =
                mode.shader_def().map(Into::into).into_iter().collect();
            let id = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("solari_split_preview_pipeline".into()),
                layout: vec![layout.clone()],
                shader: load_embedded_asset!(asset_server.as_ref(), "preview.wesl"),
                shader_defs,
                entry_point: Some("preview".into()),
                ..default()
            });
            (mode, id)
        })
        .collect();
    commands.insert_resource(SplitPreviewPipeline { layout, pipelines });
}

pub fn split_preview(
    view: ViewQuery<(
        &SolariLighting,
        &SolariOutputs,
        &ViewTarget,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    preview: Option<Res<SplitPreviewPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    render_device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (solari_lighting, outputs, view_target, prepass_textures, view_uniform_offset) =
        view.into_inner();
    let Some(preview) = preview else { return };
    if solari_lighting.split_preview == SplitPreviewMode::Off {
        return;
    }
    let (Some(pipeline_id), Some(gbuffer), Some(depth_buffer), Some(view_uniforms_binding)) = (
        preview
            .pipelines
            .iter()
            .find(|(mode, _)| *mode == solari_lighting.split_preview)
            .map(|(_, id)| *id),
        prepass_textures.deferred_view(),
        prepass_textures.depth_only_view(),
        view_uniforms.uniforms.binding(),
    ) else {
        return;
    };
    let Some(pipeline) = pipeline_cache.get_compute_pipeline(pipeline_id) else {
        return;
    };

    let attachment = view_target.get_unsampled_color_attachment();
    let bind_group = render_device.create_bind_group(
        "solari_split_preview_bind_group",
        &pipeline_cache.get_bind_group_layout(&preview.layout),
        &BindGroupEntries::sequential((
            attachment.view,
            &outputs.diffuse.default_view,
            &outputs.specular.default_view,
            gbuffer,
            depth_buffer,
            view_uniforms_binding,
        )),
    );

    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("solari_split_preview"),
            timestamp_writes: None,
        });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[view_uniform_offset.offset]);
    pass.dispatch_workgroups(outputs.size.x.div_ceil(8), outputs.size.y.div_ceil(8), 1);
}
