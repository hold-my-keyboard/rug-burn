//! NVIDIA DLSS in place of our own upscaler and denoiser, compiled in with the feature `dlss`.
//!
//! It is used by itself wherever the graphics card can do it:
//!
//! * Ray Reconstruction in `RtMode::Full`. It denoises and upscales in one step, so our denoiser stays
//!   off and Solari puts its noisy light into the picture itself.
//! * Super Resolution in the other modes, and in `Full` when the card or the driver has no Ray
//!   Reconstruction.
//!
//! Building it needs the DLSS and Vulkan SDKs (<https://github.com/bevyengine/dlss_wgpu>). The game has to
//! call [`before_default_plugins`]. Without an SDK the code can be type-checked with
//! `--features dlss,bevy/force_disable_dlss`, which leaves out everything of NVIDIA's.

use crate::camera::{GameCamera, LightingMode};
use crate::settings::{RenderSettings, RtMode};
use crate::upscale::{UpscaledElsewhere, Upscaler};
use bevy::anti_alias::dlss::{
    Dlss, DlssPerfQualityMode, DlssProjectId, DlssRayReconstructionFeature,
    DlssRayReconstructionSupported, DlssSuperResolutionFeature, DlssSuperResolutionSupported,
    ViewDlssRayReconstructionTextures,
};
use bevy::asset::uuid::Uuid;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::core_3d::main_opaque_pass_3d;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, MipBias, TemporalJitter};
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::TextureCache;
use bevy::render::view::{ExtractedView, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

/// Tells the driver which program this is, so that it can keep settings for it.
const PROJECT: Uuid = Uuid::from_u128(0x5ca1_e640_4004_4a1d_8e55_0f0a_2b0d_1c64);

/// DLSS asks for its Vulkan extensions while the graphics device is made: call this before adding
/// Bevy's plug-ins.
pub fn before_default_plugins(app: &mut App) {
    app.insert_resource(DlssProjectId(PROJECT));
}

/// The step of DLSS that comes closest to a render scale.
fn quality(scale: f32) -> DlssPerfQualityMode {
    match scale {
        s if s > 0.85 => DlssPerfQualityMode::Dlaa,
        s if s > 0.62 => DlssPerfQualityMode::Quality,
        s if s > 0.54 => DlssPerfQualityMode::Balanced,
        s if s > 0.42 => DlssPerfQualityMode::Performance,
        _ => DlssPerfQualityMode::UltraPerformance,
    }
}

/// What this module has put on a camera.
#[derive(Component, Clone, Copy, PartialEq)]
struct Chosen {
    reconstructs: bool,
    quality: DlssPerfQualityMode,
}

type Everything = (
    Dlss<DlssSuperResolutionFeature>,
    Dlss<DlssRayReconstructionFeature>,
    UpscaledElsewhere,
    Chosen,
);

/// Hands every game camera to the best that is there, and back to our own upscaler for the path
/// tracer, which averages by itself.
fn choose(
    mut commands: Commands,
    settings: Res<RenderSettings>,
    upscales: Option<Res<DlssSuperResolutionSupported>>,
    reconstructs: Option<Res<DlssRayReconstructionSupported>>,
    cameras: Query<(Entity, &LightingMode, Option<&Chosen>), With<GameCamera>>,
) {
    for (entity, mode, now) in &cameras {
        let wanted = (mode.0 != RtMode::Reference && upscales.is_some()).then(|| Chosen {
            reconstructs: mode.0 == RtMode::Full && settings.denoise && reconstructs.is_some(),
            quality: quality(settings.render_scale),
        });
        if wanted.as_ref() == now {
            continue;
        }
        let mut camera = commands.entity(entity);
        camera.remove::<(Everything, Upscaler, TemporalJitter, MipBias)>();
        let Some(chosen) = wanted else { continue };
        camera.insert((
            chosen,
            UpscaledElsewhere {
                denoises: chosen.reconstructs,
            },
        ));
        if chosen.reconstructs {
            camera.insert(Dlss::<DlssRayReconstructionFeature> {
                perf_quality_mode: chosen.quality,
                reset: true,
                ..default()
            });
        } else {
            camera.insert(Dlss::<DlssSuperResolutionFeature> {
                perf_quality_mode: chosen.quality,
                reset: true,
                ..default()
            });
        }
    }
}

const ALBEDO: TextureFormat = TextureFormat::Rgba8Unorm;
const NORMAL: TextureFormat = TextureFormat::Rgba16Float;
const DEPTH: TextureFormat = TextureFormat::R32Float;
const MOTION: TextureFormat = TextureFormat::Rg16Float;

/// The pass that takes the G-buffer apart for Ray Reconstruction.
#[derive(Resource)]
struct GuidePipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}

fn start(mut commands: Commands, cache: Res<PipelineCache>, assets: Res<AssetServer>) {
    let write = |format| texture_storage_2d(format, StorageTextureAccess::WriteOnly);
    let layout = BindGroupLayoutDescriptor::new(
        "dlss_guides_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<ViewUniform>(true),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Uint),
                texture_2d(TextureSampleType::Float { filterable: false }),
                write(ALBEDO),
                write(ALBEDO),
                write(NORMAL),
                write(DEPTH),
                write(MOTION),
            ),
        ),
    );
    let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("dlss_guides".into()),
        layout: vec![layout.clone()],
        shader: load_embedded_asset!(assets.as_ref(), "dlss.wesl"),
        entry_point: Some("guides".into()),
        ..default()
    });
    commands.insert_resource(GuidePipeline { layout, id });
}

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
    views: Query<(Entity, &MainPassResolutionOverride), With<Dlss<DlssRayReconstructionFeature>>>,
) {
    for (entity, internal) in &views {
        let mut texture = |label, format| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: internal.0.to_extents(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                    view_formats: &[],
                },
            )
        };
        commands
            .entity(entity)
            .insert(ViewDlssRayReconstructionTextures {
                diffuse_albedo: texture("dlss_diffuse_albedo", ALBEDO),
                specular_albedo: texture("dlss_specular_albedo", ALBEDO),
                normal_roughness: texture("dlss_normal_roughness", NORMAL),
                depth: texture("dlss_depth", DEPTH),
                specular_motion_vectors: texture("dlss_specular_motion", MOTION),
            });
    }
}

fn write_guides(
    view: ViewQuery<(
        &ViewDlssRayReconstructionTextures,
        &ViewPrepassTextures,
        &ViewUniformOffset,
        &MainPassResolutionOverride,
    )>,
    pipeline: Res<GuidePipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ViewUniforms>,
    mut ctx: RenderContext,
) {
    let (guides, prepass, offset, internal) = view.into_inner();
    let (Some(ready), Some(uniform), Some(depth), Some(gbuffer), Some(motion)) = (
        cache.get_compute_pipeline(pipeline.id),
        uniforms.uniforms.binding(),
        prepass.depth_only_view(),
        prepass.deferred_view(),
        prepass.motion_vectors_view(),
    ) else {
        return;
    };
    let group = ctx.render_device().create_bind_group(
        "dlss_guides",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            uniform,
            depth,
            gbuffer,
            motion,
            &guides.diffuse_albedo.default_view,
            &guides.specular_albedo.default_view,
            &guides.normal_roughness.default_view,
            &guides.depth.default_view,
            &guides.specular_motion_vectors.default_view,
        )),
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("dlss_guides"),
            timestamp_writes: None,
        });
    let span = diagnostics.pass_span(&mut pass, "dlss_guides");
    pass.set_pipeline(ready);
    pass.set_bind_group(0, &group, &[offset.offset]);
    pass.dispatch_workgroups(internal.0.x.div_ceil(8), internal.0.y.div_ceil(8), 1);
    span.end(&mut pass);
}

/// The views DLSS takes care of.
type Ours = (With<ExtractedCamera>, Without<Upscaler>);

/// Tells the renderer how much of the picture is really drawn, as `camera` does for our upscaler.
fn show_internal_size(mut views: Query<(&mut ExtractedView, &MainPassResolutionOverride), Ours>) {
    for (mut view, internal) in &mut views {
        view.viewport.z = internal.0.x;
        view.viewport.w = internal.0.y;
    }
}

/// While DLSS sets up a view it takes the size of the view for that of the finished picture.
fn show_full_size(
    mut views: Query<
        (&mut ExtractedView, &ExtractedCamera),
        (Without<Upscaler>, With<MainPassResolutionOverride>),
    >,
) {
    for (mut view, camera) in &mut views {
        if let Some(full) = camera.physical_viewport_size {
            view.viewport.z = full.x;
            view.viewport.w = full.y;
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "dlss.wesl");
    app.add_systems(PostUpdate, choose);
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, start)
        .add_systems(
            Render,
            (
                show_internal_size
                    .after(RenderSystems::PrepareMeshes)
                    .before(RenderSystems::CreateViews),
                show_full_size
                    .after(RenderSystems::CreateViews)
                    .before(RenderSystems::PrepareViews),
                show_internal_size
                    .after(RenderSystems::PrepareViews)
                    .before(RenderSystems::Queue),
                prepare.in_set(RenderSystems::PrepareResources),
            ),
        )
        .add_systems(
            Core3d,
            write_guides
                .after(main_opaque_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}
