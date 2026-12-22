//! Denoiser pass 3, one invocation per tile of 8 x 8 pixels: adds up how far this frame's rays are from
//! what the history expected. A single ray says nothing about a change of the light, a few hundred do.

import package::denoise::common::{Params, TILE, luma, sanitize, unpack_meta};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var raw_diffuse: texture_2d<f32>;
@group(0) @binding(2) var raw_specular: texture_2d<f32>;
@group(0) @binding(3) var diffuse_texture: texture_2d<f32>;
@group(0) @binding(4) var specular_texture: texture_2d<f32>;
@group(0) @binding(5) var facts_texture: texture_2d<u32>;
/// Sum of the differences (rgb) and the number of rays (a).
@group(0) @binding(6) var out_diffuse: texture_storage_2d<rgba32float, write>;
@group(0) @binding(7) var out_specular: texture_storage_2d<rgba32float, write>;
/// Sums of the squared difference and of the expected light: diffuse (rg), specular (ba).
@group(0) @binding(8) var out_spread: texture_storage_2d<rgba32float, write>;

/// Pixels that know fewer frames than this say nothing about a change of the light. The edges of boards and
/// mouldings are always among them: most of their light is that of their neighbours, and a single line of
/// them would shift the whole tile.
const LEAST_HISTORY: f32 = 3.5;

struct Sums {
    difference: vec4<f32>,
    spread: vec2<f32>,
}

fn add(sums: Sums, raw: vec4<f32>, now: vec3<f32>, history: f32) -> Sums {
    if raw.a < 0.0 || history < LEAST_HISTORY { return sums; }
    // The new ray is already in the average; undo that.
    let light = sanitize(raw.rgb);
    let difference = (light - now) * history / (history - 1.0);
    let bright = luma(difference);
    let expected = max(luma(light) - bright, 0.0);
    return Sums(
        sums.difference + vec4<f32>(difference, 1.0),
        sums.spread + vec2<f32>(bright * bright, expected),
    );
}

@compute @workgroup_size(8, 8, 1)
fn tiles(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.size);
    let corner = vec2<i32>(id.xy) * TILE;
    if any(corner >= size) { return; }
    var diffuse = Sums(vec4<f32>(0.0), vec2<f32>(0.0));
    var specular = diffuse;
    for (var i = 0; i < TILE * TILE; i++) {
        let q = corner + vec2<i32>(i % TILE, i / TILE);
        if any(q >= size) { continue; }
        let facts = unpack_meta(textureLoad(facts_texture, q, 0).x);
        diffuse = add(diffuse, textureLoad(raw_diffuse, q, 0), textureLoad(diffuse_texture, q, 0).rgb, facts.x);
        specular = add(specular, textureLoad(raw_specular, q, 0), textureLoad(specular_texture, q, 0).rgb, facts.y);
    }
    textureStore(out_diffuse, vec2<i32>(id.xy), diffuse.difference);
    textureStore(out_specular, vec2<i32>(id.xy), specular.difference);
    textureStore(out_spread, vec2<i32>(id.xy), vec4<f32>(diffuse.spread, specular.spread));
}
