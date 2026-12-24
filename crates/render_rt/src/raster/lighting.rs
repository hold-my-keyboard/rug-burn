//! The pass that lights the G-buffer when no full ray tracer does (`room_lighting.wesl`). It
//! replaces Bevy's deferred lighting, which knows nothing of our kinds of surfaces and would light
//! every corner of the room the same.

use super::bake::RoomLight;
use super::bake::gather::Windows;
use super::bake::probes::MAX_PROBES;
use super::bake::trace::BakeWindow;
use crate::camera::LightingMode;
use crate::raster::half::HalfLight;
use crate::settings::{RenderSettings, RtMode};
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::core_3d::main_opaque_pass_3d;
use bevy::core_pipeline::deferred::DEFERRED_LIGHTING_PASS_ID_DEPTH_FORMAT;
use bevy::core_pipeline::deferred::copy_lighting_id::DeferredLightingIdDepthTexture;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::diagnostic::FrameCount;
use bevy::image::ToExtents;
use bevy::light::GlobalAmbientLight;
use bevy::pbr::deferred::SkipDeferredLighting;
use bevy::pbr::{
    MeshPipeline, MeshPipelineKey, MeshPipelineSystems, MeshViewBindGroup, ViewKeyCache,
};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_3d, texture_cube_array, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::{FallbackImage, GpuImage};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::{ShaderDefVal, load_shader_library};

/// How many windows the sun can come through. The same as in `room.wesl`.
const MAX_WINDOWS: usize = 4;

/// `struct Window` in `room.wesl`.
#[derive(ShaderType, Clone, Copy, Default)]
struct WindowUniform {
    center: Vec3,
    inward: Vec3,
    /// Along the edges, one over the half length long.
    across: Vec3,
    up: Vec3,
}

impl From<&BakeWindow> for WindowUniform {
    fn from(w: &BakeWindow) -> Self {
        Self {
            center: w.center,
            inward: w.inward,
            across: w.half_u / w.half_u.length_squared().max(1e-6),
            up: w.half_v / w.half_v.length_squared().max(1e-6),
        }
    }
}

/// `struct Room` in `room.wesl`.
#[derive(ShaderType, Clone, Copy, Default)]
pub struct RoomUniform {
    min: Vec3,
    ready: f32,
    cell: Vec3,
    probe_count: u32,
    size: Vec3,
    history: f32,
    internal: Vec2,
    previous_internal: Vec2,
    frame: u32,
    reflections_on_screen: u32,
    contact_shadows: f32,
    ambient: f32,
    places: [Vec4; MAX_PROBES],
    windows: [WindowUniform; MAX_WINDOWS],
    window_count: u32,
    rays: u32,
}

/// What the lighting needs from the main world besides the baked light.
#[derive(Resource, Clone, Debug, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct RoomOptions {
    reflections_on_screen: bool,
    contact_shadows: bool,
    /// Look for light and shade between things on the screen.
    pub near_light: bool,
    /// Take the noise out of light worked out at half resolution.
    pub denoise: bool,
    /// Hybrid mode: how many pixels of every block of four send out rays.
    rays: u32,
    /// Even light everywhere, in nits, until the bake is done.
    ambient: f32,
    windows: Vec<BakeWindow>,
}

/// From this many pixels on every second block of four does without the most expensive rays. A picture
/// of 3840x2160 then still has more of them than one of 2560x1440.
const MANY_PIXELS: u32 = 8_000_000;

impl RoomOptions {
    /// What the shader makes of `rays` in a picture of this size.
    fn rays_in(&self, internal: UVec2) -> u32 {
        if self.rays <= 1 && internal.element_product() >= MANY_PIXELS {
            0
        } else {
            self.rays.max(1)
        }
    }
}

/// The lit picture of the last frame, for reflections and for light that bounces between things
/// on the screen. Rays find both without it.
#[derive(Component)]
pub struct PreviousPicture {
    texture: Texture,
    pub view: TextureView,
    size: UVec2,
    /// Whether anybody looks at the picture. If not, the texture is a single pixel, and black.
    kept: bool,
    /// Part of the texture the last frame filled.
    filled: Option<UVec2>,
}

/// The uniform and the bindings every pass of the room shares.
#[derive(Component)]
pub struct RoomView {
    pub uniform: UniformBuffer<RoomUniform>,
    pub internal: UVec2,
}

#[derive(Component)]
struct RoomLightingPipelineId(CachedRenderPipelineId);

/// Stand-ins and samplers.
#[derive(Resource)]
pub struct RoomPipeline {
    mesh_pipeline: MeshPipeline,
    layout: BindGroupLayoutDescriptor,
    traced_layout: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    pub smooth: Sampler,
    /// Used for the grid of distances until the bake is done.
    no_reach: TextureView,
    /// Used when nothing looks for light near a pixel: no light, and nothing in the way.
    nothing_near: TextureView,
    vertex: VertexState,
}

const FRAGMENT: ShaderStages = ShaderStages::FRAGMENT;

/// Bindings 0 to 4 of `room.wesl`.
pub fn room_entries() -> [BindGroupLayoutEntryBuilder; 5] {
    [
        uniform_buffer::<RoomUniform>(false),
        texture_3d(TextureSampleType::Float { filterable: true }),
        texture_3d(TextureSampleType::Uint),
        texture_cube_array(TextureSampleType::Float { filterable: true }),
        sampler(SamplerBindingType::Filtering),
    ]
}

fn start(
    mut commands: Commands,
    mesh_pipeline: Res<MeshPipeline>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    assets: Res<AssetServer>,
) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let [a, b, c, d, e] = room_entries();
    let layout = BindGroupLayoutDescriptor::new(
        "room_lighting_layout",
        &BindGroupLayoutEntries::sequential(
            FRAGMENT,
            (a, b, c, d, e, picture(), picture(), picture()),
        ),
    );
    let [a, b, c, d, e] = room_entries();
    let traced_layout = BindGroupLayoutDescriptor::new(
        "room_lighting_traced_layout",
        &BindGroupLayoutEntries::sequential(
            FRAGMENT,
            (
                a,
                b,
                c,
                d,
                e,
                picture(),
                picture(),
                picture(),
                picture(),
                picture(),
            ),
        ),
    );
    let shader = load_embedded_asset!(assets.as_ref(), "room_lighting.wesl");
    let no_reach = device
        .create_texture(&TextureDescriptor {
            label: Some("room_no_reach"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D3,
            format: TextureFormat::Rg32Uint,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&default());
    commands.insert_resource(RoomPipeline {
        mesh_pipeline: mesh_pipeline.clone(),
        layout,
        traced_layout,
        vertex: VertexState {
            shader: shader.clone(),
            entry_point: Some("vertex".into()),
            ..default()
        },
        shader,
        smooth: device.create_sampler(&SamplerDescriptor {
            label: Some("room_smooth"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..default()
        }),
        no_reach,
        nothing_near: device
            .create_texture_with_data(
                &queue,
                &TextureDescriptor {
                    label: Some("room_nothing_near"),
                    size: Extent3d::default(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                TextureDataOrder::LayerMajor,
                &[0, 0, 0, 255],
            )
            .create_view(&default()),
    });
}

impl SpecializedRenderPipeline for RoomPipeline {
    /// The key of the view, and whether shadows and reflections are traced.
    type Key = (MeshPipelineKey, bool);

    fn specialize(&self, (key, traced): Self::Key) -> RenderPipelineDescriptor {
        let mut defs: Vec<ShaderDefVal> = [
            "DEFERRED_PREPASS",
            "STANDARD_MATERIAL_CLEARCOAT",
            "IRRADIANCE_VOLUMES_ARE_USABLE",
            "BLUE_NOISE_TEXTURE",
        ]
        .map(Into::into)
        .to_vec();
        for (bit, name) in [
            (MeshPipelineKey::DEPTH_PREPASS, "DEPTH_PREPASS"),
            (MeshPipelineKey::NORMAL_PREPASS, "NORMAL_PREPASS"),
            (
                MeshPipelineKey::MOTION_VECTOR_PREPASS,
                "MOTION_VECTOR_PREPASS",
            ),
        ] {
            if key.contains(bit) {
                defs.push(name.into());
            }
        }
        // The upscaler averages many frames, so a few turning samples make a smooth shadow.
        defs.push("SHADOW_FILTER_METHOD_TEMPORAL".into());
        if self.mesh_pipeline.binding_arrays_are_usable {
            defs.push("MULTIPLE_LIGHT_PROBES_IN_ARRAY".into());
        }
        if self.mesh_pipeline.clustered_decals_are_usable {
            defs.push("CLUSTERED_DECALS_ARE_USABLE".into());
        }
        if traced {
            defs.push("TRACED_SHADOWS".into());
        }
        let view = self.mesh_pipeline.get_view_layout(key.into());
        RenderPipelineDescriptor {
            label: Some("room_lighting".into()),
            layout: vec![
                view.main_layout,
                view.binding_array_layout,
                if traced {
                    self.traced_layout.clone()
                } else {
                    self.layout.clone()
                },
            ],
            vertex: VertexState {
                shader_defs: defs.clone(),
                ..self.vertex.clone()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: defs,
                entry_point: Some("fragment".into()),
                constants: Vec::new(),
                targets: vec![Some(ColorTargetState {
                    format: key.target_format(),
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            // Only pixels a deferred material drew.
            depth_stencil: Some(DepthStencilState {
                format: DEFERRED_LIGHTING_PASS_ID_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::Equal),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            ..default()
        }
    }
}

/// Keeps Bevy from lighting what this pass lights. Solari takes the marker away from every camera
/// it does not light while the frame is copied over, so it is put back every frame.
fn take_over(mut commands: Commands, views: Query<(Entity, &LightingMode)>) {
    for (entity, mode) in &views {
        if mode.0.uses_room_lighting() {
            commands.entity(entity).insert(SkipDeferredLighting);
        } else {
            commands
                .entity(entity)
                .remove::<(PreviousPicture, RoomView, RoomLightingPipelineId)>();
        }
    }
}

fn prepare_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    keys: Res<ViewKeyCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<RoomPipeline>>,
    pipeline: Res<RoomPipeline>,
    views: Query<(Entity, &ExtractedView, &LightingMode), With<ExtractedCamera>>,
) {
    for (entity, view, mode) in &views {
        if !mode.0.uses_room_lighting() {
            continue;
        }
        let Some(key) = keys.get(&view.retained_view_entity) else {
            continue;
        };
        let id = pipelines.specialize(&cache, &pipeline, (*key, mode.0 == RtMode::Hybrid));
        commands.entity(entity).insert(RoomLightingPipelineId(id));
    }
}

/// Makes room for the previous picture and fills in the uniform.
pub fn prepare_views(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    frame: Res<FrameCount>,
    light: Option<Res<RoomLight>>,
    images: Res<RenderAssets<GpuImage>>,
    options: Res<RoomOptions>,
    mut views: Query<(
        Entity,
        &LightingMode,
        &ExtractedCamera,
        &ViewTarget,
        Option<&MainPassResolutionOverride>,
        Option<&mut PreviousPicture>,
    )>,
) {
    let light = light.filter(|l| baked_textures(l, &images).is_some());
    for (entity, mode, camera, target, smaller, previous) in &mut views {
        let (true, Some(output)) = (mode.0.uses_room_lighting(), camera.physical_target_size)
        else {
            continue;
        };
        let internal = smaller.map_or(output, |s| s.0);
        let kept = mode.0 != RtMode::Hybrid;
        let previous = previous.filter(|p| p.size == output && p.kept == kept);
        let before = previous.as_ref().and_then(|p| p.filled);
        match previous {
            Some(mut previous) => previous.filled = Some(internal),
            None => {
                let size = if kept { output } else { UVec2::ONE };
                let texture = device.create_texture(&TextureDescriptor {
                    label: Some("room_previous_picture"),
                    size: size.to_extents(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: target.main_texture_format(),
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                commands.entity(entity).insert(PreviousPicture {
                    view: texture.create_view(&default()),
                    texture,
                    size: output,
                    kept,
                    filled: Some(internal),
                });
            }
        }
        let mut uniform = RoomUniform {
            internal: internal.as_vec2(),
            previous_internal: before.unwrap_or(internal).as_vec2(),
            history: f32::from(before.is_some()),
            frame: frame.0 % 64,
            reflections_on_screen: options.reflections_on_screen.into(),
            contact_shadows: if options.contact_shadows { 0.85 } else { 0.0 },
            ambient: options.ambient,
            window_count: options.windows.len().min(MAX_WINDOWS) as u32,
            rays: options.rays_in(internal),
            ..default()
        };
        for (slot, window) in uniform.windows.iter_mut().zip(&options.windows) {
            *slot = window.into();
        }
        if let Some(light) = &light {
            uniform.min = light.min;
            uniform.cell = light.cell;
            uniform.size = light.size.as_vec3();
            uniform.ready = 1.0;
            uniform.probe_count = light.places.len().min(MAX_PROBES) as u32;
            for (slot, place) in uniform.places.iter_mut().zip(&light.places) {
                *slot = place.extend(0.0);
            }
        }
        let mut uniform = UniformBuffer::from(uniform);
        uniform.write_buffer(&device, &queue);
        commands
            .entity(entity)
            .insert(RoomView { uniform, internal });
    }
}

fn baked_textures<'a>(
    light: &RoomLight,
    images: &'a RenderAssets<GpuImage>,
) -> Option<RoomTextures<'a>> {
    Some(RoomTextures {
        light: &images.get(&light.light)?.texture_view,
        reach: &images.get(&light.reach)?.texture_view,
        probes: &images.get(&light.probes)?.texture_view,
    })
}

/// The baked textures, or stand-ins while there are none.
pub struct RoomTextures<'a> {
    pub light: &'a TextureView,
    pub reach: &'a TextureView,
    pub probes: &'a TextureView,
}

pub fn room_textures<'a>(
    light: Option<&RoomLight>,
    images: &'a RenderAssets<GpuImage>,
    fallback: &'a FallbackImage,
    pipeline: &'a RoomPipeline,
) -> RoomTextures<'a> {
    let baked = light.and_then(|l| baked_textures(l, images));
    baked.unwrap_or(RoomTextures {
        light: &fallback.d3.texture_view,
        reach: &pipeline.no_reach,
        probes: &fallback.cube_array.texture_view,
    })
}

type LitView = (
    &'static MeshViewBindGroup,
    &'static ViewTarget,
    &'static DeferredLightingIdDepthTexture,
    &'static RoomLightingPipelineId,
    &'static RoomView,
    &'static PreviousPicture,
    Option<&'static HalfLight>,
);

fn room_lighting(
    view: ViewQuery<LitView>,
    cache: Res<PipelineCache>,
    pipeline: Res<RoomPipeline>,
    light: Option<Res<RoomLight>>,
    images: Res<RenderAssets<GpuImage>>,
    fallback: Res<FallbackImage>,
    mut ctx: RenderContext,
) {
    let (bindings, target, id_depth, id, room, previous, light_near) = view.into_inner();
    let (Some(ready), Some(uniform)) = (cache.get_render_pipeline(id.0), room.uniform.binding())
    else {
        return;
    };
    let textures = room_textures(light.as_deref(), &images, &fallback, &pipeline);
    let nothing = &pipeline.nothing_near;
    let [guide, near] = light_near.map_or([nothing, nothing], HalfLight::near);
    let group = if let Some([reflections, shadows]) = light_near.and_then(HalfLight::traced) {
        ctx.render_device().create_bind_group(
            "room_lighting_traced",
            &cache.get_bind_group_layout(&pipeline.traced_layout),
            &BindGroupEntries::sequential((
                uniform,
                textures.light,
                textures.reach,
                textures.probes,
                &pipeline.smooth,
                &previous.view,
                guide,
                near,
                reflections,
                shadows,
            )),
        )
    } else {
        ctx.render_device().create_bind_group(
            "room_lighting",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((
                uniform,
                textures.light,
                textures.reach,
                textures.probes,
                &pipeline.smooth,
                &previous.view,
                guide,
                near,
            )),
        )
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("room_lighting"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: &id_depth.texture.default_view,
            depth_ops: Some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "room_lighting");
    pass.set_viewport(
        0.0,
        0.0,
        room.internal.x as f32,
        room.internal.y as f32,
        0.0,
        1.0,
    );
    pass.set_render_pipeline(ready);
    pass.set_bind_group(0, &bindings.main, &bindings.main_offsets);
    pass.set_bind_group(1, &bindings.binding_array, &[]);
    pass.set_bind_group(2, &group, &[]);
    pass.draw(0..3, 0..1);
    span.end(&mut pass);
    drop(pass);

    if previous.kept {
        ctx.command_encoder().copy_texture_to_texture(
            target.main_texture().as_image_copy(),
            previous.texture.as_image_copy(),
            room.internal.to_extents(),
        );
    }
}

fn read_options(
    settings: Res<RenderSettings>,
    ambient: Option<Res<GlobalAmbientLight>>,
    windows: Windows,
    mut options: ResMut<RoomOptions>,
) {
    options.windows = windows.all();
    options.denoise = settings.denoise;
    options.rays = (4.0 * settings.rt_resolution * settings.rt_resolution).round() as u32;
    options.reflections_on_screen = settings.ssr;
    options.contact_shadows = settings.contact_shadows;
    options.near_light = settings.ssao;
    options.ambient = ambient.map_or(0.0, |a| a.brightness * a.color.to_linear().luminance());
}

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "room.wesl");
    load_shader_library!(app, "past.wesl");
    load_shader_library!(app, "screen.wesl");
    load_shader_library!(app, "shading.wesl");
    load_shader_library!(app, "sun_shadow.wesl");
    load_shader_library!(app, "lamp_shadow.wesl");
    embedded_asset!(app, "room_lighting.wesl");
    app.init_resource::<RoomOptions>()
        .add_plugins((
            ExtractResourcePlugin::<RoomOptions>::default(),
            ExtractResourcePlugin::<RoomLight>::default(),
        ))
        .add_systems(PostUpdate, read_options);
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .init_resource::<SpecializedRenderPipelines<RoomPipeline>>()
        .add_systems(RenderStartup, start.after(MeshPipelineSystems))
        .add_systems(
            Render,
            (
                take_over
                    .after(RenderSystems::ExtractCommands)
                    .before(RenderSystems::Prepare),
                prepare_pipelines.in_set(RenderSystems::Prepare),
                prepare_views.in_set(RenderSystems::PrepareResources),
            ),
        )
        .add_systems(Core3d, room_lighting.in_set(RoomLightingSystems::Light))
        .configure_sets(
            Core3d,
            (
                RoomLightingSystems::Trace,
                RoomLightingSystems::Filter,
                RoomLightingSystems::Light,
            )
                .chain()
                .in_set(Core3dSystems::MainPass)
                .before(main_opaque_pass_3d),
        );
}

/// Where the room is lit in the raster and hybrid modes: after the G-buffer is complete, before
/// anything is drawn on top.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomLightingSystems {
    /// Rays and walks over the screen, at half resolution.
    Trace,
    /// Takes the noise out.
    Filter,
    /// Lights the G-buffer, with every pixel fetching its share of the above.
    Light,
}
