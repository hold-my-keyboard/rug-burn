//! Denoiser pass 4, one pixel per tile: decides where the light has really changed, and by how much. The
//! history is shifted by that amount, so a muzzle flash or a lamp going out shows at once, without
//! losing the detail that is already there.

import package::denoise::common::{Params, TILE, luma};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var diffuse_tiles: texture_2d<f32>;
@group(0) @binding(2) var specular_tiles: texture_2d<f32>;
@group(0) @binding(3) var spread_tiles: texture_2d<f32>;
/// Light to add (rgb) and how sure that is, 0 to 1 (a). The light is already scaled by it.
@group(0) @binding(4) var out_diffuse: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var out_specular: texture_storage_2d<rgba16float, write>;

/// How many times larger than its own uncertainty a change must be.
const SURE_FROM: f32 = 3.5;
const SURE_TO: f32 = 6.0;
/// Smallest and full change of the brightness.
const VISIBLE_FROM: f32 = 0.05;
const VISIBLE_TO: f32 = 0.2;

fn judge(sums: vec4<f32>, spread: vec2<f32>) -> vec4<f32> {
    let n = sums.a;
    if n < 24.0 { return vec4<f32>(0.0); }
    let shift = sums.rgb / n;
    let mean = luma(shift);
    let expected = spread.y / n;
    let variance = max(spread.x / n - mean * mean, 0.0);
    let uncertainty = sqrt(variance / n) + 1.0e-6;
    let relative = abs(mean) / max(max(expected, expected + mean), 1.0e-5);
    let sure = smoothstep(SURE_FROM, SURE_TO, abs(mean) / uncertainty)
        * smoothstep(VISIBLE_FROM, VISIBLE_TO, relative);
    return vec4<f32>(shift * sure, sure);
}

@compute @workgroup_size(8, 8, 1)
fn change(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = (vec2<i32>(params.size) + vec2<i32>(TILE - 1)) / TILE;
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }
    var diffuse = vec4<f32>(0.0);
    var specular = vec4<f32>(0.0);
    var spread = vec4<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let q = p + vec2<i32>(i % 3 - 1, i / 3 - 1);
        if any(q < vec2<i32>(0)) || any(q >= size) { continue; }
        diffuse += textureLoad(diffuse_tiles, q, 0);
        specular += textureLoad(specular_tiles, q, 0);
        spread += textureLoad(spread_tiles, q, 0);
    }
    // A strong change of one tile counts alone, a weak one needs its neighbours to agree.
    let own = textureLoad(spread_tiles, p, 0);
    let near_d = judge(textureLoad(diffuse_tiles, p, 0), own.xy);
    let near_s = judge(textureLoad(specular_tiles, p, 0), own.zw);
    let wide_d = judge(diffuse, spread.xy);
    let wide_s = judge(specular, spread.zw);
    textureStore(out_diffuse, p, select(wide_d, near_d, near_d.a >= wide_d.a));
    textureStore(out_specular, p, select(wide_s, near_s, near_s.a >= wide_s.a));
}
