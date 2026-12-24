//! Smooth noise as a picture.
//!
//! Where dust lies thicker, the years of a tree, what sun and feet did to a floor: all of that starts from
//! smooth noise. To work it out for every pixel of every surface was half the price of drawing them. So what
//! changes slowly is worked out once at start, for a cube that repeats, and the shader looks it up:
//! `noise_at` in `bindings.wesl`.
//!
//! **Not for fine structure.** Grains and fibres are about as large as a pixel, so each pixel reads another
//! corner of the cube, none of it is in the cache, and it takes longer than `noise3` in `noise.wesl`.

use asset_gen::textures::noise::Rng;
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{ComputeTaskPool, TaskPool};
use half::f16;

/// The picture. Every surface holds the same one.
pub const NOISE: Handle<Image> = uuid_handle!("3f0e1c52-8d4b-4a76-9c15-6be2a7d41f08");
/// Cells along an edge of the cube. Mirrored by `NOISE_CELLS` in `bindings.wesl`.
const CELLS: usize = 16;
/// Texels along an edge of a cell. In between the graphics card draws straight lines.
const TEXELS_PER_CELL: usize = 8;
/// Mirrored by `NOISE_TEXELS`.
const SIZE: usize = CELLS * TEXELS_PER_CELL;
/// Brings the noise to about -1..1, like `NOISE_GAIN` in `noise.wesl`.
const GAIN: f32 = 1.6;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut images: ResMut<Assets<Image>>| {
        images
            .insert(&NOISE, picture())
            .expect("a fixed handle is always valid");
    });
}

/// A grid with a random slope at every corner, so that no squares show through. It repeats after [`CELLS`].
struct Grid(Vec<Vec3>);

impl Grid {
    fn new() -> Self {
        let mut rng = Rng::new(71);
        let mut lean = || rng.range(-1.0, 1.0);
        Self(
            (0..CELLS.pow(3))
                .map(|_| Vec3::new(lean(), lean(), lean()))
                .collect(),
        )
    }

    fn lean(&self, corner: IVec3) -> Vec3 {
        let [x, y, z] = corner
            .to_array()
            .map(|i| i.rem_euclid(CELLS as i32) as usize);
        self.0[x + CELLS * (y + CELLS * z)]
    }

    /// The noise at `p`, in cells: the same as `noise3` in `noise.wesl`.
    fn at(&self, p: Vec3) -> f32 {
        let cell = p.floor();
        let f = p - cell;
        // How much the far corner counts along each axis.
        let far = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let corners = (0..8).map(|corner| {
            let step = IVec3::new(corner & 1, (corner >> 1) & 1, corner >> 2);
            let share = Vec3::select(step.cmpeq(IVec3::ONE), far, 1.0 - far);
            let lean = self.lean(cell.as_ivec3() + step);
            share.element_product() * lean.dot(f - step.as_vec3())
        });
        corners.sum::<f32>() * GAIN
    }
}

fn picture() -> Image {
    let grid = Grid::new();
    let mut texels = vec![0u16; SIZE.pow(3)];
    ComputeTaskPool::get_or_init(TaskPool::new).scope(|scope| {
        for (z, slice) in texels.chunks_mut(SIZE * SIZE).enumerate() {
            let grid = &grid;
            scope.spawn(async move {
                for (i, texel) in slice.iter_mut().enumerate() {
                    let at = UVec3::new((i % SIZE) as u32, (i / SIZE) as u32, z as u32);
                    let noise = grid.at(at.as_vec3() / TEXELS_PER_CELL as f32);
                    *texel = f16::from_f32(noise).to_bits();
                }
            });
        }
    });
    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: SIZE as u32,
        },
        TextureDimension::D3,
        bytemuck::cast_slice(&texels).to_vec(),
        TextureFormat::R16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some places all over the cube.
    fn places() -> impl Iterator<Item = Vec3> {
        let mut rng = Rng::new(5);
        std::iter::repeat_with(move || {
            Vec3::new(
                rng.range(0.0, CELLS as f32),
                rng.range(0.0, CELLS as f32),
                rng.range(0.0, CELLS as f32),
            )
        })
        .take(400)
    }

    #[test]
    fn the_noise_repeats_without_a_seam() {
        let grid = Grid::new();
        for p in places() {
            let around = p + Vec3::new(CELLS as f32, -(CELLS as f32), 0.0);
            assert!((grid.at(p) - grid.at(around)).abs() < 1e-3);
        }
        let edge = Vec3::new(0.0, 3.4, 7.7);
        let other_edge = edge + Vec3::X * (CELLS as f32 - 1e-4);
        assert!((grid.at(edge) - grid.at(other_edge)).abs() < 1e-3);
    }

    #[test]
    fn the_noise_is_smooth() {
        let grid = Grid::new();
        for p in places() {
            // A straight line between two texels stays close to it.
            let step = Vec3::X / TEXELS_PER_CELL as f32;
            let middle = grid.at(p + 0.5 * step);
            let line = 0.5 * (grid.at(p) + grid.at(p + step));
            assert!((middle - line).abs() < 0.03, "{p}: {middle} {line}");
        }
    }

    #[test]
    fn the_noise_fills_its_range() {
        let grid = Grid::new();
        let values: Vec<f32> = places().map(|p| grid.at(p)).collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let most = values.iter().fold(0.0f32, |most, v| most.max(v.abs()));
        assert!(mean.abs() < 0.06, "{mean}");
        assert!((0.7..1.6).contains(&most), "{most}");
    }

    #[test]
    fn the_shader_knows_the_size_of_the_picture() {
        let shader = include_str!("bindings.wesl");
        assert!(shader.contains(&format!("const NOISE_CELLS: f32 = {CELLS}.0;")));
        assert!(shader.contains(&format!("const NOISE_TEXELS: f32 = {SIZE}.0;")));
        let real = include_str!("noise.wesl");
        assert!(real.contains(&format!("const NOISE_GAIN: f32 = {GAIN};")));
    }
}
