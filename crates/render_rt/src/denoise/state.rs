//! What the denoiser keeps for a view: the numbers it hands to the shaders and the history that
//! lives from frame to frame.

use bevy::camera::MainPassResolutionOverride;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::{ShaderType, TextureView};
use bevy::render::texture::CachedTexture;
use std::sync::Mutex;

/// Put on a camera whose lighting is ray traced: the light in `room_solari`'s `SolariOutputs` is
/// cleaned up and composited into the picture. The renderer adds and removes it.
#[derive(Component, Clone, Copy, Debug, Default, Reflect, ExtractComponent)]
#[reflect(Component, Default, Clone)]
#[extract_component_sync_target((Self, DenoiseView, DenoiseHistory, DenoiseFrame))]
#[extract_app(RenderApp)]
pub struct Denoiser;

/// Where the camera was and how it saw, for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lens {
    pub position: Vec3,
    /// `right * ndc.x + up * ndc.y + forward` is the ray of a point in the picture, one unit deep.
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub near: f32,
    pub size: UVec2,
    /// Camera jitter in pixels.
    pub jitter: Vec2,
    pub exposure: f32,
}

impl Lens {
    /// From a perspective projection without jitter and the camera's place in the world.
    pub(super) fn new(
        clip_from_view: &Mat4,
        world_from_view: &GlobalTransform,
        size: UVec2,
        jitter: Vec2,
        exposure: f32,
    ) -> Self {
        let rotation = world_from_view.rotation();
        let widen = |scale: f32| 1.0 / scale.max(1.0e-4);
        Self {
            position: world_from_view.translation(),
            right: rotation * Vec3::X * widen(clip_from_view.x_axis.x),
            up: rotation * Vec3::Y * widen(clip_from_view.y_axis.y),
            forward: rotation * Vec3::NEG_Z,
            near: clip_from_view.w_axis.z,
            size,
            jitter,
            exposure,
        }
    }
}

/// Per frame facts about a denoised view.
#[derive(Component, Clone, Debug)]
pub struct DenoiseView {
    pub(super) lens: Lens,
    /// Size of the textures. The picture fills them from the top left corner.
    pub(super) capacity: UVec2,
    pub(super) frame: u32,
    /// The most important moving things and how many there are.
    pub(super) movers: ([MoverParams; MOVERS], u32),
    /// Into the box around the player's car, see `readable.rs`.
    pub(super) own_car: [Vec4; 3],
}

/// Moving things the shaders know about, at most.
pub(super) const MOVERS: usize = 16;

/// A moving thing as the shaders see it: positions are relative to the camera.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(super) struct MoverParams {
    /// In `w`: the radius.
    pub center: Vec4,
    /// Rows of the matrix that takes a point back to last frame.
    pub back_x: Vec4,
    pub back_y: Vec4,
    pub back_z: Vec4,
}

/// The constants the denoiser shaders read. Keep in step with `Params` in `common.wesl`.
#[derive(Clone, Copy, Debug, ShaderType)]
pub(super) struct DenoiseParams {
    pub right: Vec4,
    pub up: Vec4,
    pub forward: Vec4,
    pub previous_right: Vec4,
    pub previous_up: Vec4,
    pub previous_forward: Vec4,
    pub camera_step: Vec4,
    pub own_x: Vec4,
    pub own_y: Vec4,
    pub own_z: Vec4,
    pub size: Vec2,
    pub previous_size: Vec2,
    pub capacity: Vec2,
    pub jitter: Vec2,
    pub previous_jitter: Vec2,
    pub history_valid: f32,
    pub frame: u32,
    pub mover_count: u32,
    pub movers: [MoverParams; MOVERS],
}

impl DenoiseParams {
    pub(super) fn new(view: &DenoiseView, previous: Option<Lens>) -> Self {
        let now = view.lens;
        let before = previous.unwrap_or(now);
        let size = now.size.as_vec2();
        let pixel = 2.0 * now.up.length() / size.y.max(1.0);
        let [own_x, own_y, own_z] = view.own_car;
        Self {
            right: now.right.extend(now.near),
            up: now.up.extend(pixel),
            forward: now
                .forward
                .extend(now.exposure / before.exposure.max(1.0e-12)),
            previous_right: before.right.extend(0.0),
            previous_up: before.up.extend(0.0),
            previous_forward: before.forward.extend(0.0),
            camera_step: (before.position - now.position).extend(now.exposure),
            own_x,
            own_y,
            own_z,
            size,
            previous_size: before.size.as_vec2(),
            capacity: view.capacity.as_vec2(),
            jitter: now.jitter,
            previous_jitter: before.jitter,
            history_valid: f32::from(previous.is_some()),
            frame: view.frame,
            mover_count: view.movers.1,
            movers: view.movers.0,
        }
    }
}

/// One generation of the history.
pub(super) struct Generation {
    /// Depth and packed surface facts.
    pub guide: TextureView,
    /// Averaged light (rgb) and its variance from frame to frame (a).
    pub diffuse: TextureView,
    pub specular: TextureView,
    /// Lengths of the histories and distance of the reflected things.
    pub facts: TextureView,
}

/// Which generation is the newest and how the camera saw it.
#[derive(Clone, Copy, Debug, Default)]
struct Newest {
    index: usize,
    lens: Option<Lens>,
}

/// Everything that must survive from one frame to the next, twice: the newest generation is read
/// while the other is written.
#[derive(Component)]
pub struct DenoiseHistory {
    pub(super) capacity: UVec2,
    pub(super) generations: [Generation; 2],
    newest: Mutex<Newest>,
}

impl DenoiseHistory {
    pub(super) fn new(capacity: UVec2, generations: [Generation; 2]) -> Self {
        Self {
            capacity,
            generations,
            newest: Mutex::default(),
        }
    }

    fn with_newest<T>(&self, change: impl FnOnce(&mut Newest) -> T) -> T {
        // A poisoned lock only means another view's pass panicked; the numbers are still whole.
        let mut newest = self
            .newest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut newest)
    }

    /// Index of the generation to read, and the camera that saw it if it can be used at all.
    pub(super) fn newest(&self) -> (usize, Option<Lens>) {
        self.with_newest(|newest| (newest.index, newest.lens))
    }

    pub(super) fn forget(&self) {
        self.with_newest(|newest| newest.lens = None);
    }

    /// Call once a frame has been denoised: the generation just written is now the newest.
    pub(super) fn finish_frame(&self, lens: Lens) {
        self.with_newest(|newest| {
            newest.index = 1 - newest.index;
            newest.lens = Some(lens);
        });
    }
}

/// Textures that only live for one frame.
#[derive(Component)]
pub struct DenoiseFrame {
    /// Slope of the depth buffer.
    pub(super) slope: CachedTexture,
    /// Two pairs of light textures the passes hand each other.
    pub(super) diffuse: [CachedTexture; 2],
    pub(super) specular: [CachedTexture; 2],
    pub(super) facts: CachedTexture,
    /// Sums per tile of how far the rays are from the history: diffuse, specular, spread of both.
    pub(super) tile_sums: [CachedTexture; 3],
    /// Light to add to the history per tile: diffuse, specular.
    pub(super) change: [CachedTexture; 2],
}

/// Internal size of a view: what the upscaler asked for, or the whole viewport.
pub(super) fn internal_size(size: UVec2, smaller: Option<&MainPassResolutionOverride>) -> UVec2 {
    smaller.map_or(size, |s| s.0).min(size).max(UVec2::ONE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    fn projection() -> Mat4 {
        PerspectiveProjection {
            fov: 1.0,
            aspect_ratio: 16.0 / 9.0,
            near: 0.1,
            ..default()
        }
        .get_clip_from_view()
    }

    fn lens(position: Vec3) -> Lens {
        let camera = GlobalTransform::from(
            Transform::from_translation(position).looking_at(Vec3::ZERO, Vec3::Y),
        );
        Lens::new(
            &projection(),
            &camera,
            UVec2::new(1600, 900),
            Vec2::ZERO,
            0.5,
        )
    }

    #[test]
    fn rays_rebuild_the_projection() {
        let camera = Transform::from_xyz(3.0, 4.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y);
        let lens = lens(camera.translation);
        let point = Vec3::new(0.7, 0.2, -1.1);
        let clip = projection() * camera.to_matrix().inverse() * point.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        let depth = lens.near / ndc.z;
        let ray = lens.right * ndc.x + lens.up * ndc.y + lens.forward;
        assert!((lens.position + ray * depth - point).length() < 1.0e-3);
    }

    #[test]
    fn a_new_history_is_not_used_and_a_finished_frame_is() {
        let view = DenoiseView {
            lens: lens(Vec3::new(0.0, 10.0, 20.0)),
            capacity: UVec2::new(1600, 900),
            frame: 1,
            movers: default(),
            own_car: default(),
        };
        assert_eq!(DenoiseParams::new(&view, None).history_valid, 0.0);
        let before = lens(Vec3::new(1.0, 10.0, 20.0));
        let params = DenoiseParams::new(&view, Some(before));
        assert_eq!(params.history_valid, 1.0);
        assert!((params.camera_step.truncate() - Vec3::X).length() < 1.0e-6);
        assert!((params.forward.w - 1.0).abs() < 1.0e-6);
    }
}
