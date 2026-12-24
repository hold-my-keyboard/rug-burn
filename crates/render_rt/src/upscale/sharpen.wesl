//! Upscaler pass 3, at the resolution of the screen: contrast adaptive sharpening of the accumulated
//! picture into the view target. The sharpening lobe is limited by the neighbours, so it cannot ring.
//!
//! A picture of a lower resolution than the screen's is stretched instead.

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

/// Weights of the four pixels around a place that lies `f` behind the second one, after Catmull and Rom.
fn cubic(f: f32) -> vec4<f32> {
    let f2 = f * f;
    let f3 = f2 * f;
    return vec4<f32>(-0.5 * f3 + f2 - 0.5 * f, 1.5 * f3 - 2.5 * f2 + 1.0, -1.5 * f3 + 2.0 * f2 + 0.5 * f, 0.5 * f3 - 0.5 * f2);
}

/// The picture between its pixels. It stays within the four nearest ones, so no outline gets a halo.
fn between(position: vec2<f32>, last: vec2<i32>) -> vec3<f32> {
    let base = floor(position - 0.5);
    let f = position - 0.5 - base;
    var across = cubic(f.x);
    var down = cubic(f.y);
    var sum = vec3<f32>(0.0);
    var low = vec3<f32>(1.0);
    var high = vec3<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let place = clamp(vec2<i32>(base) + vec2<i32>(x, y) - 1, vec2<i32>(0), last);
            let c = textureLoad(source, place, 0).rgb;
            sum += c * across[x] * down[y];
            if (x == 1 || x == 2) && (y == 1 || y == 2) {
                low = min(low, c);
                high = max(high, c);
            }
        }
    }
    return clamp(sum, low, high);
}

@compute @workgroup_size(8, 8, 1)
fn sharpen(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(params.screen_size)) { return; }
    let last = vec2<i32>(params.output_size) - vec2<i32>(1);
    if any(params.screen_size != params.output_size) {
        let position = (vec2<f32>(p) + 0.5) * params.output_size / params.screen_size;
        textureStore(destination, p, vec4<f32>(expand(between(position, last)), 1.0));
        return;
    }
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
