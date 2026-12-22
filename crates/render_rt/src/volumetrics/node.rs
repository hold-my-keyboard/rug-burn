//! The passes of the light in the air, in order.

use super::motes::ADDITIVE;
use super::scene::AirCamera;
use super::view::{AirUniform, AirView, SUN_MAP};
use crate::lens::kernel::{Kernel, KernelSource};
use bevy::asset::{AssetServer, load_embedded_asset};
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::pbr::{GpuLights, LightMeta, ViewLightsUniformOffset, ViewShadowBindings};
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_2d_array, texture_3d, texture_depth_2d, texture_storage_2d,
    texture_storage_3d, uniform_buffer,
};
use bevy::render::render_resource::{
    AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
    BlendComponent, BlendFactor, BlendOperation, BlendState, CachedRenderPipelineId,
    ColorTargetState, ColorWrites, ComputePassDescriptor, Extent3d, FilterMode, FragmentState,
    LoadOp, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
    StorageTextureAccess, StoreOp, TextureDescriptor, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use room_solari::scene::RaytracingSceneBindings;

/// Edge length of the cube with the dust pattern.
const PATTERN: u32 = 64;

/// Every pipeline of the volumetrics, and the dust pattern.
#[derive(Resource)]
pub(crate) struct AirKernels {
    empty: BindGroupLayoutDescriptor,
    shared: BindGroupLayoutDescriptor,
    clamp: Sampler,
    pub repeat: Sampler,
    pub pattern: TextureView,
    bake: Kernel,
    sun_shadow_maps: Kernel,
    march: Kernel,
    /// The same with rays, where the graphics card can trace them.
    rays: Option<RayKernels>,
    smooth: Kernel,
    add_layout: BindGroupLayoutDescriptor,
    add_all: CachedRenderPipelineId,
    add_over_smoke: CachedRenderPipelineId,
}

struct RayKernels {
    sun: Kernel,
    march: Kernel,
}

pub(crate) fn init_kernels(
    mut commands: Commands,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
    scene: Option<Res<RaytracingSceneBindings>>,
) {
    let compute = ShaderStages::COMPUTE;
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    // Read texel by texel; 32 bit textures cannot be smoothed.
    let texels = || texture_2d(TextureSampleType::Float { filterable: false });
    let write = |format| texture_storage_2d(format, StorageTextureAccess::WriteOnly);
    let hdr = TextureFormat::Rgba16Float;
    let map = TextureFormat::R32Float;

    let empty = BindGroupLayoutDescriptor::new("air_empty", &[]);
    let shared = BindGroupLayoutDescriptor::new(
        "air_shared",
        &BindGroupLayoutEntries::sequential(
            compute | ShaderStages::FRAGMENT,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<AirUniform>(false),
                sampler(SamplerBindingType::Filtering),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let kernel = |label, shader, entry, groups: &[_], own: &[_], defs, workgroup| {
        Kernel::new(
            &cache,
            KernelSource {
                label,
                shader,
                entry,
                shared: groups,
                own,
                defs,
                workgroup,
            },
        )
    };
    let march_layout = BindGroupLayoutEntries::sequential(
        compute,
        (
            texture_depth_2d(),
            texels(),
            texture_3d(TextureSampleType::Float { filterable: true }),
            write(hdr),
            write(TextureFormat::Rg16Float),
        ),
    );
    let march_shader = load_embedded_asset!(assets.as_ref(), "shaders/march.wesl");
    let rays = scene.map(|scene| {
        let scene = scene.bind_group_layout.clone();
        RayKernels {
            sun: kernel(
                "air_sun_rays",
                load_embedded_asset!(assets.as_ref(), "shaders/sun_rays.wesl"),
                "trace",
                std::slice::from_ref(&scene),
                &BindGroupLayoutEntries::sequential(
                    compute,
                    (uniform_buffer::<AirUniform>(false), write(map)),
                ),
                vec![],
                8,
            ),
            march: kernel(
                "air_march_rays",
                march_shader.clone(),
                "march",
                &[scene, shared.clone()],
                &march_layout,
                vec!["RAYS".into()],
                8,
            ),
        }
    });

    let add_layout = BindGroupLayoutDescriptor::new(
        "air_add",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (picture(), picture(), texture_depth_2d()),
        ),
    );
    let replace = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::Zero,
        operation: BlendOperation::Add,
    };
    let add = |label: &'static str, defs, src_factor| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![empty.clone(), shared.clone(), add_layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "shaders/add.wesl"),
                shader_defs: defs,
                entry_point: Some("add".into()),
                targets: vec![Some(ColorTargetState {
                    format: hdr,
                    blend: Some(BlendState {
                        color: BlendComponent {
                            src_factor,
                            ..ADDITIVE
                        },
                        alpha: replace,
                    }),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        })
    };

    let pattern = device.create_texture(&TextureDescriptor {
        label: Some("air_pattern"),
        size: Extent3d {
            width: PATTERN,
            height: PATTERN,
            depth_or_array_layers: PATTERN,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    });
    let smooth_sampler = |label, address: AddressMode| {
        device.create_sampler(&SamplerDescriptor {
            label: Some(label),
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        })
    };

    let kernels = AirKernels {
        clamp: smooth_sampler("air_clamp", AddressMode::ClampToEdge),
        repeat: smooth_sampler("air_repeat", AddressMode::Repeat),
        pattern: pattern.create_view(&default()),
        bake: kernel(
            "air_bake",
            load_embedded_asset!(assets.as_ref(), "shaders/noise.wesl"),
            "bake",
            std::slice::from_ref(&empty),
            &BindGroupLayoutEntries::single(
                compute,
                texture_storage_3d(TextureFormat::Rgba8Unorm, StorageTextureAccess::WriteOnly),
            ),
            vec![],
            4,
        ),
        sun_shadow_maps: kernel(
            "air_sun_shadow_maps",
            load_embedded_asset!(assets.as_ref(), "shaders/sun_shadow_maps.wesl"),
            "read",
            std::slice::from_ref(&empty),
            &BindGroupLayoutEntries::sequential(
                compute,
                (
                    uniform_buffer::<AirUniform>(false),
                    write(map),
                    uniform_buffer::<GpuLights>(true),
                    texture_2d_array(TextureSampleType::Depth),
                ),
            ),
            vec![],
            8,
        ),
        march: kernel(
            "air_march",
            march_shader,
            "march",
            &[empty.clone(), shared.clone()],
            &march_layout,
            vec![],
            8,
        ),
        rays,
        smooth: kernel(
            "air_smooth",
            load_embedded_asset!(assets.as_ref(), "shaders/filter.wesl"),
            "smooth_light",
            &[empty.clone(), shared.clone()],
            &BindGroupLayoutEntries::sequential(
                compute,
                (picture(), picture(), picture(), write(hdr)),
            ),
            vec![],
            8,
        ),
        add_all: add("air_add_all", vec![], BlendFactor::One),
        add_over_smoke: add(
            "air_add_over_smoke",
            vec!["OVER_SMOKE".into()],
            BlendFactor::DstAlpha,
        ),
        add_layout,
        shared,
        empty,
    };
    commands.insert_resource(kernels);
}

impl AirKernels {
    fn shared_group(
        &self,
        device: &RenderDevice,
        cache: &PipelineCache,
        uniforms: &ViewUniforms,
        view: &AirView,
    ) -> Option<BindGroup> {
        Some(device.create_bind_group(
            "air_shared",
            &cache.get_bind_group_layout(&self.shared),
            &BindGroupEntries::sequential((
                uniforms.uniforms.binding()?,
                view.uniform.binding()?,
                &self.clamp,
                &self.repeat,
            )),
        ))
    }
}

type AirInputs<'w> = (
    &'w AirView,
    &'w ViewTarget,
    &'w ViewPrepassTextures,
    &'w ViewUniformOffset,
    &'w AirCamera,
    Option<&'w ViewShadowBindings>,
    Option<&'w ViewLightsUniformOffset>,
);

/// Works out the light in the air and adds it to the opaque picture.
pub(crate) fn scatter(
    view: ViewQuery<AirInputs<'static>>,
    kernels: Option<Res<AirKernels>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ViewUniforms>,
    scene: Option<Res<RaytracingSceneBindings>>,
    lights: Res<LightMeta>,
    mut baked: Local<bool>,
    mut ctx: RenderContext,
) {
    let (air, target, prepass, offset, camera, shadows, lights_offset) = view.into_inner();
    let Some(kernels) = kernels.filter(|_| !air.empty) else {
        return;
    };
    let scene = scene.as_ref().and_then(|scene| scene.bind_group.as_ref());
    let rays = kernels.rays.as_ref().zip(scene).filter(|_| camera.traced);
    let march = rays.map_or(&kernels.march, |(rays, _)| &rays.march);
    let (Some(depth), Some(_), Some(_), Some(_)) = (
        prepass.depth_only_view(),
        march.compiled(&cache),
        kernels.smooth.compiled(&cache),
        kernels.bake.compiled(&cache),
    ) else {
        return;
    };

    let device = ctx.render_device().clone();
    let Some(shared) = kernels.shared_group(&device, &cache, &uniforms, air) else {
        return;
    };
    let nothing = device.create_bind_group(
        "air_empty",
        &cache.get_bind_group_layout(&kernels.empty),
        &[],
    );
    let textures = &air.textures;
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let bind = |kernel: &Kernel, entries: &[_]| kernel.bind(&device, &cache, entries);
    let encoder = ctx.command_encoder();

    macro_rules! pass {
        ($name:literal, |$pass:ident| $body:block) => {{
            let span = diagnostics.time_span(encoder, $name);
            {
                let mut compute = encoder.begin_compute_pass(&ComputePassDescriptor {
                    label: Some($name),
                    timestamp_writes: None,
                });
                let $pass = &mut compute;
                $body
            }
            span.end(encoder);
        }};
    }

    if !*baked {
        pass!("volumetrics/bake", |pass| {
            let group = bind(&kernels.bake, &BindGroupEntries::single(&kernels.pattern));
            pass.set_bind_group(0, &nothing, &[]);
            kernels.bake.run_cube(pass, &cache, &group, PATTERN);
        });
        *baked = true;
    }

    let map_size = UVec2::splat(SUN_MAP);
    if air.has_sun {
        pass!("volumetrics/sun", |pass| {
            if let (Some((rays, scene)), Some(uniform)) = (rays, air.uniform.binding()) {
                let group = bind(
                    &rays.sun,
                    &BindGroupEntries::sequential((uniform, &air.sun_map)),
                );
                pass.set_bind_group(0, scene, &[]);
                rays.sun.run(pass, &cache, &group, map_size);
            } else if let (Some(shadows), Some(at), Some(lights), Some(uniform)) = (
                shadows,
                lights_offset,
                lights.view_gpu_lights.binding(),
                air.uniform.binding(),
            ) {
                let group = bind(
                    &kernels.sun_shadow_maps,
                    &BindGroupEntries::sequential((
                        uniform,
                        &air.sun_map,
                        lights,
                        &shadows.directional_light_depth_texture_view,
                    )),
                );
                pass.set_bind_group(0, &nothing, &[]);
                kernels
                    .sun_shadow_maps
                    .run_at(pass, &cache, &group, &[at.offset], map_size);
            }
        });
    }

    pass!("volumetrics/march", |pass| {
        let group = bind(
            march,
            &BindGroupEntries::sequential((
                depth,
                &air.sun_map,
                &kernels.pattern,
                &textures.light,
                &textures.distance,
            )),
        );
        pass.set_bind_group(0, rays.map_or(&nothing, |(_, scene)| scene), &[]);
        pass.set_bind_group(1, &shared, &[offset.offset]);
        march.run(pass, &cache, &group, textures.small);
    });

    let now = (air.frame % 2) as usize;
    let before = air.carried.as_ref().unwrap_or(&textures.smooth[1 - now]);
    pass!("volumetrics/smooth", |pass| {
        let group = bind(
            &kernels.smooth,
            &BindGroupEntries::sequential((
                &textures.light,
                &textures.distance,
                before,
                &textures.smooth[now],
            )),
        );
        pass.set_bind_group(0, &nothing, &[]);
        pass.set_bind_group(1, &shared, &[offset.offset]);
        kernels.smooth.run(pass, &cache, &group, textures.small);
    });

    add(
        "volumetrics/add_all",
        kernels.add_all,
        (air, target, depth, offset.offset),
        &kernels,
        &cache,
        &shared,
        &mut ctx,
    );
}

/// Puts back what smoke and glass covered of the light in front of them.
pub(crate) fn add_over_smoke(
    view: ViewQuery<(
        &AirView,
        &ViewTarget,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    kernels: Option<Res<AirKernels>>,
    cache: Res<PipelineCache>,
    uniforms: Res<ViewUniforms>,
    mut ctx: RenderContext,
) {
    let (air, target, prepass, offset) = view.into_inner();
    let Some(kernels) = kernels.filter(|_| !air.empty) else {
        return;
    };
    let device = ctx.render_device().clone();
    let (Some(depth), Some(shared)) = (
        prepass.depth_only_view(),
        kernels.shared_group(&device, &cache, &uniforms, air),
    ) else {
        return;
    };
    add(
        "volumetrics/add_over_smoke",
        kernels.add_over_smoke,
        (air, target, depth, offset.offset),
        &kernels,
        &cache,
        &shared,
        &mut ctx,
    );
}

/// Draws the light over the internal part of the picture.
fn add(
    name: &'static str,
    pipeline: CachedRenderPipelineId,
    (air, target, depth, offset): (&AirView, &ViewTarget, &TextureView, u32),
    kernels: &AirKernels,
    cache: &PipelineCache,
    shared: &BindGroup,
    ctx: &mut RenderContext,
) {
    let Some(pipeline) = cache.get_render_pipeline(pipeline) else {
        return;
    };
    let device = ctx.render_device().clone();
    let textures = &air.textures;
    let layout = |layout| cache.get_bind_group_layout(layout);
    let nothing = device.create_bind_group("air_empty", &layout(&kernels.empty), &[]);
    let own = device.create_bind_group(
        name,
        &layout(&kernels.add_layout),
        &BindGroupEntries::sequential((
            &textures.smooth[(air.frame % 2) as usize],
            &textures.distance,
            depth,
        )),
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let encoder = ctx.command_encoder();
    let span = diagnostics.time_span(encoder, name);
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some(name),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target.main_texture_view(),
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..default()
        });
        let size = air.internal().as_vec2();
        pass.set_viewport(0.0, 0.0, size.x, size.y, 0.0, 1.0);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &nothing, &[]);
        pass.set_bind_group(1, shared, &[offset]);
        pass.set_bind_group(2, &own, &[]);
        pass.draw(0..3, 0..1);
    }
    span.end(encoder);
}
