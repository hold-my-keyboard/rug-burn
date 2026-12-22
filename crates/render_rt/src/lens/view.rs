//! What the lens keeps on the graphics card for every camera.

use super::uniform::{ExtractedLens, History, LensUniform};
use bevy::camera::MainPassResolutionOverride;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::{
    Buffer, BufferDescriptor, BufferUsages, Extent3d, Texture, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};

/// Levels of the half resolution picture that the depth of field reads.
const HALF_LEVELS: u32 = 4;
/// Most levels of the glow, and the smallest height worth another one.
const BLOOM_LEVELS: u32 = 7;
const BLOOM_SMALLEST: u32 = 8;
/// Rows of fields in which the local exposure measures the picture; the fields are square.
const AREA_ROWS: u32 = 36;
const HISTOGRAM_BYTES: u64 = 64 * 4;
/// Size of `ExposureState` in `shaders/base.wesl`.
const EXPOSURE_BYTES: u64 = 16;

/// A texture and one view per level.
pub(crate) struct Levels {
    /// All levels, for smooth sampling between them.
    pub all: TextureView,
    pub each: Vec<TextureView>,
    pub sizes: Vec<UVec2>,
}

impl Levels {
    fn new(device: &RenderDevice, label: &str, size: UVec2, levels: u32) -> Self {
        let texture = texture(device, label, size, levels, TextureFormat::Rgba16Float);
        let each = (0..levels)
            .map(|level| {
                texture.create_view(&TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..default()
                })
            })
            .collect();
        Self {
            all: texture.create_view(&default()),
            each,
            sizes: (0..levels)
                .map(|level| (size >> level).max(UVec2::ONE))
                .collect(),
        }
    }
}

fn texture(
    device: &RenderDevice,
    label: &str,
    size: UVec2,
    levels: u32,
    format: TextureFormat,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size.x.max(1),
            height: size.y.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::STORAGE_BINDING
            | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn single(device: &RenderDevice, label: &str, size: UVec2, format: TextureFormat) -> TextureView {
    texture(device, label, size, 1, format).create_view(&default())
}

/// The pictures in between, all tied to the output size.
pub(crate) struct LensTextures {
    pub output: UVec2,
    /// Half resolution colour with the blur radius in alpha, and smaller copies.
    pub half: Levels,
    /// Widest blur of every 16 x 16 block, and the same spread to its neighbours.
    pub tiles: TextureView,
    pub tiles_spread: TextureView,
    pub tile_count: UVec2,
    pub far: TextureView,
    pub near: TextureView,
    /// Dust motes, drawn by the volumetrics with a blur of their own.
    pub motes: TextureView,
    /// Brightness of every part of the picture, see `shaders/areas.wesl`.
    pub areas: TextureView,
    pub area_count: UVec2,
    pub bloom: Levels,
    /// The steadied "how blurred is this pixel" mask of this and the last frame.
    pub blend: [TextureView; 2],
}

impl LensTextures {
    fn new(device: &RenderDevice, output: UVec2) -> Self {
        let half = output.map(|n| n.div_ceil(2));
        let quarter = output.map(|n| n.div_ceil(4));
        let bloom_levels = (0..BLOOM_LEVELS)
            .take_while(|&level| (quarter >> level).min_element() >= BLOOM_SMALLEST)
            .count()
            .max(1) as u32;
        let half_levels = HALF_LEVELS.min(half.min_element().max(1).ilog2() + 1);
        let hdr = TextureFormat::Rgba16Float;
        let tile_count = half.map(|n| n.div_ceil(16));
        let tiles = |label| single(device, label, tile_count, TextureFormat::Rg16Float);
        let area_count = area_count(output);
        Self {
            output,
            half: Levels::new(device, "lens_half", half, half_levels),
            tiles: tiles("lens_tiles"),
            tiles_spread: tiles("lens_tiles_spread"),
            tile_count,
            far: single(device, "lens_far", half, hdr),
            near: single(device, "lens_near", half, hdr),
            motes: single(device, "lens_motes", half, hdr),
            areas: single(device, "lens_areas", area_count, hdr),
            area_count,
            bloom: Levels::new(device, "lens_bloom", quarter, bloom_levels),
            blend: ["lens_blend_a", "lens_blend_b"]
                .map(|label| single(device, label, output, TextureFormat::R16Float)),
        }
    }
}

/// Fields of the local exposure for a picture of this size.
fn area_count(output: UVec2) -> UVec2 {
    let columns = (AREA_ROWS * output.x).div_ceil(output.y.max(1));
    UVec2::new(columns.max(1), AREA_ROWS)
}

/// Edge of a motion blur tile in internal pixels, as in `shaders/motion.wesl`.
const MOTION_TILE: u32 = 20;

/// What motion blur needs. Only there while it is switched on: the picture is big.
pub(crate) struct MotionTextures {
    pub internal: UVec2,
    /// Fastest motion of every tile, and the same spread to its neighbours.
    pub tiles: TextureView,
    pub spread: TextureView,
    pub tile_count: UVec2,
    /// The picture with motion blur, input of the rest of the lens.
    pub picture: TextureView,
}

impl MotionTextures {
    /// `picture` is the one from before, if only the internal size changed: the dynamic resolution
    /// does that often.
    fn new(
        device: &RenderDevice,
        output: UVec2,
        internal: UVec2,
        picture: Option<TextureView>,
    ) -> Self {
        let tile_count = internal.map(|n| n.div_ceil(MOTION_TILE));
        let tiles = |label| single(device, label, tile_count, TextureFormat::Rg16Float);
        Self {
            internal,
            tiles: tiles("lens_motion_tiles"),
            spread: tiles("lens_motion_spread"),
            tile_count,
            picture: picture.unwrap_or_else(|| {
                single(device, "lens_motion", output, TextureFormat::Rgba16Float)
            }),
        }
    }
}

/// Everything the lens owns for one camera. Lives on the camera's entity in the render world.
#[derive(Component)]
pub(crate) struct LensView {
    pub textures: LensTextures,
    pub motion: Option<MotionTextures>,
    pub uniform: UniformBuffer<LensUniform>,
    /// The slowly adapting exposure: it outlives changes of the output size.
    pub exposure: Buffer,
    pub histogram: Buffer,
    pub frame: u32,
    /// The textures were made this frame and hold nothing yet.
    fresh: bool,
    /// Where the camera was in the last frame.
    eye: GlobalTransform,
}

impl LensView {
    fn new(device: &RenderDevice, output: UVec2, eye: GlobalTransform) -> Self {
        let storage = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        Self {
            textures: LensTextures::new(device, output),
            motion: None,
            uniform: UniformBuffer::default(),
            exposure: storage("lens_exposure", EXPOSURE_BYTES),
            histogram: storage("lens_histogram", HISTOGRAM_BYTES),
            frame: 0,
            fresh: true,
            eye,
        }
    }
}

/// A camera that moves this far (world units) or turns this much (cosine of the angle) from one
/// frame to the next has not moved: the picture was cut to another place. The fastest car does
/// not get as far, not even at ten frames per second.
const CUT_DISTANCE: f32 = 14.0;
const CUT_TURN: f32 = 0.5;

fn is_cut(before: &GlobalTransform, now: &GlobalTransform) -> bool {
    before.translation().distance(now.translation()) > CUT_DISTANCE
        || before.forward().dot(*now.forward()) < CUT_TURN
}

/// Makes the textures of every game camera fit its output and writes this frame's numbers.
pub(crate) fn prepare_lens(
    mut commands: Commands,
    mut cameras: Query<(
        Entity,
        &ExtractedLens,
        &ExtractedCamera,
        Option<&MainPassResolutionOverride>,
        Option<&mut LensView>,
    )>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    time: Res<Time>,
    frame: Res<FrameCount>,
) {
    for (entity, lens, camera, internal, view) in &mut cameras {
        let Some(output) = camera.physical_target_size.filter(|s| s.min_element() > 0) else {
            continue;
        };
        let internal = internal.map_or(output, |size| size.0.clamp(UVec2::ONE, output));
        let write = |view: &mut LensView| {
            view.frame = frame.0;
            let fits = |m: &MotionTextures| lens.motion_blur && m.internal == internal;
            if !view.motion.as_ref().is_some_and(fits) {
                let picture = view.motion.take().map(|motion| motion.picture);
                view.motion = lens
                    .motion_blur
                    .then(|| MotionTextures::new(&device, output, internal, picture));
            }
            let fresh = std::mem::replace(&mut view.fresh, false);
            let before = std::mem::replace(&mut view.eye, *lens.eye());
            let history = if is_cut(&before, lens.eye()) {
                History::Cut
            } else if fresh {
                History::Empty
            } else {
                History::Steady
            };
            view.uniform
                .set(lens.uniform((output, internal), &time, frame.0, history));
            view.uniform.write_buffer(&device, &queue);
        };
        if let Some(mut view) = view {
            if view.textures.output != output {
                view.textures = LensTextures::new(&device, output);
                view.motion = None;
                view.fresh = true;
            }
            write(&mut view);
        } else {
            let mut view = LensView::new(&device, output, *lens.eye());
            write(&mut view);
            commands.entity(entity).insert(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_of_the_local_exposure_are_square() {
        assert_eq!(area_count(UVec2::new(3840, 2160)), UVec2::new(64, 36));
        assert_eq!(area_count(UVec2::new(7680, 2160)), UVec2::new(128, 36));
        // 36 * 2560 / 1600 = 57.6
        assert_eq!(area_count(UVec2::new(2560, 1600)), UVec2::new(58, 36));
        assert_eq!(area_count(UVec2::ONE), UVec2::new(36, 36));
    }

    #[test]
    fn a_cut_is_told_from_fast_driving() {
        let chase =
            Transform::from_xyz(10.0, 8.0, 20.0).looking_to(Vec3::new(0.0, -0.2, -1.0), Vec3::Y);
        let at = |transform: Transform| GlobalTransform::from(transform);
        // 120 units per second at ten frames per second, in the middle of a quick turn.
        let driven = Transform {
            translation: chase.translation + Vec3::new(0.0, 0.0, -12.0),
            rotation: Quat::from_rotation_y(0.4) * chase.rotation,
            ..chase
        };
        assert!(!is_cut(&at(chase), &at(driven)));
        let elsewhere = chase.with_translation(Vec3::new(90.0, 60.0, -40.0));
        assert!(is_cut(&at(chase), &at(elsewhere)));
        let behind = chase.looking_to(Vec3::Z, Vec3::Y);
        assert!(is_cut(&at(chase), &at(behind)));
    }
}
