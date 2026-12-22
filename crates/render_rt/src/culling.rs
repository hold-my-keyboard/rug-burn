//! Things hidden behind other things are not drawn, at every internal resolution.
//!
//! Bevy does the work ([`OcclusionCulling`]): the G-buffer first gets what was visible in the last
//! frame, its depth is boiled down to a pyramid of farthest distances, and the box of everything
//! else is tested against that. But at a reduced internal resolution the picture fills only a
//! corner of the depth buffer, Bevy boils down the whole of it, and visible things would go
//! missing. So here the corner is copied out, and the pyramid is made from the copy.

use crate::camera::GameCamera;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT;
use bevy::core_pipeline::mip_generation::experimental::depth::{
    DownsampleDepthPipelines, ViewDepthPyramid, ViewDownsampleDepthBindGroup,
    early_downsample_depth, late_downsample_depth,
};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::pbr::late_gpu_preprocess;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::render_resource::binding_types::texture_depth_2d;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

#[derive(Resource)]
struct CornerPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
}

/// The drawn part of the depth buffer of a view that fills only a corner of it.
#[derive(Component)]
struct DepthCorner {
    copy: CachedTexture,
    copy_group: BindGroup,
    pyramid_group: BindGroup,
    size: UVec2,
}

fn start(
    mut commands: Commands,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "depth_corner_layout",
        &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_depth_2d()),
    );
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("depth_corner".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: load_embedded_asset!(assets.as_ref(), "culling.wesl"),
            entry_point: Some("corner".into()),
            targets: Vec::new(),
            ..default()
        }),
        depth_stencil: Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Always),
            stencil: default(),
            bias: default(),
        }),
        ..default()
    });
    commands.insert_resource(CornerPipeline { layout, id });
}

/// Takes views that fill only a corner of their depth buffer over from Bevy.
fn prepare(
    mut commands: Commands,
    views: Query<(
        Entity,
        &ExtractedView,
        &ViewDepthPyramid,
        &ViewDepthStencilTexture,
        Has<DepthCorner>,
    )>,
    pipeline: Res<CornerPipeline>,
    pyramids: Option<Res<DownsampleDepthPipelines>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
) {
    let Some(pyramids) = pyramids else { return };
    for (entity, view, pyramid, depth, taken) in &views {
        let size = view.viewport.zw();
        let whole = depth.texture().size();
        let mut entity = commands.entity(entity);
        if size == UVec2::new(whole.width, whole.height) {
            if taken {
                entity.remove::<DepthCorner>();
            }
            continue;
        }
        let views = depth.attachment.depth_stencil_views();
        let Some(source) = views.depth_only_view() else {
            continue;
        };
        let copy = textures.get(
            &device,
            TextureDescriptor {
                label: Some("depth_corner"),
                size: Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: CORE_3D_DEPTH_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        let copy_group = device.create_bind_group(
            "depth_corner",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::single(source),
        );
        let pyramid_group = pyramid.create_bind_group(
            &device,
            "depth_corner_pyramid",
            &cache.get_bind_group_layout(&pyramids.first.bind_group_layout),
            &copy.default_view,
            &pyramids.sampler,
        );
        // Without its bind group Bevy leaves the pyramid of this view alone.
        entity
            .remove::<ViewDownsampleDepthBindGroup>()
            .insert(DepthCorner {
                copy,
                copy_group,
                pyramid_group,
                size,
            });
    }
}

/// Copies the corner and builds the pyramid from it: once for what was hidden in the last frame,
/// and once at the end for the next frame.
fn build_pyramid(
    view: ViewQuery<(&DepthCorner, &ViewDepthPyramid)>,
    pipeline: Res<CornerPipeline>,
    pyramids: Option<Res<DownsampleDepthPipelines>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (corner, pyramid) = view.into_inner();
    let Some(pyramids) = pyramids else { return };
    let (Some(copy), Some(first), Some(second)) = (
        cache.get_render_pipeline(pipeline.id),
        pyramids
            .first
            .pipeline_id
            .and_then(|id| cache.get_compute_pipeline(id)),
        pyramids
            .second
            .pipeline_id
            .and_then(|id| cache.get_compute_pipeline(id)),
    ) else {
        return;
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "depth_pyramid");
    let mut pass = ctx
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("depth_corner"),
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &corner.copy.default_view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..default()
        });
    pass.set_pipeline(copy);
    pass.set_bind_group(0, &corner.copy_group, &[]);
    pass.draw(0..3, 0..1);
    drop(pass);
    pyramid.downsample_depth_with_ctx(
        "depth_pyramid",
        &mut ctx,
        corner.size,
        &corner.pyramid_group,
        first,
        second,
    );
    span.end(ctx.command_encoder());
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "culling.wesl");
    app.register_required_components::<GameCamera, OcclusionCulling>();
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, start)
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(
            Core3d,
            (
                build_pyramid
                    .after(early_downsample_depth)
                    .before(late_gpu_preprocess),
                build_pyramid
                    .after(late_downsample_depth)
                    .in_set(Core3dSystems::PostProcess),
            ),
        );
}
