// Smooths the light in the air: over its neighbours in the picture, then over time.
import package::volumetrics::shaders::bindings::{air, linear_clamp, view};

@group(2) @binding(0) var light: texture_2d<f32>;
@group(2) @binding(1) var distance_tex: texture_2d<f32>;
@group(2) @binding(2) var before: texture_2d<f32>;
@group(2) @binding(3) var smooth_out: texture_storage_2d<rgba16float, write>;

/// How many standard deviations the past may differ from the neighbourhood.
const TOLERANCE: f32 = 1.6;

@compute @workgroup_size(8, 8, 1)
fn smooth_light(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<i32>(id.xy);
    let last = vec2<i32>(air.sizes.xy) - 1;
    if any(pixel > last) {
        return;
    }
    let here = textureLoad(distance_tex, pixel, 0).rg;
    var sum = vec4<f32>(0.0);
    var squares = vec4<f32>(0.0);
    var weights = 0.0;
    // How far away the light is: every pixel has looked at other places along its way, so one alone
    // would send the search for the last picture back and forth.
    var way = 0.0;
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let at = clamp(pixel + vec2<i32>(x, y), vec2<i32>(0), last);
            let there = textureLoad(distance_tex, at, 0).rg;
            let far = abs(there.g - here.g) / max(here.g, 0.1);
            let w = exp(-f32(x * x + y * y) * 0.28) / (1.0 + 60.0 * far * far);
            let c = textureLoad(light, at, 0);
            sum += c * w;
            squares += c * c * w;
            way += there.r * w;
            weights += w;
        }
    }
    let now = sum / weights;
    let deviation = sqrt(max(squares / weights - now * now, vec4<f32>(0.0)));

    let uv = (vec2<f32>(pixel) + 0.5) / air.sizes.xy;
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
    let near = view.world_from_clip * ndc;
    let dir = normalize(near.xyz / near.w - view.world_position);
    let old_clip = air.previous_clip_from_world
        * vec4<f32>(view.world_position + dir * way / weights, 1.0);
    let old_uv = old_clip.xy / old_clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    var share = air.range.z;
    if old_clip.w <= 0.0 || any(old_uv < vec2<f32>(0.0)) || any(old_uv > vec2<f32>(1.0)) {
        share = 1.0;
    }
    let old = textureSampleLevel(before, linear_clamp, old_uv, 0.0);
    let reach = TOLERANCE * deviation + 0.05 * now + 1.0e-4;
    let kept = clamp(old, now - reach, now + reach);
    textureStore(smooth_out, pixel, mix(kept, now, share));
}
