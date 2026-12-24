//! What the upscaler keeps on the camera: its settings, the numbers it hands to the shaders and the
//! history that lives from frame to frame.

use super::jitter;
use bevy::camera::{Hdr, MainPassResolutionOverride};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::render_resource::{ShaderType, TextureView};
use bevy::render::sync_component::SyncComponent;
use bevy::render::texture::CachedTexture;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Samples a pixel collects at most while the picture stands still. A frame adds about
/// `scale * scale` samples per output pixel. More is steadier and lags more.
pub const DEFAULT_MAX_ACCUMULATION: f32 = 10.0;
/// The share of that for a picture that moves fast: every reprojection blurs a little, so less is
/// sharper. With much less than this, though, the pores of wood turn into rows of dots.
const MOVING_ACCUMULATION: f32 = 0.6;
/// The reconstruction filter never gets narrower than this many times an internal pixel.
const NARROWEST_KERNEL: f32 = 1.99;
/// Sharpening after the accumulation, 0 to 1.
pub const DEFAULT_SHARPNESS: f32 = 0.2;

/// Temporal upscaling and anti-aliasing for a 3D camera. The renderer adds and drives it; read
/// `scale` to know how large the picture is that the rest of the frame draws.
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component, Default, Clone)]
#[require(TemporalJitter, MipBias, DepthPrepass, MotionVectorPrepass, Hdr)]
pub struct Upscaler {
    /// Lines of the finished picture, which is then stretched over the screen. 0 = as many as the screen
    /// has.
    pub lines: u32,
    /// Internal resolution as a share of the finished picture, per axis, for the next frame.
    pub scale: f32,
    /// The largest scale it will be given. Buffers are sized for it.
    pub max_scale: f32,
    /// Contrast adaptive sharpening, 0 (off) to 1.
    pub sharpness: f32,
    /// Samples a pixel collects at most.
    pub max_accumulation: f32,
    /// Forget the history on the next frame: a camera cut, a teleport, a change of mode.
    pub reset: bool,
}

impl Default for Upscaler {
    fn default() -> Self {
        Self {
            lines: 0,
            scale: 1.0,
            max_scale: 1.0,
            sharpness: DEFAULT_SHARPNESS,
            max_accumulation: DEFAULT_MAX_ACCUMULATION,
            reset: true,
        }
    }
}

impl Upscaler {
    /// Size of the finished picture on a screen of this size, before it is stretched.
    pub fn picture_size(&self, screen: UVec2) -> UVec2 {
        jitter::picture_size(screen, self.lines)
    }

    /// Size of the internal picture on a screen of this size.
    pub fn internal_size(&self, screen: UVec2) -> UVec2 {
        jitter::internal_size(self.picture_size(screen), self.scale)
    }
}

/// Everything the upscaler puts on the camera in the render world.
pub(super) type RenderParts = (
    Upscaler,
    UpscaleView,
    UpscaleHistory,
    UpscaleFrame,
    MainPassResolutionOverride,
);

impl SyncComponent<RenderApp> for Upscaler {
    type Target = RenderParts;
}

/// Per frame facts about one view, worked out before the frame is drawn.
#[derive(Component, Clone, Debug)]
pub struct UpscaleView {
    pub internal: UVec2,
    /// Size of the finished picture, and of the screen that it is stretched over.
    pub picture: UVec2,
    pub screen: UVec2,
    /// Internal size the buffers are made for.
    pub capacity: UVec2,
    pub jitter: Vec2,
    pub depth_near: f32,
    pub sharpness: f32,
    pub max_accumulation: f32,
    /// Leads from a point of this picture to last frame's, see the function of that name.
    pub previous_from_now: Mat4,
}

/// Takes `(ndc.x * depth, ndc.y * depth, depth, 1)` of a point that stands still to its clip position in
/// last frame's picture, whose `w` is its depth there. `previous_from_view` leads from this frame's view
/// space to last frame's clip space.
pub(super) fn previous_from_now(clip_from_view: &Mat4, previous_from_view: &Mat4) -> Mat4 {
    let spread = Vec3::new(
        1.0 / clip_from_view.x_axis.x,
        1.0 / clip_from_view.y_axis.y,
        -1.0,
    );
    *previous_from_view * Mat4::from_scale(spread)
}

/// The constants the three upscaler shaders read. Keep in step with `Params` in `common.wesl`.
#[derive(Clone, Copy, Debug, ShaderType)]
pub(super) struct UpscaleParams {
    pub previous_from_now: Mat4,
    pub internal_size: Vec2,
    pub output_size: Vec2,
    pub screen_size: Vec2,
    pub previous_internal_size: Vec2,
    pub capacity: Vec2,
    pub jitter: Vec2,
    pub previous_jitter: Vec2,
    pub depth_near: f32,
    pub sharpness: f32,
    pub history_valid: f32,
    pub max_accumulation: f32,
    pub max_accumulation_moving: f32,
    pub kernel_scale: f32,
}

impl UpscaleParams {
    pub(super) fn new(frame: &UpscaleView, history: &UpscaleHistory) -> Self {
        let internal = frame.internal.as_vec2();
        let picture = frame.picture.as_vec2();
        Self {
            previous_from_now: frame.previous_from_now,
            internal_size: internal,
            output_size: picture,
            screen_size: frame.screen.as_vec2(),
            previous_internal_size: history.drawn.internal().as_vec2(),
            capacity: frame.capacity.as_vec2(),
            jitter: frame.jitter,
            previous_jitter: history.drawn.jitter(),
            depth_near: frame.depth_near,
            sharpness: frame.sharpness,
            history_valid: f32::from(history.is_valid()),
            max_accumulation: frame.max_accumulation,
            max_accumulation_moving: frame.max_accumulation * MOVING_ACCUMULATION,
            kernel_scale: (picture.x / internal.x.max(1.0)).clamp(1.0, NARROWEST_KERNEL),
        }
    }
}

/// A texture, seen through its default view. The view keeps the texture alive.
pub(super) struct Target {
    pub view: TextureView,
}

/// How the frame before was drawn. The render systems only see the history through a shared
/// reference, hence the atomics; the jitter is kept bit by bit.
struct Drawn {
    width: AtomicU32,
    height: AtomicU32,
    jitter_x: AtomicU32,
    jitter_y: AtomicU32,
}

impl Drawn {
    fn new(internal: UVec2) -> Self {
        Self {
            width: AtomicU32::new(internal.x),
            height: AtomicU32::new(internal.y),
            jitter_x: AtomicU32::new(0.0_f32.to_bits()),
            jitter_y: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    fn remember(&self, internal: UVec2, jitter: Vec2) {
        self.width.store(internal.x, Ordering::Relaxed);
        self.height.store(internal.y, Ordering::Relaxed);
        self.jitter_x.store(jitter.x.to_bits(), Ordering::Relaxed);
        self.jitter_y.store(jitter.y.to_bits(), Ordering::Relaxed);
    }

    /// Its internal size.
    fn internal(&self) -> UVec2 {
        UVec2::new(
            self.width.load(Ordering::Relaxed),
            self.height.load(Ordering::Relaxed),
        )
    }

    /// Its camera jitter, in the pixels it had.
    fn jitter(&self) -> Vec2 {
        Vec2::new(
            f32::from_bits(self.jitter_x.load(Ordering::Relaxed)),
            f32::from_bits(self.jitter_y.load(Ordering::Relaxed)),
        )
    }
}

/// Everything that must survive from one frame to the next. Two of each, the newest one is read
/// while the other is written.
#[derive(Component)]
pub struct UpscaleHistory {
    pub(super) picture: UVec2,
    pub(super) capacity: UVec2,
    /// Accumulated colour, squeezed into 0..1 (rgb), and the number of samples in it (a).
    pub(super) color: [Target; 2],
    /// Thin feature locks (r) and the brightness around each pixel (g).
    pub(super) aux: [Target; 2],
    /// Distance and own movement of what each internal pixel showed, to tell whether the same thing is
    /// still there.
    pub(super) surface: [Target; 2],
    newest: AtomicBool,
    valid: AtomicBool,
    drawn: Drawn,
}

impl UpscaleHistory {
    pub(super) fn new(
        picture: UVec2,
        capacity: UVec2,
        color: [Target; 2],
        aux: [Target; 2],
        surface: [Target; 2],
    ) -> Self {
        Self {
            picture,
            capacity,
            color,
            aux,
            surface,
            newest: AtomicBool::new(false),
            valid: AtomicBool::new(false),
            drawn: Drawn::new(capacity),
        }
    }

    /// Index of the textures holding last frame's result.
    pub(super) fn read_index(&self) -> usize {
        usize::from(self.newest.load(Ordering::Relaxed))
    }

    /// Whether last frame's result can be used at all.
    pub(super) fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Relaxed)
    }

    pub(super) fn invalidate(&self) {
        self.valid.store(false, Ordering::Relaxed);
    }

    /// Call once the frame has been drawn: what was written is now the newest. `internal` and `jitter`
    /// are what it was drawn with.
    pub(super) fn finish_frame(&self, internal: UVec2, jitter: Vec2) {
        self.newest.fetch_xor(true, Ordering::Relaxed);
        self.valid.store(true, Ordering::Relaxed);
        self.drawn.remember(internal, jitter);
    }
}

/// Textures that only live for one frame.
#[derive(Component)]
pub struct UpscaleFrame {
    /// The colour before the transparent pass, to tell what that pass painted.
    pub(super) opaque: CachedTexture,
    /// The finished internal picture the way the accumulation reads it.
    pub(super) picture: CachedTexture,
    /// Where each internal pixel was last frame and how far its history can be trusted.
    pub(super) path: CachedTexture,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    /// The names of the fields of a struct, `head` being its first line.
    fn fields(source: &str, head: &str) -> Vec<String> {
        let body = source.split(head).nth(1).unwrap();
        body.split("\n}")
            .next()
            .unwrap()
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//"))
            .filter_map(|line| line.split_once(':'))
            .map(|(name, _)| name.trim_start_matches("pub ").to_string())
            .collect()
    }

    #[test]
    fn the_shaders_read_the_constants_in_the_same_order() {
        let ours = fields(include_str!("state.rs"), "struct UpscaleParams {");
        let theirs = fields(include_str!("common.wesl"), "struct Params {");
        assert_eq!(ours.len(), 14);
        assert_eq!(ours, theirs);
    }

    #[test]
    fn the_last_frame_is_remembered_with_its_jitter() {
        let drawn = Drawn::new(UVec2::new(1920, 1080));
        assert_eq!(drawn.internal(), UVec2::new(1920, 1080));
        assert_eq!(drawn.jitter(), Vec2::ZERO);
        // The scale moved in between, so nothing of this can be worked out again a frame later.
        let jitter = Vec2::new(-0.375, 1.0 / 3.0);
        drawn.remember(UVec2::new(1286, 724), jitter);
        assert_eq!(drawn.internal(), UVec2::new(1286, 724));
        assert_eq!(drawn.jitter(), jitter);
    }

    #[test]
    fn a_still_point_is_found_in_the_last_picture() {
        let lens = |fov| PerspectiveProjection {
            fov,
            aspect_ratio: 1.6,
            ..default()
        };
        let clip_from_view = lens(1.1).get_clip_from_view();
        let now = Transform::from_xyz(3.0, 4.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y);
        let before = Transform::from_xyz(2.0, 4.5, 17.0).looking_at(Vec3::X, Vec3::Y);
        let point = Vec3::new(1.5, 0.3, -2.0);

        let in_view = now.to_matrix().inverse().transform_point3(point);
        let clip = clip_from_view * in_view.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        // The camera also zooms, as it does when a car boosts.
        let previous_from_world = lens(1.2).get_clip_from_view() * before.to_matrix().inverse();
        let matrix = previous_from_now(&clip_from_view, &(previous_from_world * now.to_matrix()));
        let depth = -in_view.z;
        let found = matrix * Vec4::new(ndc.x * depth, ndc.y * depth, depth, 1.0);
        let truth = previous_from_world * point.extend(1.0);
        assert!((found.w - truth.w).abs() < 1.0e-3);
        assert!((found.xy() / found.w - truth.xy() / truth.w).length() < 1.0e-4);
    }
}
