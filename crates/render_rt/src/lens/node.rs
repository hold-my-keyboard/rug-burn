//! The passes of the lens, in order.

use super::kernel::{Kernel, KernelSource};
use super::uniform::{ExtractedLens, LensUniform};
use super::view::LensView;
use bevy::asset::{AssetServer, load_embedded_asset};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_sized, texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, ComputePassDescriptor,
    FilterMode, PipelineCache, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
    StorageTextureAccess, TextureFormat, TextureSampleType,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};

/// Every kernel of the lens.
#[derive(Resource)]
pub(crate) struct LensKernels {
    shared: BindGroupLayoutDescriptor,
    linear: Sampler,
    point: Sampler,
    motion_tiles: Kernel,
    motion_spread: Kernel,
    motion_blur: Kernel,
    prefilter: Kernel,
    mips: Kernel,
    tiles: Kernel,
    spread: Kernel,
    gather: Kernel,
    collect: Kernel,
    resolve: Kernel,
    measure_areas: Kernel,
    bloom_first: Kernel,
    bloom_down: Kernel,
    bloom_up: Kernel,
    composite: Kernel,
    /// The composite with the effects of [`ScreenFx`](super::ScreenFx) compiled in.
    composite_fx: Kernel,
}

pub(crate) fn init_kernels(
    mut commands: Commands,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
) {
    let compute = ShaderStages::COMPUTE;
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let write = |format| texture_storage_2d(format, StorageTextureAccess::WriteOnly);
    let hdr = TextureFormat::Rgba16Float;

    let shared = BindGroupLayoutDescriptor::new(
        "lens_shared",
        &BindGroupLayoutEntries::sequential(
            compute,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<LensUniform>(false),
                sampler(SamplerBindingType::Filtering),
                sampler(SamplerBindingType::NonFiltering),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let groups = [shared.clone()];
    let one_in_one_out = BindGroupLayoutEntries::sequential(compute, (picture(), write(hdr)));
    let kernel = |label, shader, entry, workgroup, own: &[_]| {
        Kernel::new(
            &cache,
            KernelSource {
                label,
                shader,
                entry,
                shared: &groups,
                own,
                defs: vec![],
                workgroup,
            },
        )
    };
    let tiles = load_embedded_asset!(assets.as_ref(), "shaders/tiles.wesl");
    let tile_layout =
        BindGroupLayoutEntries::sequential(compute, (picture(), write(TextureFormat::Rg16Float)));
    let exposure = load_embedded_asset!(assets.as_ref(), "shaders/exposure.wesl");
    let meter_input = BindGroupLayoutEntries::single(compute, picture());
    let composite = |label, defs| {
        Kernel::new(
            &cache,
            KernelSource {
                label,
                shader: load_embedded_asset!(assets.as_ref(), "shaders/composite.wesl"),
                entry: "composite",
                shared: &groups,
                own: &BindGroupLayoutEntries::sequential(
                    compute,
                    (
                        picture(),
                        texture_depth_2d(),
                        picture(),
                        picture(),
                        picture(),
                        picture(),
                        picture(),
                        picture(),
                        write(TextureFormat::R16Float),
                        write(hdr),
                        picture(),
                        picture(),
                    ),
                ),
                defs,
                workgroup: 8,
            },
        )
    };

    let motion = load_embedded_asset!(assets.as_ref(), "shaders/motion.wesl");

    let kernels = LensKernels {
        motion_tiles: kernel(
            "lens_motion_tiles",
            motion.clone(),
            "tiles",
            8,
            &tile_layout,
        ),
        motion_spread: kernel(
            "lens_motion_spread",
            motion.clone(),
            "spread",
            8,
            &tile_layout,
        ),
        motion_blur: kernel(
            "lens_motion_blur",
            motion,
            "blur",
            8,
            &BindGroupLayoutEntries::sequential(
                compute,
                (
                    picture(),
                    picture(),
                    texture_depth_2d(),
                    picture(),
                    write(hdr),
                ),
            ),
        ),
        prefilter: kernel(
            "lens_prefilter",
            load_embedded_asset!(assets.as_ref(), "shaders/prefilter.wesl"),
            "prefilter",
            8,
            &BindGroupLayoutEntries::sequential(
                compute,
                (picture(), texture_depth_2d(), write(hdr)),
            ),
        ),
        mips: kernel(
            "lens_mips",
            load_embedded_asset!(assets.as_ref(), "shaders/mips.wesl"),
            "downsample",
            8,
            &one_in_one_out,
        ),
        tiles: kernel("lens_tiles", tiles.clone(), "tiles", 16, &tile_layout),
        spread: kernel("lens_spread", tiles, "spread", 8, &tile_layout),
        gather: kernel(
            "lens_gather",
            load_embedded_asset!(assets.as_ref(), "shaders/gather.wesl"),
            "gather",
            8,
            &BindGroupLayoutEntries::sequential(
                compute,
                (picture(), picture(), write(hdr), write(hdr)),
            ),
        ),
        collect: kernel("lens_meter", exposure.clone(), "collect", 16, &meter_input),
        resolve: kernel("lens_exposure", exposure, "resolve", 1, &meter_input),
        measure_areas: kernel(
            "lens_areas",
            load_embedded_asset!(assets.as_ref(), "shaders/areas.wesl"),
            "measure",
            8,
            &one_in_one_out,
        ),
        bloom_first: kernel(
            "lens_bloom_first",
            load_embedded_asset!(assets.as_ref(), "shaders/bloom_first.wesl"),
            "first",
            8,
            &BindGroupLayoutEntries::sequential(
                compute,
                (picture(), picture(), picture(), picture(), write(hdr)),
            ),
        ),
        bloom_down: kernel(
            "lens_bloom_down",
            load_embedded_asset!(assets.as_ref(), "shaders/bloom_down.wesl"),
            "down",
            8,
            &one_in_one_out,
        ),
        bloom_up: kernel(
            "lens_bloom_up",
            load_embedded_asset!(assets.as_ref(), "shaders/bloom_up.wesl"),
            "up",
            8,
            &BindGroupLayoutEntries::sequential(
                compute,
                (
                    picture(),
                    texture_storage_2d(hdr, StorageTextureAccess::ReadWrite),
                ),
            ),
        ),
        composite: composite("lens_composite", vec![]),
        composite_fx: composite("lens_composite_fx", vec!["SCREEN_FX".into()]),
        shared,
        linear: device.create_sampler(&SamplerDescriptor {
            label: Some("lens_linear"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: bevy::render::render_resource::MipmapFilterMode::Linear,
            ..default()
        }),
        point: device.create_sampler(&SamplerDescriptor {
            label: Some("lens_point"),
            ..default()
        }),
    };
    commands.insert_resource(kernels);
}

/// Turns the finished 3D picture into a photograph of it.
pub(crate) fn lens(
    view: ViewQuery<(
        &ExtractedLens,
        &LensView,
        &ViewTarget,
        &ViewPrepassTextures,
        &ViewUniformOffset,
    )>,
    kernels: Option<Res<LensKernels>>,
    cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    mut ctx: RenderContext,
) {
    let (lens, view, target, prepass, view_offset) = view.into_inner();
    let Some(kernels) = kernels else {
        return;
    };
    let composite = if lens.has_effects() {
        &kernels.composite_fx
    } else {
        &kernels.composite
    };
    let (Some(view_uniforms), Some(uniform), Some(depth), Some(motion)) = (
        view_uniforms.uniforms.binding(),
        view.uniform.binding(),
        prepass.depth_only_view(),
        prepass.motion_vectors_view(),
    ) else {
        return;
    };
    // Without the last step there would be no picture: show the plain one until it is compiled.
    if composite.compiled(&cache).is_none() {
        return;
    }

    let device = ctx.render_device().clone();
    let textures = &view.textures;
    let half = &textures.half;
    let shared = device.create_bind_group(
        "lens_shared",
        &cache.get_bind_group_layout(&kernels.shared),
        &BindGroupEntries::sequential((
            view_uniforms,
            uniform,
            &kernels.linear,
            &kernels.point,
            view.exposure.as_entire_binding(),
            view.histogram.as_entire_binding(),
        )),
    );
    let post = target.post_process_write();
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
                compute.set_bind_group(0, &shared, &[view_offset.offset]);
                let $pass = &mut compute;
                $body
            }
            span.end(encoder);
        }};
    }

    // Without a compiled pipeline the picture would stay black.
    let moved = view
        .motion
        .as_ref()
        .filter(|_| kernels.motion_blur.compiled(&cache).is_some());
    if let Some(moved) = moved {
        pass!("lens/motion_blur", |pass| {
            let group = bind(
                &kernels.motion_tiles,
                &BindGroupEntries::sequential((motion, &moved.tiles)),
            );
            kernels
                .motion_tiles
                .run(pass, &cache, &group, moved.tile_count);
            let group = bind(
                &kernels.motion_spread,
                &BindGroupEntries::sequential((&moved.tiles, &moved.spread)),
            );
            kernels
                .motion_spread
                .run(pass, &cache, &group, moved.tile_count);
            let group = bind(
                &kernels.motion_blur,
                &BindGroupEntries::sequential((
                    post.source,
                    motion,
                    depth,
                    &moved.spread,
                    &moved.picture,
                )),
            );
            kernels
                .motion_blur
                .run(pass, &cache, &group, textures.output);
        });
    }
    let source = moved.map_or(post.source, |moved| &moved.picture);

    pass!("lens/prepare", |pass| {
        let group = bind(
            &kernels.prefilter,
            &BindGroupEntries::sequential((source, depth, &half.each[0])),
        );
        kernels.prefilter.run(pass, &cache, &group, half.sizes[0]);
        let group = bind(&kernels.collect, &BindGroupEntries::single(&half.each[0]));
        kernels
            .collect
            .run(pass, &cache, &group, half.sizes[0] / 3 + 1);
        kernels.resolve.run(pass, &cache, &group, UVec2::ONE);
        let group = bind(
            &kernels.measure_areas,
            &BindGroupEntries::sequential((&half.each[0], &textures.areas)),
        );
        kernels
            .measure_areas
            .run(pass, &cache, &group, textures.area_count);
    });

    if lens.blur {
        pass!("lens/blur", |pass| {
            for level in 1..half.each.len() {
                let group = bind(
                    &kernels.mips,
                    &BindGroupEntries::sequential((&half.each[level - 1], &half.each[level])),
                );
                kernels.mips.run(pass, &cache, &group, half.sizes[level]);
            }
            let group = bind(
                &kernels.tiles,
                &BindGroupEntries::sequential((&half.each[0], &textures.tiles)),
            );
            kernels.tiles.run(pass, &cache, &group, half.sizes[0]);
            let group = bind(
                &kernels.spread,
                &BindGroupEntries::sequential((&textures.tiles, &textures.tiles_spread)),
            );
            kernels
                .spread
                .run(pass, &cache, &group, textures.tile_count);
            let group = bind(
                &kernels.gather,
                &BindGroupEntries::sequential((
                    &half.all,
                    &textures.tiles_spread,
                    &textures.far,
                    &textures.near,
                )),
            );
            kernels.gather.run(pass, &cache, &group, half.sizes[0]);
        });
    }

    let bloom = &textures.bloom;
    if lens.bloom {
        pass!("lens/bloom", |pass| {
            let group = bind(
                &kernels.bloom_first,
                &BindGroupEntries::sequential((
                    &half.each[0],
                    &textures.far,
                    &textures.near,
                    &textures.areas,
                    &bloom.each[0],
                )),
            );
            kernels
                .bloom_first
                .run(pass, &cache, &group, bloom.sizes[0]);
            for level in 1..bloom.each.len() {
                let group = bind(
                    &kernels.bloom_down,
                    &BindGroupEntries::sequential((&bloom.each[level - 1], &bloom.each[level])),
                );
                kernels
                    .bloom_down
                    .run(pass, &cache, &group, bloom.sizes[level]);
            }
            for level in (1..bloom.each.len()).rev() {
                let group = bind(
                    &kernels.bloom_up,
                    &BindGroupEntries::sequential((&bloom.each[level], &bloom.each[level - 1])),
                );
                kernels
                    .bloom_up
                    .run(pass, &cache, &group, bloom.sizes[level - 1]);
            }
        });
    }

    pass!("lens/finish", |pass| {
        let now = (view.frame % 2) as usize;
        let group = bind(
            composite,
            &BindGroupEntries::sequential((
                source,
                depth,
                motion,
                &half.each[0],
                &textures.far,
                &textures.near,
                &bloom.each[0],
                &textures.blend[1 - now],
                &textures.blend[now],
                post.destination,
                &textures.motes,
                &textures.areas,
            )),
        );
        composite.run(pass, &cache, &group, textures.output);
    });
}
