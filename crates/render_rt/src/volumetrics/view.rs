//! What the light in the air needs per camera: numbers for the shaders, and textures.

use super::scene::{
    AirCamera, AirLamp, AirVolume, ExtractedAir, HazePoint, HazeShare, MAX_LAMPS, MAX_VOLUMES,
    SunSpace, pick_lamps,
};
use bevy::camera::MainPassResolutionOverride;
use bevy::diagnostic::FrameCount;
use bevy::pbr::ExtractedPointLight;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::{
    Extent3d, ShaderType, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages, TextureView, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::ExtractedView;

/// Light scattered per unit of length into every direction at a dust density of 1. Chosen by eye:
/// beams should be there when you look for them, never veil the room.
pub(crate) const SCATTERING: f32 = 0.8e-3;
/// Colour of the dust.
const DUST_COLOUR: Vec3 = Vec3::new(1.0, 0.95, 0.87);
/// Smoke and explosions cover the light in the air beyond this distance from the camera, not the
/// light nearer than that.
const IN_FRONT: f32 = 34.0;
/// Nothing is marched beyond this.
const FARTHEST: f32 = 700.0;
/// Share of a new frame in the smoothed result.
const NEW_SHARE: f32 = 0.06;
/// World size of one tile of the dust pattern, and how the air moves (units per second): slowly
/// rising in the sun and drifting along the window.
const PATTERN_SIZE: f32 = 96.0;
const DRIFT: Vec3 = Vec3::new(0.45, 0.25, 0.18);
/// Texels of the sun map along each side.
pub(crate) const SUN_MAP: u32 = 512;
/// Height the small picture aims at. The real one is the internal size over a whole number.
const TARGET_HEIGHT: f32 = 720.0;

/// The numbers for the shaders, see `shaders/air.wesl`.
#[derive(Clone, Default, ShaderType)]
pub(crate) struct AirUniform {
    light_from_world: Mat4,
    previous_clip_from_world: Mat4,
    portal_origin: Vec4,
    portal_right: Vec4,
    portal_up: Vec4,
    sun_direction: Vec4,
    sun_scatter: Vec4,
    penumbra: Vec4,
    sizes: Vec4,
    range: Vec4,
    drift: Vec4,
    dust_colour: Vec4,
    counts: UVec4,
    volumes: [AirVolume; MAX_VOLUMES],
    lamps: [AirLamp; MAX_LAMPS],
}

/// The textures that depend on the picture size.
pub(crate) struct AirTextures {
    /// Internal size of the 3D picture they were made for.
    internal: UVec2,
    /// Size of the small picture.
    pub small: UVec2,
    /// This frame's light in the air; alpha is the share that lies in front of the action.
    pub light: TextureView,
    /// Distance along the view ray of the light (red) and of the surface (green).
    pub distance: TextureView,
    /// The smoothed light of this and the last frame.
    pub smooth: [TextureView; 2],
}

impl AirTextures {
    fn new(device: &RenderDevice, internal: UVec2) -> Self {
        let small = small_size(internal);
        let texture = |label, format| flat(device, label, small, format);
        let hdr = TextureFormat::Rgba16Float;
        Self {
            internal,
            small,
            light: texture("air_light", hdr),
            distance: texture("air_distance", TextureFormat::Rg16Float),
            smooth: [texture("air_smooth_a", hdr), texture("air_smooth_b", hdr)],
        }
    }
}

/// Everything the volumetrics own for one camera. On the camera's entity in the render world.
#[derive(Component)]
pub(crate) struct AirView {
    pub textures: AirTextures,
    /// The last smoothed light at the size before, for the first frame of a new size. The dynamic
    /// resolution changes it often, and starting from nothing would show a frame of noise.
    pub carried: Option<TextureView>,
    pub uniform: UniformBuffer<AirUniform>,
    pub sun_map: TextureView,
    /// There is a window with the sun in it.
    pub has_sun: bool,
    /// Nothing in sight can show in the air this frame.
    pub empty: bool,
    pub frame: u32,
    previous_clip_from_world: Option<Mat4>,
}

impl AirView {
    /// Size of the 3D picture before the upscaler.
    pub fn internal(&self) -> UVec2 {
        self.textures.internal
    }
}

/// Size of the small picture: a whole fraction of the internal size, so its pixels sit still on
/// those of the big one.
fn small_size(internal: UVec2) -> UVec2 {
    let divider = (internal.y as f32 / TARGET_HEIGHT).round().clamp(2.0, 4.0) as u32;
    internal.map(|n| n.div_ceil(divider)).max(UVec2::ONE)
}

fn flat(device: &RenderDevice, label: &str, size: UVec2, format: TextureFormat) -> TextureView {
    let texture: Texture = device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size.x.max(1),
            height: size.y.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&default())
}

/// Makes the textures of every game camera fit and writes this frame's numbers.
pub(crate) fn prepare_air(
    mut commands: Commands,
    mut cameras: Query<(
        Entity,
        &AirCamera,
        &ExtractedCamera,
        &ExtractedView,
        Option<&MainPassResolutionOverride>,
        Option<&mut AirView>,
    )>,
    lights: Query<(&ExtractedPointLight, Option<&HazePoint>, Option<&HazeShare>)>,
    air: Res<ExtractedAir>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    time: Res<Time>,
    frame: Res<FrameCount>,
) {
    for (entity, air_camera, camera, view, internal, state) in &mut cameras {
        if !air.enabled {
            if state.is_some() {
                commands.entity(entity).remove::<AirView>();
            }
            continue;
        }
        let Some(output) = camera.physical_target_size.filter(|s| s.min_element() > 0) else {
            continue;
        };
        let internal = internal.map_or(output, |size| size.0).max(UVec2::ONE);
        let eye = view.world_from_view.translation();
        let sun = air.sun_space(eye);
        let lamps = pick_lamps(lights.iter(), &air, eye, camera.exposure);
        // Without the sub-pixel offset of the upscaler: only the lower left part is used.
        let mut clip_from_view = view.clip_from_view;
        clip_from_view.z_axis.x = 0.0;
        clip_from_view.z_axis.y = 0.0;
        let clip_from_world = clip_from_view * Mat4::from(view.world_from_view.affine().inverse());

        let write = |state: &mut AirView| {
            let previous = state.previous_clip_from_world.replace(clip_from_world);
            state.frame = frame.0;
            state.has_sun = sun.is_some();
            state.empty = sun.is_none() && lamps.is_empty();
            state.uniform.set(uniform(Inputs {
                sun,
                lamps: &lamps,
                volumes: &air.volumes(eye),
                previous,
                sizes: (state.textures.small, internal),
                haze: air_camera.haze,
                time: time.elapsed_secs_f64(),
                frame: frame.0,
            }));
            state.uniform.write_buffer(&device, &queue);
        };
        if let Some(mut state) = state {
            state.carried = None;
            if state.textures.internal != internal {
                let last = state.textures.smooth[(state.frame % 2) as usize].clone();
                state.carried = Some(last);
                state.textures = AirTextures::new(&device, internal);
            }
            write(&mut state);
        } else {
            let map = UVec2::splat(SUN_MAP);
            let mut state = AirView {
                textures: AirTextures::new(&device, internal),
                carried: None,
                uniform: UniformBuffer::default(),
                sun_map: flat(&device, "air_sun_map", map, TextureFormat::R32Float),
                has_sun: false,
                empty: true,
                frame: frame.0,
                previous_clip_from_world: None,
            };
            write(&mut state);
            commands.entity(entity).insert(state);
        }
    }
}

struct Inputs<'a> {
    sun: Option<SunSpace>,
    lamps: &'a [AirLamp],
    volumes: &'a [AirVolume],
    /// `None` if there is no older picture to smooth with.
    previous: Option<Mat4>,
    sizes: (UVec2, UVec2),
    /// Share of the usual light in the air.
    haze: f32,
    time: f64,
    frame: u32,
}

fn uniform(from: Inputs) -> AirUniform {
    let mut volumes = [AirVolume::default(); MAX_VOLUMES];
    for (slot, volume) in volumes.iter_mut().zip(from.volumes) {
        *slot = *volume;
    }
    let mut lamps = [AirLamp::default(); MAX_LAMPS];
    for (slot, lamp) in lamps.iter_mut().zip(from.lamps) {
        *slot = *lamp;
    }
    let drift = DRIFT
        .as_dvec3()
        .to_array()
        .map(|speed| (from.time * speed / f64::from(PATTERN_SIZE)).fract() as f32);
    let new_share = if from.previous.is_some() {
        NEW_SHARE
    } else {
        1.0
    };
    let (small, internal) = (from.sizes.0.as_vec2(), from.sizes.1.as_vec2());
    let sun = from.sun;
    let axis = |v: Option<Vec3>| v.unwrap_or(Vec3::ZERO).extend(0.0);
    AirUniform {
        light_from_world: sun.map_or(Mat4::IDENTITY, |s| s.light_from_world),
        previous_clip_from_world: from.previous.unwrap_or(Mat4::IDENTITY),
        portal_origin: axis(sun.map(|s| s.origin)),
        portal_right: axis(sun.map(|s| s.right)),
        portal_up: axis(sun.map(|s| s.up)),
        sun_direction: axis(sun.map(|s| s.direction)),
        sun_scatter: axis(sun.map(|s| s.illuminance * SCATTERING)),
        penumbra: sun.map_or(Vec4::ZERO, |s| s.penumbra),
        sizes: Vec4::new(small.x, small.y, internal.x, internal.y),
        range: Vec4::new(IN_FRONT, FARTHEST, new_share, SCATTERING),
        drift: Vec4::new(drift[0], drift[1], drift[2], 1.0 / PATTERN_SIZE),
        dust_colour: (DUST_COLOUR * from.haze).extend(0.0),
        counts: UVec4::new(
            from.volumes.len().min(MAX_VOLUMES) as u32,
            from.lamps.len().min(MAX_LAMPS) as u32,
            from.frame,
            SUN_MAP,
        ),
        volumes,
        lamps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_picture_is_a_whole_fraction_and_never_empty() {
        for (internal, small) in [
            (UVec2::new(7680, 2160), UVec2::new(2560, 720)),
            (UVec2::new(3840, 2160), UVec2::new(1280, 720)),
            (UVec2::new(2560, 1440), UVec2::new(1280, 720)),
            (UVec2::new(1920, 1080), UVec2::new(960, 540)),
            (UVec2::new(640, 360), UVec2::new(320, 180)),
            (UVec2::ONE, UVec2::ONE),
        ] {
            assert_eq!(small_size(internal), small);
        }
    }

    #[test]
    fn the_drift_stays_precise_after_a_long_evening() {
        let at = |time| {
            uniform(Inputs {
                sun: None,
                lamps: &[],
                volumes: &[],
                previous: None,
                sizes: (UVec2::ONE, UVec2::ONE),
                haze: 1.0,
                time,
                frame: 0,
            })
            .drift
        };
        let step = at(36_000.0 + 1.0 / 60.0) - at(36_000.0);
        let wanted = DRIFT / PATTERN_SIZE / 60.0;
        assert!((step.truncate() - wanted).abs().max_element() < 1.0e-6);
    }
}
