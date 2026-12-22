//! Carries new particles and the light around them to the GPU, once per frame.

use super::draw::ParticleView;
use super::ring::{CLOCK_WRAP, GpuParticle, Ring};
use super::{MAX_PUFFS, MAX_SPARKS, Particles};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Buffer, BufferDescriptor, BufferUsages, ShaderType, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::ExtractedView;
use bevy::render::{
    Extract, ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
};

/// The most lamps that light the smoke: the strongest ones near the camera are picked.
const MAX_LAMPS: usize = 48;

/// Light that reaches a particle from the room itself, in lux: a rough stand-in for bounced light. How
/// much of it arrives at one particle is in [`Puff::light`](super::Puff::light).
#[derive(Resource, Clone, Copy, Debug)]
pub struct ParticleSun {
    /// From the ceiling and the window.
    pub above: LinearRgba,
    /// Bounced up from the floor.
    pub below: LinearRgba,
}

impl Default for ParticleSun {
    fn default() -> Self {
        Self {
            above: LinearRgba::rgb(520.0, 560.0, 620.0),
            below: LinearRgba::rgb(420.0, 350.0, 280.0),
        }
    }
}

/// A point or spot light as the smoke sees it.
#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct GpuLamp {
    position: Vec3,
    radius: f32,
    /// Candela times colour.
    color: Vec3,
    /// Cosine of the outer cone angle, -1 for a point light.
    outer: f32,
    direction: Vec3,
    inner: f32,
}

/// Same fields as `Frame` in `types.wesl`.
#[derive(ShaderType, Clone, Debug)]
pub(super) struct GpuFrame {
    /// Towards the sun.
    sun_direction: Vec3,
    now: f32,
    /// Lux times colour.
    sun: Vec3,
    lamp_count: u32,
    above: Vec3,
    below: Vec3,
    lamps: [GpuLamp; MAX_LAMPS],
}

impl Default for GpuFrame {
    fn default() -> Self {
        Self {
            sun_direction: Vec3::Y,
            now: 0.0,
            sun: Vec3::ZERO,
            lamp_count: 0,
            above: Vec3::ZERO,
            below: Vec3::ZERO,
            lamps: [GpuLamp::default(); MAX_LAMPS],
        }
    }
}

/// What came over from the main world this frame.
#[derive(Resource, Default)]
struct Incoming {
    puffs: Vec<GpuParticle>,
    sparks: Vec<GpuParticle>,
    now: f64,
    frame: GpuFrame,
    lamps: Vec<(f32, GpuLamp)>,
}

/// One layer on the GPU.
pub(super) struct Layer {
    ring: Ring,
    pub particles: Buffer,
    /// Slots to draw, in drawing order.
    pub order: Buffer,
    slots: Vec<u32>,
    pub count: u32,
}

impl Layer {
    fn new(device: &RenderDevice, capacity: usize, name: &'static str) -> Self {
        let buffer = |size: usize, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(name),
                size: size as u64,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            ring: Ring::new(capacity),
            particles: buffer(capacity * size_of::<GpuParticle>(), BufferUsages::STORAGE),
            order: buffer(capacity * size_of::<u32>(), BufferUsages::STORAGE),
            slots: Vec::with_capacity(capacity),
            count: 0,
        }
    }

    fn upload(&mut self, queue: &RenderQueue, new: &[GpuParticle]) {
        for range in self.ring.push(new) {
            if !range.is_empty() {
                queue.write_buffer(
                    &self.particles,
                    (range.start * size_of::<GpuParticle>()) as u64,
                    bytemuck::cast_slice(self.ring.slice(range)),
                );
            }
        }
    }
}

#[derive(Resource)]
pub(super) struct ParticleBuffers {
    pub soft: Layer,
    pub hot: Layer,
    pub frame: UniformBuffer<GpuFrame>,
    /// Zeros: the automatic exposure of a view that has no lens.
    pub no_lens: Buffer,
    keys: Vec<(f32, u32)>,
}

fn init_buffers(mut commands: Commands, device: Res<RenderDevice>) {
    commands.insert_resource(ParticleBuffers {
        soft: Layer::new(&device, MAX_PUFFS, "puffs"),
        hot: Layer::new(&device, MAX_SPARKS, "sparks"),
        frame: UniformBuffer::from(GpuFrame::default()),
        no_lens: device.create_buffer(&BufferDescriptor {
            label: Some("no lens"),
            size: size_of::<[f32; 4]>() as u64,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
        keys: Vec::with_capacity(MAX_PUFFS),
    });
}

fn vec3(color: LinearRgba) -> Vec3 {
    Vec3::new(color.red, color.green, color.blue)
}

/// Moves new particles over. Runs while both worlds are locked, so it only swaps lists.
fn take_particles(mut main: ResMut<MainWorld>, mut incoming: ResMut<Incoming>) {
    let incoming = &mut *incoming;
    incoming.puffs.clear();
    incoming.sparks.clear();
    if let Some(mut particles) = main.get_resource_mut::<Particles>() {
        std::mem::swap(&mut particles.puffs, &mut incoming.puffs);
        std::mem::swap(&mut particles.sparks, &mut incoming.sparks);
        incoming.now = particles.now;
    }
}

/// Collects the light that falls on smoke.
fn take_light(
    ambient: Extract<Res<ParticleSun>>,
    suns: Extract<Query<(&DirectionalLight, &GlobalTransform)>>,
    points: Extract<Query<(&PointLight, &GlobalTransform)>>,
    spots: Extract<Query<(&SpotLight, &GlobalTransform)>>,
    cameras: Extract<Query<&GlobalTransform, With<crate::camera::GameCamera>>>,
    mut incoming: ResMut<Incoming>,
) {
    let incoming = &mut *incoming;
    let frame = &mut incoming.frame;
    frame.now = (incoming.now % CLOCK_WRAP) as f32;
    frame.above = vec3(ambient.above);
    frame.below = vec3(ambient.below);
    frame.sun = Vec3::ZERO;
    for (light, at) in &suns {
        let lux = vec3(light.color.to_linear()) * light.illuminance;
        if lux.length_squared() > frame.sun.length_squared() {
            frame.sun = lux;
            frame.sun_direction = at.back().as_vec3();
        }
    }

    let Ok(eye) = cameras.single().map(GlobalTransform::translation) else {
        return;
    };
    let lamps = &mut incoming.lamps;
    lamps.clear();
    let sphere = 4.0 * std::f32::consts::PI;
    // Bright and near lamps matter most.
    let mut consider = |lumens: f32, lamp: GpuLamp| {
        if lumens > 1.0 {
            lamps.push((lumens / (400.0 + lamp.position.distance_squared(eye)), lamp));
        }
    };
    for (light, at) in &points {
        consider(
            light.intensity,
            GpuLamp {
                position: at.translation(),
                radius: light.radius,
                color: vec3(light.color.to_linear()) * light.intensity / sphere,
                outer: -1.0,
                direction: Vec3::Y,
                inner: -1.0,
            },
        );
    }
    for (light, at) in &spots {
        consider(
            light.intensity,
            GpuLamp {
                position: at.translation(),
                radius: light.radius,
                color: vec3(light.color.to_linear()) * light.intensity / sphere,
                outer: light.outer_angle.cos(),
                direction: at.forward().as_vec3(),
                inner: light.inner_angle.cos(),
            },
        );
    }
    if lamps.len() > MAX_LAMPS {
        lamps.select_nth_unstable_by(MAX_LAMPS, |a, b| b.0.total_cmp(&a.0));
        lamps.truncate(MAX_LAMPS);
    }
    frame.lamp_count = lamps.len() as u32;
    for (to, (_, lamp)) in frame.lamps.iter_mut().zip(lamps.iter()) {
        *to = *lamp;
    }
}

/// Uploads what is new and decides what to draw, in which order.
fn prepare(
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut incoming: ResMut<Incoming>,
    buffers: Option<ResMut<ParticleBuffers>>,
    views: Query<&ExtractedView, With<ParticleView>>,
) {
    let Some(mut buffers) = buffers else { return };
    let ParticleBuffers {
        soft,
        hot,
        frame,
        keys,
        ..
    } = &mut *buffers;
    let now = incoming.frame.now;
    soft.upload(&queue, &incoming.puffs);
    hot.upload(&queue, &incoming.sparks);
    // Extraction can be skipped for a frame; never add the same particles twice.
    incoming.puffs.clear();
    incoming.sparks.clear();

    soft.ring.living(now, &mut soft.slots);
    hot.ring.living(now, &mut hot.slots);
    if let Some(view) = views.iter().next() {
        let eye = view.world_from_view.translation();
        let forward = view.world_from_view.forward().as_vec3();
        soft.ring
            .sort_far_to_near(&mut soft.slots, keys, now, eye, forward);
    }
    for layer in [&mut *soft, &mut *hot] {
        layer.count = layer.slots.len() as u32;
        if layer.count > 0 {
            queue.write_buffer(&layer.order, 0, bytemuck::cast_slice(&layer.slots));
        }
    }
    frame.set(incoming.frame.clone());
    frame.write_buffer(&device, &queue);
}

pub(super) fn plugin(app: &mut App) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .init_resource::<Incoming>()
        .add_systems(RenderStartup, init_buffers)
        .add_systems(ExtractSchedule, (take_particles, take_light).chain())
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources));
}
