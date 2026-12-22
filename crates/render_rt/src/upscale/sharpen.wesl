//! Upscaler pass 3, at output resolution: contrast adaptive sharpening of the accumulated picture
//! into the view target. The sharpening lobe is limited by the neighbours, so it cannot ring.

import package::upscale::common::{Params, expand};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var destination: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var<uniform> params: Params;

/// Strongest negative lobe, as in AMD's RCAS.
const LOBE_LIMIT: f32 = 0.1875;
/// Samples a pixel must have collected before it is sharpened, from none to all of it. Before that,
/// sharpening mostly brings out the steps of the small picture.
const SETTLED_FROM: f32 = 1.0;
const SETTLED_TO: f32 = 8.0;

@compute @workgroup_size(8, 8, 1)
fn sharpen(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.output_size);
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }
    let last = size - vec2<i32>(1);
    let middle = textureLoad(source, p, 0);
    let e = middle.rgb;
    let settled = smoothstep(SETTLED_FROM, SETTLED_TO, middle.a);
    if params.sharpness <= 0.0 {
        textureStore(destination, p, vec4<f32>(expand(e), 1.0));
        return;
    }

    let b = textureLoad(source, clamp(p + vec2<i32>(0, -1), vec2<i32>(0), last), 0).rgb;
    let d = textureLoad(source, clamp(p + vec2<i32>(-1, 0), vec2<i32>(0), last), 0).rgb;
    let f = textureLoad(source, clamp(p + vec2<i32>(1, 0), vec2<i32>(0), last), 0).rgb;
    let h = textureLoad(source, clamp(p + vec2<i32>(0, 1), vec2<i32>(0), last), 0).rgb;

    let low = min(min(b, d), min(f, h));
    let high = max(max(b, d), max(f, h));
    // How far the lobe may go before the result leaves the range of the neighbours.
    let hit_low = low / (4.0 * high + 1.0e-4);
    let hit_high = (1.0 - high) / (4.0 * low - 4.0001);
    let lobe_rgb = max(-hit_low, hit_high);
    let lobe_limit = max(lobe_rgb.r, max(lobe_rgb.g, lobe_rgb.b));
    let lobe = max(-LOBE_LIMIT, min(lobe_limit, 0.0)) * saturate(params.sharpness) * settled;
    let sharpened = ((b + d + f + h) * lobe + e) / (4.0 * lobe + 1.0);
    textureStore(destination, p, vec4<f32>(expand(clamp(sharpened, vec3<f32>(0.0), vec3<f32>(0.9999))), 1.0));
}
