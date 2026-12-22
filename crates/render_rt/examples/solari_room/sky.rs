//! A procedural sky as a cube map, for the light that comes in through the window.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use half::f16;

const FACE_SIZE: u32 = 32;
const ZENITH: Vec3 = Vec3::new(0.18, 0.38, 1.0);
const HORIZON: Vec3 = Vec3::new(0.80, 0.90, 1.0);
const GROUND: Vec3 = Vec3::new(0.25, 0.22, 0.18);

fn sky_color(direction: Vec3) -> Vec3 {
    if direction.y >= 0.0 {
        HORIZON.lerp(ZENITH, direction.y.powf(0.6))
    } else {
        GROUND
    }
}

/// Direction through the middle of a texel of a cube map face, in the usual face order
/// +X, -X, +Y, -Y, +Z, -Z.
fn face_direction(face: u32, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

pub fn cube_map() -> Image {
    let mut data = Vec::new();
    for face in 0..6 {
        for y in 0..FACE_SIZE {
            for x in 0..FACE_SIZE {
                let u = (x as f32 + 0.5) / FACE_SIZE as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / FACE_SIZE as f32 * 2.0 - 1.0;
                let color = sky_color(face_direction(face, u, v));
                for channel in [color.x, color.y, color.z, 1.0] {
                    data.extend_from_slice(&f16::from_f32(channel).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: FACE_SIZE,
            height: FACE_SIZE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}
