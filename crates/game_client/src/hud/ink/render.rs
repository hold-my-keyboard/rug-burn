//! Puts the display list on the screen: one buffer, one texture, one draw call, right before Bevy's
//! interface, so that menus, dialogs and toasts lie on top.

use super::atlas::{ATLAS_SIZE, Patch};
use super::chart::{Chart, FLOORS};
use super::{Ink, Prim};
use crate::ui::ViewMetrics;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::Core3dSystems;
use bevy::core_pipeline::schedule::Core3d;
use bevy::core_pipeline::upscaling::upscaling;
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only_sized, texture_2d, texture_2d_array, uniform_buffer_sized,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::sync_world::RenderEntity;
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};
use bevy::ui_render::render_pass::ui_pass;
use bytemuck::{Pod, Zeroable};
use std::num::NonZero;

/// What all shapes share. `ink.wesl` has the same struct.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Sheet {
    /// Size of the window in design pixels.
    size: [f32; 2],
    /// Real pixels per design pixel.
    scale: f32,
    padding: f32,
}

/// The display list on its way to the graphics card.
#[derive(Resource, Default)]
struct Frame {
    prims: Vec<Prim>,
    patches: Vec<Patch>,
    /// A new map for the radar.
    chart: Option<Chart>,
    sheet: Sheet,
    /// The camera that carries the interface.
    view: Option<Entity>,
}

/// What the draw call needs; `None` while the shader compiles or there is nothing to draw.
#[derive(Resource, Default)]
struct Ready(Option<(BindGroup, CachedRenderPipelineId, u32)>);

#[derive(Resource)]
struct Buffers {
    sheet: RawBufferVec<Sheet>,
    prims: RawBufferVec<Prim>,
}

impl Default for Buffers {
    fn default() -> Self {
        Self {
            sheet: RawBufferVec::new(BufferUsages::UNIFORM),
            prims: RawBufferVec::new(BufferUsages::STORAGE),
        }
    }
}

#[derive(Resource)]
struct InkPipeline {
    layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    atlas: Texture,
    atlas_view: TextureView,
    sampler: Sampler,
    chart_view: TextureView,
}

impl SpecializedRenderPipeline for InkPipeline {
    type Key = TextureFormat;

    fn specialize(&self, format: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("hud".into()),
            layout: vec![self.layout.clone()],
            vertex: VertexState {
                shader: self.shader.clone(),
                entry_point: Some("vertex".into()),
                buffers: Vec::<VertexBufferLayout>::new(),
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                entry_point: Some("fragment".into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn setup(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>) {
    let atlas = device.create_texture(&TextureDescriptor {
        label: Some("hud atlas"),
        size: Extent3d {
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::R16Float,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = BindGroupLayoutDescriptor::new(
        "hud",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer_sized(false, NonZero::new(size_of::<Sheet>() as u64)),
                storage_buffer_read_only_sized(false, NonZero::new(size_of::<Prim>() as u64)),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d_array(TextureSampleType::Uint),
            ),
        ),
    );
    commands.insert_resource(InkPipeline {
        layout,
        chart_view: chart_texture(&device, UVec2::ONE).1,
        shader: load_embedded_asset!(assets.as_ref(), "ink.wesl"),
        atlas_view: atlas.create_view(&TextureViewDescriptor::default()),
        atlas,
        sampler: device.create_sampler(&SamplerDescriptor {
            label: Some("hud atlas"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
    });
}

/// One layer per floor.
fn chart_texture(device: &RenderDevice, size: UVec2) -> (Texture, TextureView) {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("hud chart"),
        size: Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: FLOORS as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::R16Uint,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    (texture, view)
}

fn extract(
    mut world: ResMut<MainWorld>,
    mut frame: ResMut<Frame>,
    mut cameras: Local<
        Option<QueryState<(RenderEntity, &'static Camera), With<IsDefaultUiCamera>>>,
    >,
) {
    let cameras = cameras.get_or_insert_with(|| world.query_filtered());
    let view = cameras
        .iter(&world)
        .find(|(_, camera)| camera.is_active)
        .and_then(|(entity, camera)| Some((entity, camera.physical_viewport_size()?)));
    let design = world.resource::<ViewMetrics>().size;
    frame.view = view.map(|(entity, _)| entity);
    if let Some((_, pixels)) = view {
        frame.sheet = Sheet {
            size: design.max(Vec2::ONE).into(),
            scale: pixels.y as f32 / design.y.max(1.0),
            padding: 0.0,
        };
    }
    let mut ink = world.resource_mut::<Ink>();
    frame.prims.clone_from(&ink.prims);
    frame.patches.append(&mut ink.atlas.patches);
    if let Some(chart) = ink.chart.take() {
        frame.chart = Some(chart);
    }
}

fn prepare(
    mut frame: ResMut<Frame>,
    mut ready: ResMut<Ready>,
    mut buffers: ResMut<Buffers>,
    mut pipeline: ResMut<InkPipeline>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<InkPipeline>>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    views: Query<&ExtractedView>,
) {
    ready.0 = None;
    for patch in frame.patches.drain(..) {
        let size = patch.tile.size.extend(1);
        let texels = bytemuck::cast_slice(&patch.tile.texels);
        copy(&queue, &pipeline.atlas, patch.at, size, texels);
    }
    if let Some(chart) = frame.chart.take() {
        let (texture, view) = chart_texture(&device, chart.size);
        let size = chart.size.extend(FLOORS as u32);
        copy(
            &queue,
            &texture,
            UVec2::ZERO,
            size,
            bytemuck::cast_slice(&chart.texels),
        );
        pipeline.chart_view = view;
    }
    let Some(view) = frame.view.and_then(|view| views.get(view).ok()) else {
        return;
    };
    // Ask for the shader even when there is nothing to draw: it compiles behind the loading screen.
    let id = pipelines.specialize(&cache, &pipeline, view.target_format);
    let count = frame.prims.len() as u32;
    if count == 0 {
        return;
    }
    let buffers = &mut *buffers;
    buffers.sheet.clear();
    buffers.sheet.push(frame.sheet);
    buffers.sheet.write_buffer(&device, &queue);
    buffers.prims.clear();
    buffers.prims.extend(frame.prims.iter().copied());
    buffers.prims.write_buffer(&device, &queue);
    let (Some(sheet), Some(prims)) = (buffers.sheet.binding(), buffers.prims.binding()) else {
        return;
    };
    let group = device.create_bind_group(
        "hud",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            sheet,
            prims,
            &pipeline.atlas_view,
            &pipeline.sampler,
            &pipeline.chart_view,
        )),
    );
    ready.0 = Some((group, id, count));
}

/// Writes texels of two bytes each.
fn copy(queue: &RenderQueue, texture: &Texture, at: UVec2, size: UVec3, texels: &[u8]) {
    queue.write_texture(
        TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Origin3d {
                x: at.x,
                y: at.y,
                z: 0,
            },
            aspect: TextureAspect::All,
        },
        texels,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.x * 2),
            rows_per_image: Some(size.y),
        },
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: size.z,
        },
    );
}

fn draw(
    view: ViewQuery<(Entity, &ViewTarget, &ExtractedCamera)>,
    frame: Res<Frame>,
    ready: Res<Ready>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (entity, target, camera) = view.into_inner();
    let Some((group, id, count)) = ready.0.as_ref().filter(|_| frame.view == Some(entity)) else {
        return;
    };
    let Some(pipeline) = cache.get_render_pipeline(*id) else {
        return;
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("hud"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "hud");
    if let Some(viewport) = camera.viewport.as_ref() {
        pass.set_camera_viewport(viewport);
    }
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..6, 0..*count);
    span.end(&mut pass);
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ink.wesl");
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .init_resource::<Frame>()
        .init_resource::<Ready>()
        .init_resource::<Buffers>()
        .init_resource::<SpecializedRenderPipelines<InkPipeline>>()
        .add_systems(bevy::render::RenderStartup, setup)
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
        .add_systems(
            Core3d,
            draw.after(Core3dSystems::PostProcess)
                .before(ui_pass)
                .before(upscaling),
        );
}
