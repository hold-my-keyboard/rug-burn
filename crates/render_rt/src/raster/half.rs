//! Light worked out at half resolution: its textures, the averaging over time and the blur
//! (`half.wesl`). Raster mode puts the light between things on the screen through it, hybrid mode
//! everything its rays find. The lighting pass brings it back up to full resolution itself:
//! three pictures of the full size in between took 0.7 ms and 400 MB at 7680x2160.

use super::lighting::{RoomLightingSystems, RoomOptions, RoomView, prepare_views};
use crate::camera::LightingMode;
use crate::settings::RtMode;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::Core3d;
use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_resource::binding_types::{
    texture_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

/// Format of everything in here.
pub const LIGHT_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Distance between the samples of the blur steps.
const BLURS: [i32; 2] = [1, 2];

/// `struct Step` in `half.wesl`.
#[derive(ShaderType, Clone, Copy, Default)]
struct Step {
    internal: Vec2,
    previous_internal: Vec2,
    stride: i32,
    history: f32,
    /// 0 shows the raw light, noise and all.
    clean: u32,
    white: f32,
    travelled: f32,
}

/// One picture with its history.
struct Signal {
    /// What the tracing pass writes. Later the second scratch texture of the blur.
    raw: TextureView,
    /// The average over time, of this frame and the last.
    settled: [TextureView; 2],
    scratch: TextureView,
}

/// Light at half resolution of one view.
#[derive(Component)]
pub struct HalfLight {
    /// Size the textures were made for, at full resolution.
    size: UVec2,
    guide_raw: TextureView,
    guide: [TextureView; 2],
    near: Signal,
    /// Reflections and shadows, in hybrid mode.
    traced: Option<[Signal; 2]>,
    /// How many blocks have just been uncovered: `hybrid/trace.wesl` counts them.
    fresh: [Buffer; 2],
    /// Which of the pairs this frame writes.
    current: usize,
    /// Internal resolution of the last frame and where the camera was, if there was one.
    before: Option<(UVec2, Vec3)>,
    internal: UVec2,
    steps: Vec<UniformBuffer<Step>>,
}

/// `size` divided by `by`, rounded up: how many tiles of that size cover the picture.
pub fn groups(size: UVec2, by: u32) -> UVec2 {
    UVec2::new(size.x.div_ceil(by), size.y.div_ceil(by))
}

fn texture(device: &RenderDevice, label: &'static str, size: UVec2) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: size.to_extents(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: LIGHT_FORMAT,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        })
        .create_view(&default())
}

impl Signal {
    fn new(device: &RenderDevice, size: UVec2) -> Self {
        let half = groups(size, 2);
        Self {
            raw: texture(device, "half_light_raw", half),
            settled: [
                texture(device, "half_light_history", half),
                texture(device, "half_light_history", half),
            ],
            scratch: texture(device, "half_light_scratch", half),
        }
    }
}

impl HalfLight {
    fn new(device: &RenderDevice, size: UVec2, traced: bool) -> Self {
        let half = groups(size, 2);
        Self {
            size,
            guide_raw: texture(device, "half_light_guide", half),
            guide: [
                texture(device, "half_light_guide_history", half),
                texture(device, "half_light_guide_history", half),
            ],
            near: Signal::new(device, size),
            traced: traced.then(|| [Signal::new(device, size), Signal::new(device, size)]),
            fresh: [(); 2].map(|()| {
                device.create_buffer(&BufferDescriptor {
                    label: Some("half_light_fresh"),
                    size: 4,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }),
            current: 0,
            before: None,
            internal: size,
            steps: Vec::new(),
        }
    }

    /// Where a tracing pass writes distance and normal, and the light from near by.
    pub fn trace_targets(&self) -> [&TextureView; 2] {
        [&self.guide_raw, &self.near.raw]
    }

    /// Distance and normal of everything in the last frame, and for how long it has been in the picture.
    pub fn guide_before(&self) -> &TextureView {
        &self.guide[1 - self.current]
    }

    /// Where the hybrid mode counts blocks that have just been uncovered, and how many there were before.
    pub fn fresh(&self) -> [&Buffer; 2] {
        [&self.fresh[self.current], &self.fresh[1 - self.current]]
    }

    /// Where the hybrid mode writes reflections and shadows.
    pub fn traced_targets(&self) -> Option<[&TextureView; 2]> {
        self.traced.as_ref().map(|t| [&t[0].raw, &t[1].raw])
    }

    /// Distance and normal of every block, and light and shade from things near it, without noise.
    pub fn near(&self) -> [&TextureView; 2] {
        [&self.guide[self.current], &self.near.raw]
    }

    /// Reflections and shadows without noise, if they were traced.
    pub fn traced(&self) -> Option<[&TextureView; 2]> {
        self.traced.as_ref().map(|t| [&t[0].raw, &t[1].raw])
    }
}

/// Keeps the textures of every view in step with its size and mode.
pub(super) fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    options: Res<RoomOptions>,
    mut views: Query<(
        Entity,
        &LightingMode,
        &ExtractedCamera,
        &ExtractedView,
        Option<&RoomView>,
        Option<&mut HalfLight>,
    )>,
) {
    for (entity, mode, camera, view, room, light) in &mut views {
        let traced = mode.0 == RtMode::Hybrid;
        let wanted = traced || (mode.0 == RtMode::Off && options.near_light);
        let (true, Some(size), Some(room)) = (wanted, camera.physical_target_size, room) else {
            if light.is_some() {
                commands.entity(entity).remove::<HalfLight>();
            }
            continue;
        };
        let update = |light: &mut HalfLight| {
            light.current = 1 - light.current;
            let eye = view.world_from_view.translation();
            let before = light.before.replace((room.internal, eye));
            light.internal = room.internal;
            let (internal_before, eye_before) = before.unwrap_or((room.internal, eye));
            let step = Step {
                internal: room.internal.as_vec2(),
                previous_internal: internal_before.as_vec2(),
                stride: 1,
                history: f32::from(before.is_some() && options.denoise),
                clean: options.denoise.into(),
                white: 1.0 / camera.exposure.max(1.0e-9),
                travelled: eye.distance(eye_before),
            };
            light.steps = BLURS
                .iter()
                .map(|&stride| {
                    let mut buffer = UniformBuffer::from(Step { stride, ..step });
                    buffer.write_buffer(&device, &queue);
                    buffer
                })
                .collect();
        };
        match light {
            Some(mut light) if light.size == size && light.traced.is_some() == traced => {
                update(&mut light);
            }
            _ => {
                let mut light = HalfLight::new(&device, size, traced);
                update(&mut light);
                commands.entity(entity).insert(light);
            }
        }
    }
}

/// The two steps of `half.wesl`, for one signal and for three.
#[derive(Resource)]
struct HalfPipelines {
    layouts: [BindGroupLayoutDescriptor; 2],
    /// `[one signal, three signals][settle, blur]`.
    pipelines: [[CachedComputePipelineId; 2]; 2],
    /// Stands in for a texture a step does not write.
    unused: TextureView,
}

fn start(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
) {
    let read = || texture_2d(TextureSampleType::Float { filterable: false });
    let write = || texture_storage_2d(LIGHT_FORMAT, StorageTextureAccess::WriteOnly);
    let compute = ShaderStages::COMPUTE;
    let shared = (
        uniform_buffer::<Step>(false),
        read(),
        read(),
        write(),
        read(),
    );
    let (a, b, c, d, e) = shared;
    let one = BindGroupLayoutDescriptor::new(
        "half_light_layout",
        &BindGroupLayoutEntries::sequential(compute, (a, b, c, d, e, read(), read(), write())),
    );
    let three = BindGroupLayoutDescriptor::new(
        "half_light_traced_layout",
        &BindGroupLayoutEntries::sequential(
            compute,
            (
                a,
                b,
                c,
                d,
                e,
                read(),
                read(),
                write(),
                read(),
                read(),
                write(),
                read(),
                read(),
                write(),
            ),
        ),
    );
    let shader = load_embedded_asset!(assets.as_ref(), "half.wesl");
    let layouts = [one, three];
    let pipelines = [false, true].map(|traced| {
        ["settle", "blur"].map(|entry| {
            cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some(format!("half_light_{entry}").into()),
                layout: vec![layouts[usize::from(traced)].clone()],
                shader: shader.clone(),
                shader_defs: if traced {
                    vec!["TRACED".into()]
                } else {
                    vec![]
                },
                entry_point: Some(entry.into()),
                ..default()
            })
        })
    });
    commands.insert_resource(HalfPipelines {
        layouts,
        pipelines,
        unused: texture(&device, "half_light_unused", UVec2::ONE),
    });
}

/// Runs after the tracing pass and leaves light without noise.
fn half_light(
    view: ViewQuery<(&HalfLight, &ViewPrepassTextures)>,
    pipelines: Res<HalfPipelines>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (light, prepass) = view.into_inner();
    let variant = usize::from(light.traced.is_some());
    let [Some(settle), Some(blur)] =
        pipelines.pipelines[variant].map(|id| cache.get_compute_pipeline(id))
    else {
        return;
    };
    let Some(motion) = prepass.motion_vectors_view() else {
        return;
    };
    let layout = cache.get_bind_group_layout(&pipelines.layouts[variant]);
    let device = ctx.render_device().clone();
    let now = light.current;

    // One group of bindings per step: which of its textures every signal reads and writes.
    type Pick = for<'a> fn(&'a Signal, usize) -> [&'a TextureView; 3];
    let group = |step: &UniformBuffer<Step>, guides: [&TextureView; 3], pick: Pick| {
        let step = step.binding()?;
        let [near_in, near_before, near_out] = pick(&light.near, now);
        let shared = (
            step,
            guides[0],
            guides[1],
            guides[2],
            motion,
            near_in,
            near_before,
            near_out,
        );
        Some(match &light.traced {
            None => device.create_bind_group(
                "half_light",
                &layout,
                &BindGroupEntries::sequential(shared),
            ),
            Some([mirror, shadow]) => {
                let [mirror_in, mirror_before, mirror_out] = pick(mirror, now);
                let [shadow_in, shadow_before, shadow_out] = pick(shadow, now);
                let (a, b, c, d, e, f, g, h) = shared;
                device.create_bind_group(
                    "half_light_traced",
                    &layout,
                    &BindGroupEntries::sequential((
                        a,
                        b,
                        c,
                        d,
                        e,
                        f,
                        g,
                        h,
                        mirror_in,
                        mirror_before,
                        mirror_out,
                        shadow_in,
                        shadow_before,
                        shadow_out,
                    )),
                )
            }
        })
    };
    let guide = &light.guide[now];
    let unused = &pipelines.unused;
    let settled = group(
        &light.steps[0],
        [&light.guide_raw, &light.guide[1 - now], guide],
        |s, now| [&s.raw, &s.settled[1 - now], &s.settled[now]],
    );
    let blurred_once = group(&light.steps[0], [guide, guide, unused], |s, now| {
        [&s.settled[now], &s.settled[now], &s.scratch]
    });
    let blurred_twice = group(&light.steps[1], [guide, guide, unused], |s, _| {
        [&s.scratch, &s.scratch, &s.raw]
    });
    let (Some(settled), Some(blurred_once), Some(blurred_twice)) =
        (settled, blurred_once, blurred_twice)
    else {
        return;
    };

    let count = groups(light.internal, 16);
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("half_light"),
            timestamp_writes: None,
        });
    let span = diagnostics.pass_span(&mut pass, "half_light");
    for (pipeline, bindings) in [
        (settle, &settled),
        (blur, &blurred_once),
        (blur, &blurred_twice),
    ] {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bindings, &[]);
        pass.dispatch_workgroups(count.x, count.y, 1);
    }
    span.end(&mut pass);
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "half.wesl");
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, start)
        .add_systems(
            Render,
            prepare
                .in_set(RenderSystems::PrepareResources)
                .after(prepare_views),
        )
        .add_systems(Core3d, half_light.in_set(RoomLightingSystems::Filter));
}
