//! What a surface hands to the shader. Mirrors `ToyUniform` in `toy.rs`; read the units there.

import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d, bindless_textures_3d};
import bevy_pbr::render::mesh_bindings::mesh;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_render::globals::Globals;

/// Time. The prepass has it in another place than the main pass.
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;
@else
@group(0) @binding(11) var<uniform> globals: Globals;

struct Toy {
    tint: vec4<f32>,
    accent: vec4<f32>,
    ids: vec4<u32>,
    base: vec4<f32>,
    variation: vec4<f32>,
    micro: vec4<f32>,
    edges: vec4<f32>,
    marks: vec4<f32>,
    optics: vec4<f32>,
    paint: vec4<f32>,
    body: vec4<f32>,
    sun: vec4<f32>,
    maps: vec4<f32>,
    decals: array<vec4<f32>, 12>,
}

const TEXTURED: u32 = 1u;
const WORLD_SPACE: u32 = 2u;
const STICKERS: u32 = 4u;
const TWO_SIDED: u32 = 8u;

/// Cells along an edge of the noise picture, after which it repeats, and its texels. See `noise.rs`.
const NOISE_CELLS: f32 = 16.0;
const NOISE_TEXELS: f32 = 128.0;

@if(BINDLESS) {
struct ToyIndices {
    toy: u32,
    albedo: u32,
    detail_sampler: u32,
    normal: u32,
    orm: u32,
    height: u32,
    stickers: u32,
    sticker_sampler: u32,
    noise: u32,
    noise_sampler: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage> toy_indices: array<ToyIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var<storage> toys: array<Toy>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> only_toy: Toy;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var albedo_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var detail_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var normal_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var orm_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var height_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var sticker_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var sticker_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var noise_sampler: sampler;
}

/// Where the material of a mesh instance sits in the arrays above.
fn slot_of(instance: u32) -> u32 {
    return mesh[instance].material_and_lightmap_bind_group_slot & 0xffffu;
}

fn toy_at(slot: u32) -> Toy {
    @if(BINDLESS)
    return toys[toy_indices[slot].toy];
    @else
    return only_toy;
}

/// How much finer than the pixel grid to look: the upscaler asks for sharper detail than one frame
/// can hold.
fn sharpen() -> f32 {
    return exp2(view.mip_bias);
}

/// Smooth noise like `noise::noise3`, about -1..1, cell size 1, looked up in a picture. Only for cells much
/// larger than a pixel: with small ones every pixel reads another corner of the picture, and that takes
/// longer than to work the noise out.
fn noise_at(slot: u32, p: vec3<f32>) -> f32 {
    // A texel holds the noise at a corner of the grid, and its middle is half a texel further.
    let at = p / NOISE_CELLS + 0.5 / NOISE_TEXELS;
    @if(BINDLESS)
    return textureSampleLevel(bindless_textures_3d[toy_indices[slot].noise], bindless_samplers_filtering[toy_indices[slot].noise_sampler], at, 0.0).r;
    @else
    return textureSampleLevel(noise_texture, noise_sampler, at, 0.0).r;
}

fn albedo_at(slot: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let k = sharpen();
    @if(BINDLESS)
    return textureSampleGrad(bindless_textures_2d[toy_indices[slot].albedo], bindless_samplers_filtering[toy_indices[slot].detail_sampler], uv, dx * k, dy * k);
    @else
    return textureSampleGrad(albedo_texture, detail_sampler, uv, dx * k, dy * k);
}

/// Texels along one edge of the colour texture.
fn albedo_size(slot: u32) -> f32 {
    @if(BINDLESS)
    return f32(textureDimensions(bindless_textures_2d[toy_indices[slot].albedo]).x);
    @else
    return f32(textureDimensions(albedo_texture).x);
}

fn normal_at(slot: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let k = sharpen();
    @if(BINDLESS)
    return textureSampleGrad(bindless_textures_2d[toy_indices[slot].normal], bindless_samplers_filtering[toy_indices[slot].detail_sampler], uv, dx * k, dy * k).xy;
    @else
    return textureSampleGrad(normal_texture, detail_sampler, uv, dx * k, dy * k).xy;
}

fn orm_at(slot: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let k = sharpen();
    @if(BINDLESS)
    return textureSampleGrad(bindless_textures_2d[toy_indices[slot].orm], bindless_samplers_filtering[toy_indices[slot].detail_sampler], uv, dx * k, dy * k).rgb;
    @else
    return textureSampleGrad(orm_texture, detail_sampler, uv, dx * k, dy * k).rgb;
}

fn height_at(slot: u32, uv: vec2<f32>, lod: f32) -> f32 {
    @if(BINDLESS)
    return textureSampleLevel(bindless_textures_2d[toy_indices[slot].height], bindless_samplers_filtering[toy_indices[slot].detail_sampler], uv, lod).r;
    @else
    return textureSampleLevel(height_texture, detail_sampler, uv, lod).r;
}

fn height_size(slot: u32) -> f32 {
    @if(BINDLESS)
    return f32(textureDimensions(bindless_textures_2d[toy_indices[slot].height]).x);
    @else
    return f32(textureDimensions(height_texture).x);
}

/// Distance to the outline of a sticker, 0.5 on the outline, more inside.
fn sticker_at(slot: u32, uv: vec2<f32>, lod: f32) -> f32 {
    @if(BINDLESS)
    return textureSampleLevel(bindless_textures_2d[toy_indices[slot].stickers], bindless_samplers_filtering[toy_indices[slot].sticker_sampler], uv, lod).r;
    @else
    return textureSampleLevel(sticker_texture, sticker_sampler, uv, lod).r;
}
