//! The baked light as textures for the shaders.

use super::probes::{FACE, LEVELS};
use super::{Baked, RoomLight};
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    TextureViewDimension,
};

/// Three colours that share one exponent, the way the graphics card stores them.
pub fn rgb9e5(color: Vec3) -> u32 {
    const MAX: f32 = 65408.0;
    let c = color.clamp(Vec3::ZERO, Vec3::splat(MAX));
    let largest = c.max_element();
    if largest < 1e-9 {
        return 0;
    }
    let mut exponent = (largest.log2().floor() as i32).max(-16) + 16;
    let mut scale = 2f32.powi(exponent - 24);
    if (largest / scale + 0.5).floor() >= 512.0 {
        exponent += 1;
        scale *= 2.0;
    }
    let m = (c / scale + 0.5).floor().as_uvec3().min(UVec3::splat(511));
    m.x | m.y << 9 | m.z << 18 | (exponent as u32) << 27
}

pub fn from_rgb9e5(bits: u32) -> Vec3 {
    let scale = 2f32.powi((bits >> 27) as i32 - 24);
    UVec3::new(bits & 511, bits >> 9 & 511, bits >> 18 & 511).as_vec3() * scale
}

fn smooth_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor::linear())
}

fn texture_3d(size: UVec3, format: TextureFormat, data: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: size.z,
        },
        TextureDimension::D3,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = smooth_sampler();
    image
}

/// An array of cube maps from their faces, each with all its levels.
fn cube_maps(faces: &[&[Vec3]]) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: FACE as u32,
            height: FACE as u32,
            depth_or_array_layers: faces.len() as u32,
        },
        TextureDimension::D2,
        TextureFormat::Rgb9e5Ufloat,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = LEVELS as u32;
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::CubeArray),
        ..default()
    });
    image.sampler = smooth_sampler();
    image.data = Some(
        faces
            .iter()
            .flat_map(|face| face.iter().flat_map(|c| rgb9e5(*c).to_le_bytes()))
            .collect(),
    );
    image
}

/// The textures of a room, before the renderer has them. Packing the colours takes longer than a
/// frame may, so it is part of the work in the background.
pub struct Pictures {
    light: Image,
    reach: Image,
    probes: Image,
    places: Vec<Vec3>,
    min: Vec3,
    cell: Vec3,
    size: UVec3,
}

impl Pictures {
    /// Hands them to the renderer.
    pub fn upload(self, images: &mut Assets<Image>) -> RoomLight {
        RoomLight {
            light: images.add(self.light),
            reach: images.add(self.reach),
            probes: images.add(self.probes),
            places: self.places,
            min: self.min,
            cell: self.cell,
            size: self.size,
        }
    }
}

/// The light of a room in the formats of the graphics card.
pub fn pack(baked: &Baked) -> Pictures {
    let v = &baked.volume;
    // Three slabs along z for the axes, each with the positive sides first in y.
    let atlas = v.size * UVec3::new(1, 2, 3);
    let mut light = vec![0u32; (atlas.x * atlas.y * atlas.z) as usize];
    for (index, faces) in v.light.iter().enumerate() {
        let c = v.coordinate(index);
        for (face, color) in faces.iter().enumerate() {
            let (axis, negative) = (face as u32 / 2, face as u32 % 2);
            let (y, z) = (c.y + negative * v.size.y, c.z + axis * v.size.z);
            light[(c.x + atlas.x * (y + atlas.y * z)) as usize] = rgb9e5(*color);
        }
    }
    let reach: Vec<[u32; 2]> = v
        .reach
        .iter()
        .zip(&v.solid)
        .map(|(r, solid)| {
            [
                u32::from_le_bytes([r[0], r[1], r[2], r[3]]),
                u32::from_le_bytes([r[4], r[5], u8::from(*solid), 0]),
            ]
        })
        .collect();
    let faces: Vec<&[Vec3]> = baked
        .probes
        .iter()
        .flat_map(|p| p.faces.iter().map(Vec::as_slice))
        .collect();
    Pictures {
        light: texture_3d(
            atlas,
            TextureFormat::Rgb9e5Ufloat,
            bytemuck::cast_slice(&light).to_vec(),
        ),
        reach: texture_3d(
            v.size,
            TextureFormat::Rg32Uint,
            bytemuck::cast_slice(&reach).to_vec(),
        ),
        probes: cube_maps(&faces),
        places: baked.probes.iter().map(|p| p.position).collect(),
        min: v.min,
        cell: v.cell,
        size: v.size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_exponent_colours_survive() {
        for color in [
            Vec3::ZERO,
            Vec3::ONE,
            Vec3::new(0.001, 0.5, 12.0),
            Vec3::new(8000.0, 6500.0, 4000.0),
            Vec3::splat(511.6),
        ] {
            let back = from_rgb9e5(rgb9e5(color));
            // Steps are 1/512 of the largest channel.
            assert!(
                (back - color).abs().max_element() <= color.max_element() / 500.0,
                "{color} came back as {back}"
            );
        }
        assert!(from_rgb9e5(rgb9e5(Vec3::splat(1e9))).x > 60_000.0);
        assert_eq!(rgb9e5(Vec3::new(-1.0, f32::NAN, 0.0)), 0);
    }
}
