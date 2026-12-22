//! Upscaler pass 2, at output resolution: builds this frame's high resolution picture from the
//! jittered internal samples and blends it into the reprojected history.
//!
//! The history is kept squeezed into 0..1 (`compress`), so filtering it cannot ring around very
//! bright spots. Its alpha is the number of samples each pixel has collected. A pixel that has none
//! yet, because its place on the picture was just uncovered, takes a smoothed picture of this frame
//! instead, less of it with every sample.

import package::upscale::common::{Params, to_ycocg, from_ycocg};

// This frame's picture: squeezed, in YCoCg (rgb), and what the transparent pass painted (a).
@group(0) @binding(0) var picture_texture: texture_2d<f32>;
// Way since last frame (xy), trust in the history there (z), thin feature (w).
@group(0) @binding(1) var path_texture: texture_2d<f32>;
@group(0) @binding(2) var history_texture: texture_2d<f32>;
// Locks on thin features (r) and the brightness around the pixel (g), both of last frame.
@group(0) @binding(3) var aux_texture: texture_2d<f32>;
@group(0) @binding(4) var linear_sampler: sampler;
@group(0) @binding(5) var out_history: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var out_aux: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(7) var<uniform> params: Params;

/// History may leave the range of its neighbourhood by this many standard deviations: when the
/// picture stands still, and when it moves by `FAST` pixels a frame or more.
const BOX_STILL: f32 = 2.5;
const BOX_MOVING: f32 = 1.25;
const FAST: f32 = 12.0;
/// How fast a lock on a thin feature fades per frame.
const LOCK_DECAY: f32 = 0.92;
/// A locked pixel of a still picture collects this many times the usual samples. A line thinner than a
/// pixel is hit in some frames only, so its light is noisier than everything around it.
const LOCKED_MEMORY: f32 = 4.0;
/// Up to this many output pixels a frame count as a still picture.
const STILL: f32 = 0.1;
/// A lock lets go when the brightness around the pixel changes by this share, from the first number on
/// and wholly at the second: a lamp went out, or a blast lights the wall. Less is noise.
const LIGHT_SAME: f32 = 0.2;
const LIGHT_CHANGED: f32 = 0.5;
/// The weight of the newest frame in the remembered brightness around a pixel.
const LIGHT_BLEND: f32 = 0.25;
/// History pulled in by the clamp this far (compressed luma) loses this much of its weight.
const CLIP_PENALTY: f32 = 12.0;
/// Lowest blend factor where something transparent was drawn.
const REACTIVE_BLEND: f32 = 0.5;
/// Samples after which a pixel no longer needs the smoothed picture. At a render scale of 0.67 a frame
/// brings about half a sample.
const GROWN_UP: f32 = 3.0;
/// The weight of the smoothed picture in a pixel without any history, in samples.
const NEW_WEIGHT: f32 = 0.5;
/// The smoothing reaches this many internal pixels along an outline, both ways together. More rounds the
/// corners of small things.
const REACH: f32 = 4.0;
/// Steps in brightness below this, as a share of the brightness and at least, are no outline.
const FLAT_SHARE: f32 = 0.125;
const FLAT_LEAST: f32 = 0.0078;

/// Polynomial fit of sinc(x) * sinc(x / 2), taking x squared. Zero from x = 2 on.
fn lanczos(x2: f32) -> f32 {
    let a = 0.4 * x2 - 1.0;
    let b = 0.25 * x2 - 1.0;
    return select((1.5625 * a * a - 0.5625) * b * b, 0.0, x2 >= 4.0);
}

/// Catmull-Rom filtered read with five bilinear taps.
fn sample_history(uv: vec2<f32>) -> vec4<f32> {
    let size = params.output_size;
    let position = uv * size;
    let center = floor(position - 0.5) + 0.5;
    let f = position - center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let uv0 = (center - 1.0) / size;
    let uv3 = (center + 2.0) / size;
    let uv12 = (center + w2 / w12) / size;
    var sum = textureSampleLevel(history_texture, linear_sampler, vec2<f32>(uv12.x, uv0.y), 0.0) * (w12.x * w0.y);
    sum += textureSampleLevel(history_texture, linear_sampler, vec2<f32>(uv0.x, uv12.y), 0.0) * (w0.x * w12.y);
    sum += textureSampleLevel(history_texture, linear_sampler, uv12, 0.0) * (w12.x * w12.y);
    sum += textureSampleLevel(history_texture, linear_sampler, vec2<f32>(uv3.x, uv12.y), 0.0) * (w3.x * w12.y);
    sum += textureSampleLevel(history_texture, linear_sampler, vec2<f32>(uv12.x, uv3.y), 0.0) * (w12.x * w3.y);
    let total = (w12.x * w0.y) + (w0.x * w12.y) + (w12.x * w12.y) + (w3.x * w12.y) + (w12.x * w3.y);
    return max(sum / total, vec4<f32>(0.0));
}

/// This frame's picture between its pixels.
fn picture_at(position: vec2<f32>) -> vec4<f32> {
    let inside = clamp(position, vec2<f32>(0.5), params.internal_size - 0.5);
    return textureSampleLevel(picture_texture, linear_sampler, inside / params.capacity, 0.0);
}

/// The same with the stairs of an outline smoothed out: a blur along the edge that runs through
/// `position`, and none where no edge is. `middle` is the picture at the place itself.
fn picture_without_stairs(position: vec2<f32>, middle: vec3<f32>) -> vec3<f32> {
    let nw = picture_at(position + vec2<f32>(-0.5, -0.5)).x;
    let ne = picture_at(position + vec2<f32>(0.5, -0.5)).x;
    let sw = picture_at(position + vec2<f32>(-0.5, 0.5)).x;
    let se = picture_at(position + vec2<f32>(0.5, 0.5)).x;
    let low = min(middle.x, min(min(nw, ne), min(sw, se)));
    let high = max(middle.x, max(max(nw, ne), max(sw, se)));

    // At right angles to the slope of the brightness. The nearer the edge comes to a row or a column of
    // pixels, the longer are its steps and the farther it has to reach.
    let along = vec2<f32>((sw + se) - (nw + ne), (nw + sw) - (ne + se));
    let calm = max((nw + ne + sw + se) * 0.25 * FLAT_SHARE, FLAT_LEAST);
    let steps = along / (min(abs(along.x), abs(along.y)) + calm);
    let line = clamp(steps, vec2<f32>(-REACH), vec2<f32>(REACH));

    let inner = 0.5 * (picture_at(position - line / 6.0).rgb + picture_at(position + line / 6.0).rgb);
    let ends = 0.5 * (picture_at(position - line * 0.5).rgb + picture_at(position + line * 0.5).rgb);
    let whole = 0.5 * (inner + ends);
    // Outside of what is seen right here the ends have run into something else.
    return select(whole, inner, whole.x < low || whole.x > high);
}

@compute @workgroup_size(8, 8, 1)
fn accumulate(@builtin(global_invocation_id) id: vec3<u32>) {
    let output_size = vec2<i32>(params.output_size);
    let po = vec2<i32>(id.xy);
    if any(po >= output_size) { return; }

    let uv = (vec2<f32>(po) + 0.5) / params.output_size;
    let input_position = uv * params.internal_size;
    let input_last = vec2<i32>(params.internal_size) - vec2<i32>(1);
    // The internal pixel i holds the scene at i + 0.5 + jitter, so the nearest one to this output
    // pixel is the one whose cell contains `input_position - jitter`.
    let sample_position = input_position - params.jitter;
    let nearest = vec2<i32>(floor(sample_position));

    // The pixel goes back the way of the sample it lies on. `prepare` has already sent the samples along
    // an outline the way of the thing in front, so the whole outline moves as one.
    let path = textureLoad(path_texture, clamp(nearest, vec2<i32>(0), input_last), 0);
    let motion = path.xy;
    let around = picture_at(sample_position);
    let reactive = around.a;
    let previous_uv = uv - motion;
    let on_screen = all(previous_uv > vec2<f32>(0.0)) && all(previous_uv < vec2<f32>(1.0));
    let usable = params.history_valid > 0.5 && on_screen;
    var history = vec4<f32>(0.0);
    // Lock (x) and brightness around the pixel (y).
    var before = vec2<f32>(0.0);
    if usable {
        history = sample_history(previous_uv);
        before = textureSampleLevel(aux_texture, linear_sampler, previous_uv, 0.0).xy;
    }
    let trust = select(0.0, path.z, usable) * (1.0 - reactive);
    let samples = history.a * trust;
    let young = 1.0 - saturate(samples / GROWN_UP);
    let speed = saturate(length(motion * params.output_size) / FAST);

    // A pixel with history only takes what lands close to its centre, which is what brings the
    // detail back. A new pixel takes whatever is around.
    let tightness = mix(1.0, params.kernel_scale, saturate(samples * 0.5));
    let tight2 = tightness * tightness;

    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var low = vec3<f32>(1.0e9);
    var high = vec3<f32>(-1.0e9);
    var box_weight = 0.0;
    for (var i = 0; i < 9; i++) {
        let tap = nearest + vec2<i32>(i % 3 - 1, i / 3 - 1);
        let q = clamp(tap, vec2<i32>(0), input_last);
        let color = textureLoad(picture_texture, q, 0).rgb;
        let delta = input_position - (vec2<f32>(tap) + 0.5 + params.jitter);
        let d2 = dot(delta, delta);
        let weight = lanczos(d2 * tight2);
        sum += color * weight;
        weight_sum += weight;
        let near = exp(-0.7 * d2);
        m1 += color * near;
        m2 += color * color * near;
        box_weight += near;
        low = min(low, color);
        high = max(high, color);
    }
    m1 /= box_weight;
    let deviation = sqrt(max(m2 / box_weight - m1 * m1, vec3<f32>(0.0)));
    // Between samples the tight kernel sees nothing; then the picture of the neighbourhood is all
    // there is, and it counts for almost nothing.
    let covered = weight_sum > 0.02;
    var current = select(m1, clamp(sum / max(weight_sum, 0.02), low, high), covered);
    var gain = select(0.02, min(weight_sum, 1.2), covered);
    if young > 0.0 {
        current = mix(current, picture_without_stairs(sample_position, around.rgb), young);
        gain = max(gain, NEW_WEIGHT * young);
    }

    let light_before = select(m1.x, before.y, trust > 0.0);
    let light_change = abs(m1.x - light_before) / max(max(m1.x, light_before), 0.02);
    let same_light = 1.0 - smoothstep(LIGHT_SAME, LIGHT_CHANGED, light_change);
    let lock = saturate(max(path.w, before.x * LOCK_DECAY) * trust) * same_light;
    var result = current;
    var collected = gain;
    if samples > 0.0 {
        let old = to_ycocg(history.rgb);
        let reach = deviation * mix(BOX_STILL, BOX_MOVING, speed);
        let clamped = clamp(old, max(low, m1 - reach), min(high, m1 + reach));
        let pulled = abs(old.x - clamped.x) * (1.0 - lock);
        let kept = mix(clamped, old, lock);

        let still = length(motion * params.output_size) < STILL;
        let memory = params.max_accumulation * select(1.0, mix(1.0, LOCKED_MEMORY, lock), still);
        let limit = mix(memory, params.max_accumulation_moving, speed);
        let trusted = min(samples * exp(-pulled * CLIP_PENALTY), limit);
        // With enough history the samples go in with their signed weights: the negative ones, from
        // a pixel or two away, are what keeps the picture sharp. On a new outline they would only
        // bring its stairs back.
        let signed = (kept * trusted + sum) / max(trusted + weight_sum, 0.5);
        let blend = max(gain / (trusted + gain), reactive * REACTIVE_BLEND);
        let settled = saturate((trusted - 1.0) * (1.0 - young)) * (1.0 - reactive);
        result = mix(mix(kept, current, blend), signed, settled);
        collected = mix(trusted + gain, trusted + weight_sum, settled);
    }

    textureStore(out_history, po, vec4<f32>(max(from_ycocg(result), vec3<f32>(0.0)), collected));
    textureStore(out_aux, po, vec4<f32>(lock, mix(light_before, m1.x, LIGHT_BLEND), 0.0, 0.0));
}
