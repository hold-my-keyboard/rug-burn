//! Draws both layers.

use super::ParticleSystems;
use super::frame::{GpuFrame, ParticleBuffers};
use crate::camera::GameCamera;
use crate::lens::view::LensView;
use crate::upscale::UpscaleSystems;
use bevy::asset::{RenderAssetUsages, embedded_asset, load_embedded_asset};
use bevy::camera::{MainPassResolutionOverride, Viewport};
use bevy::core_pipeline::core_3d::{CORE_3D_DEPTH_FORMAT, main_transparent_pass_3d};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only_sized, texture_2d_array, texture_depth_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::GpuImage;
use bevy::render::view::{
    ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms,
};
use bevy::render::{Extract, ExtractSchedule, RenderApp, RenderStartup};
use bevy::shader::load_shader_library;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};

/// The game camera always draws in high dynamic range.
const HDR: TextureFormat = TextureFormat::Rgba16Float;

/// On every view that shows particles (in the render world).
#[derive(Component)]
pub(super) struct ParticleView;

fn mark_views(mut commands: Commands, cameras: Extract<Query<RenderEntity, With<GameCamera>>>) {
    for camera in &cameras {
        commands.entity(camera).insert(ParticleView);
    }
}

/// The films of smoke and fire. Missing until they are loaded.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
struct Films([Handle<Image>; 2]);

#[derive(Resource)]
struct LoadingFilms(Task<Option<[Image; 2]>>);

/// Whether smoke and fire can be drawn: their films are read in the background after the start.
pub fn films_ready(world: &World) -> bool {
    !world.contains_resource::<LoadingFilms>()
}

fn load_films(mut commands: Commands) {
    let task = AsyncComputeTaskPool::get()
        .spawn(async move { asset_gen::flipbook::load().map(|sides| sides.map(film_image)) });
    commands.insert_resource(LoadingFilms(task));
}

fn film_image(blocks: Vec<u8>) -> Image {
    use asset_gen::flipbook::{FILMS, MIPS, SIZE};
    let mut image = Image::new_uninit(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: FILMS.len() as u32,
        },
        TextureDimension::D2,
        TextureFormat::Bc7RgbaUnorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = MIPS;
    image.data = Some(blocks);
    image
}

fn finish_films(
    mut commands: Commands,
    loading: Option<ResMut<LoadingFilms>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut loading) = loading else { return };
    let Some(result) = block_on(future::poll_once(&mut loading.0)) else {
        return;
    };
    commands.remove_resource::<LoadingFilms>();
    match result {
        Some(films) => commands.insert_resource(Films(films.map(|film| images.add(film)))),
        None => error!("no smoke: cannot read assets/textures/vfx/*.png"),
    }
}

#[derive(Resource)]
struct ParticlePipelines {
    soft_layout: BindGroupLayoutDescriptor,
    hot_layout: BindGroupLayoutDescriptor,
    film_sampler: Sampler,
    soft: CachedRenderPipelineId,
    hot: CachedRenderPipelineId,
}

fn init_pipelines(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    cache: Res<PipelineCache>,
) {
    let stages = ShaderStages::VERTEX_FRAGMENT;
    let soft_layout = BindGroupLayoutDescriptor::new(
        "puffs",
        &BindGroupLayoutEntries::sequential(
            stages,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<GpuFrame>(false),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                texture_depth_2d(),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let hot_layout = BindGroupLayoutDescriptor::new(
        "sparks",
        &BindGroupLayoutEntries::sequential(
            stages,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<GpuFrame>(false),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                texture_depth_2d(),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let pipeline = |label: &'static str,
                    layout: &BindGroupLayoutDescriptor,
                    shader: Handle<Shader>,
                    blend,
                    topology,
                    depth_stencil| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            vertex: VertexState {
                shader: shader.clone(),
                ..default()
            },
            fragment: Some(FragmentState {
                shader,
                targets: vec![Some(ColorTargetState {
                    format: HDR,
                    blend: Some(blend),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            primitive: PrimitiveState {
                topology,
                ..default()
            },
            depth_stencil,
            ..default()
        })
    };
    let soft = pipeline(
        "puffs",
        &soft_layout,
        load_embedded_asset!(assets.as_ref(), "soft.wesl"),
        BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        PrimitiveTopology::TriangleStrip,
        Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: default(),
            bias: default(),
        }),
    );
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    let hot = pipeline(
        "sparks",
        &hot_layout,
        load_embedded_asset!(assets.as_ref(), "hot.wesl"),
        BlendState {
            color: add,
            alpha: add,
        },
        PrimitiveTopology::TriangleList,
        None,
    );
    commands.insert_resource(ParticlePipelines {
        soft_layout,
        hot_layout,
        film_sampler: device.create_sampler(&SamplerDescriptor {
            label: Some("smoke film"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..default()
        }),
        soft,
        hot,
    });
}

fn draw_puffs(
    view: ViewQuery<
        (
            &ExtractedCamera,
            &ViewTarget,
            &ViewDepthStencilTexture,
            Option<&MainPassResolutionOverride>,
            &ViewUniformOffset,
            &ViewPrepassTextures,
            Option<&LensView>,
        ),
        With<ParticleView>,
    >,
    buffers: Option<Res<ParticleBuffers>>,
    pipelines: Option<Res<ParticlePipelines>>,
    cache: Res<PipelineCache>,
    films: Option<Res<Films>>,
    images: Res<RenderAssets<GpuImage>>,
    view_uniforms: Res<ViewUniforms>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (camera, target, depth, resolution, view_offset, prepass, lens) = view.into_inner();
    let (Some(buffers), Some(pipelines), Some(films)) = (buffers, pipelines, films) else {
        return;
    };
    if buffers.soft.count == 0 || target.main_texture_format() != HDR {
        return;
    }
    let (Some(pipeline), Some(view_binding), Some(frame), Some(solid), Some(film_a), Some(film_b)) = (
        cache.get_render_pipeline(pipelines.soft),
        view_uniforms.uniforms.binding(),
        buffers.frame.binding(),
        prepass.depth_only_view(),
        images.get(&films.0[0]),
        images.get(&films.0[1]),
    ) else {
        return;
    };
    let bind_group = device.create_bind_group(
        "puffs",
        &cache.get_bind_group_layout(&pipelines.soft_layout),
        &BindGroupEntries::sequential((
            view_binding,
            frame,
            buffers.soft.particles.as_entire_binding(),
            buffers.soft.order.as_entire_binding(),
            solid,
            &film_a.texture_view,
            &film_b.texture_view,
            &pipelines.film_sampler,
            lens.map_or(&buffers.no_lens, |lens| &lens.exposure)
                .as_entire_binding(),
        )),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("puffs"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "puffs");
    if let Some(viewport) =
        Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution)
    {
        pass.set_camera_viewport(&viewport);
    }
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[view_offset.offset]);
    pass.draw(0..4, 0..buffers.soft.count);
    span.end(&mut pass);
}

fn draw_sparks(
    view: ViewQuery<
        (
            &ExtractedCamera,
            &ViewTarget,
            &ViewUniformOffset,
            &ViewPrepassTextures,
            Option<&LensView>,
        ),
        With<ParticleView>,
    >,
    buffers: Option<Res<ParticleBuffers>>,
    pipelines: Option<Res<ParticlePipelines>>,
    cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (camera, target, view_offset, prepass, lens) = view.into_inner();
    let (Some(buffers), Some(pipelines)) = (buffers, pipelines) else {
        return;
    };
    if buffers.hot.count == 0 || target.main_texture_format() != HDR {
        return;
    }
    let (Some(pipeline), Some(view_binding), Some(frame), Some(solid)) = (
        cache.get_render_pipeline(pipelines.hot),
        view_uniforms.uniforms.binding(),
        buffers.frame.binding(),
        prepass.depth_only_view(),
    ) else {
        return;
    };
    let bind_group = device.create_bind_group(
        "sparks",
        &cache.get_bind_group_layout(&pipelines.hot_layout),
        &BindGroupEntries::sequential((
            view_binding,
            frame,
            buffers.hot.particles.as_entire_binding(),
            buffers.hot.order.as_entire_binding(),
            solid,
            lens.map_or(&buffers.no_lens, |lens| &lens.exposure)
                .as_entire_binding(),
        )),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("sparks"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "sparks");
    if let Some(viewport) = camera.viewport.as_ref() {
        pass.set_camera_viewport(viewport);
    }
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[view_offset.offset]);
    pass.draw(0..6, 0..buffers.hot.count);
    span.end(&mut pass);
}

pub(super) fn plugin(app: &mut App) {
    load_shader_library!(app, "types.wesl");
    load_shader_library!(app, "flakes.wesl");
    embedded_asset!(app, "soft.wesl");
    embedded_asset!(app, "hot.wesl");
    app.add_plugins(ExtractResourcePlugin::<Films>::default())
        .add_systems(Startup, load_films)
        .add_systems(Update, finish_films);
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, init_pipelines)
        .add_systems(ExtractSchedule, mark_views)
        .configure_sets(
            Core3d,
            (
                ParticleSystems::Soft
                    .in_set(Core3dSystems::MainPass)
                    .after(main_transparent_pass_3d),
                ParticleSystems::Hot
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .after(UpscaleSystems),
            ),
        )
        .add_systems(
            Core3d,
            (
                draw_puffs.in_set(ParticleSystems::Soft),
                draw_sparks.in_set(ParticleSystems::Hot),
            ),
        );
}
