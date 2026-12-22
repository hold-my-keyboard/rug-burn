//! Uploads marks and multiplies them onto the picture.

use super::{CLOCK_WRAP, GpuMark, MAX_MARKS, MarkSystems, Marks};
use crate::camera::GameCamera;
use crate::denoise::DenoiseSystems;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::camera::{MainPassResolutionOverride, Viewport};
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, texture_depth_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::sync_world::RenderEntity;
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{
    Extract, ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
};

const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// Of the strip of triangles that makes one mark: two for each line across it. See `BENDS` in the shader.
const VERTICES: u32 = 14;

/// On every view that shows marks (in the render world).
#[derive(Component)]
struct MarkedView;

/// What this frame brought.
#[derive(Resource, Default)]
struct Incoming {
    changed: Vec<(u32, GpuMark)>,
    now: f32,
    made: u64,
}

#[derive(Resource)]
struct MarkBuffers {
    marks: Buffer,
    clock: UniformBuffer<Vec4>,
    count: u32,
    pipeline: CachedRenderPipelineId,
    layout: BindGroupLayoutDescriptor,
}

fn mark_views(mut commands: Commands, cameras: Extract<Query<RenderEntity, With<GameCamera>>>) {
    for camera in &cameras {
        commands.entity(camera).insert(MarkedView);
    }
}

fn take(mut main: ResMut<MainWorld>, mut incoming: ResMut<Incoming>) {
    if let Some(mut marks) = main.get_resource_mut::<Marks>() {
        incoming.changed.append(&mut marks.changed);
        incoming.now = (marks.now % CLOCK_WRAP) as f32;
        incoming.made = marks.made;
    }
}

fn init(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "marks",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<Vec4>(false),
                storage_buffer_read_only_sized(false, None),
                texture_depth_2d(),
            ),
        ),
    );
    let shader = load_embedded_asset!(assets.as_ref(), "marks.wesl");
    let keep = BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    let multiply = BlendComponent {
        src_factor: BlendFactor::Dst,
        dst_factor: BlendFactor::Zero,
        operation: BlendOperation::Add,
    };
    let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("marks".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            ..default()
        },
        fragment: Some(FragmentState {
            shader,
            targets: vec![Some(ColorTargetState {
                format: HDR,
                blend: Some(BlendState {
                    color: multiply,
                    alpha: keep,
                }),
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..default()
        },
        ..default()
    });
    commands.insert_resource(MarkBuffers {
        marks: device.create_buffer(&BufferDescriptor {
            label: Some("marks"),
            size: (MAX_MARKS * size_of::<GpuMark>()) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
        clock: UniformBuffer::from(Vec4::ZERO),
        count: 0,
        pipeline,
        layout,
    });
}

fn upload(
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut incoming: ResMut<Incoming>,
    buffers: Option<ResMut<MarkBuffers>>,
) {
    let Some(mut buffers) = buffers else { return };
    buffers.count = incoming.made.min(MAX_MARKS as u64) as u32;
    buffers.clock.set(Vec4::new(incoming.now, 0.0, 0.0, 0.0));
    buffers.clock.write_buffer(&device, &queue);
    // Stable: of two versions of the same mark the later one is written last.
    incoming.changed.sort_by_key(|(slot, _)| *slot);
    incoming.changed.dedup_by(|later, earlier| {
        let same = later.0 == earlier.0;
        if same {
            earlier.1 = later.1;
        }
        same
    });
    // New marks are neighbours, so a few writes are enough.
    for run in incoming.changed.chunk_by(|a, b| a.0 + 1 == b.0) {
        let marks: Vec<GpuMark> = run.iter().map(|(_, mark)| *mark).collect();
        queue.write_buffer(
            &buffers.marks,
            run[0].0 as u64 * size_of::<GpuMark>() as u64,
            bytemuck::cast_slice(&marks),
        );
    }
    incoming.changed.clear();
}

fn draw(
    view: ViewQuery<
        (
            &ExtractedCamera,
            &ViewTarget,
            Option<&MainPassResolutionOverride>,
            &ViewUniformOffset,
            &ViewPrepassTextures,
        ),
        With<MarkedView>,
    >,
    buffers: Option<Res<MarkBuffers>>,
    cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (camera, target, resolution, view_offset, prepass) = view.into_inner();
    let Some(buffers) = buffers else { return };
    if buffers.count == 0 || target.main_texture_format() != HDR {
        return;
    }
    let (Some(pipeline), Some(view_binding), Some(clock), Some(solid)) = (
        cache.get_render_pipeline(buffers.pipeline),
        view_uniforms.uniforms.binding(),
        buffers.clock.binding(),
        prepass.depth_only_view(),
    ) else {
        return;
    };
    let bind_group = device.create_bind_group(
        "marks",
        &cache.get_bind_group_layout(&buffers.layout),
        &BindGroupEntries::sequential((
            view_binding,
            clock,
            buffers.marks.as_entire_binding(),
            solid,
        )),
    );

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("marks"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "marks");
    if let Some(viewport) =
        Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution)
    {
        pass.set_camera_viewport(&viewport);
    }
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[view_offset.offset]);
    pass.draw(0..VERTICES, 0..buffers.count);
    span.end(&mut pass);
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "marks.wesl");
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .init_resource::<Incoming>()
        .add_systems(RenderStartup, init)
        .add_systems(ExtractSchedule, (mark_views, take))
        .add_systems(Render, upload.in_set(RenderSystems::PrepareResources))
        .configure_sets(
            Core3d,
            MarkSystems
                .in_set(Core3dSystems::MainPass)
                .after(main_opaque_pass_3d)
                .after(DenoiseSystems)
                .before(main_transparent_pass_3d),
        )
        .add_systems(Core3d, draw.in_set(MarkSystems));
}
