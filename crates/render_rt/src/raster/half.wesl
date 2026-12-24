// Takes the noise out of light worked out at half resolution:
//
// 1. `settle`: follows every point back to the last frame and averages over time.
// 2. `blur`: blends neighbours that lie on the same surface, wider where there is little history.
//
// `raise` in `room_lighting.wesl` then gives every pixel the light of the half pixels on its own surface.
//
// With TRACED there are three signals (near light, reflections, shadows), otherwise only the first.

import package::raster::past::{came_out, neighbour, octahedral_normal, PLACES, same_surface};

struct Step {
    /// Internal resolution of this frame and the last.
    internal: vec2<f32>,
    previous_internal: vec2<f32>,
    /// Distance between the samples of a blur step.
    stride: i32,
    /// 1 when the last frame can be used.
    history: f32,
    /// 0 shows the raw light, noise and all.
    clean: u32,
    /// Light that comes out white in the picture, in nits.
    white: f32,
    /// How far the camera has moved since the last frame.
    travelled: f32,
}

@group(0) @binding(0) var<uniform> step: Step;
@group(0) @binding(1) var guide: texture_2d<f32>;
@group(0) @binding(2) var guide_before: texture_2d<f32>;
@group(0) @binding(3) var guide_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var motion: texture_2d<f32>;
@group(0) @binding(5) var near_in: texture_2d<f32>;
@group(0) @binding(6) var near_before: texture_2d<f32>;
@group(0) @binding(7) var near_out: texture_storage_2d<rgba16float, write>;
@if(TRACED) {
@group(0) @binding(8) var mirror_in: texture_2d<f32>;
@group(0) @binding(9) var mirror_before: texture_2d<f32>;
@group(0) @binding(10) var mirror_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(11) var shadow_in: texture_2d<f32>;
@group(0) @binding(12) var shadow_before: texture_2d<f32>;
@group(0) @binding(13) var shadow_out: texture_storage_2d<rgba16float, write>;
}

/// Frames that are counted, and of those the ones that are averaged when nothing moves.
const LONGEST_HISTORY = 40.0;
const LONGEST_NEAR_HISTORY = 24.0;
/// Shadows of moving cars must not drag behind.
const LONGEST_SHADOW_HISTORY = 10.0;
/// The picture in a mirror moves with the eye, the sheen on something rough hardly does.
const LONGEST_MIRROR_HISTORY = 14.0;
const LONGEST_SHEEN_HISTORY = 40.0;
const SHORTEST_SHEEN_HISTORY = 8.0;
/// The most light a ray brings home, relative to white, see `hybrid/trace.wesl`.
const BRIGHTEST_NEAR = 4.0;
const BRIGHTEST_SHEEN = 8.0;
/// Frames after which a surface is no longer fresh. What a car has just uncovered has had a single ray per
/// pixel and would be a floor full of blotches, so the fresher it is, the farther the blur reaches.
const FRESH = 20.0;
/// A sheen, and the glow of something small, are smooth light that few rays find. The second blur gathers
/// them from up to this many times as far away, or they would hang over the surface like wisps of fog.
const WIDER = 3.0;
/// Light from near by that is as bright as this, relative to white, comes from something that glows.
const GLOWS = 0.2;
/// How many standard errors a mean of a few rays may be off by bad luck.
const BAD_LUCK = 1.5;

fn half_size(internal: vec2<f32>) -> vec2<i32> {
    return vec2<i32>((internal + 1.0) * 0.5);
}

struct Limits {
    low: vec4<f32>,
    high: vec4<f32>,
}

/// Where the values around a pixel lie, for throwing out history that does not fit any more.
///
/// One ray in twenty may be the one that finds the sunny spot. The rays around a pixel often all miss it,
/// and then agree on the dark. Cut down to what they say, the light would come and go. So the `past`
/// average also may differ from theirs by as much as so few rays can be wrong: `most` is the brightest
/// thing a ray can bring home, or 0 where rays are never that uncertain.
fn limits(picture: texture_2d<f32>, at: vec2<i32>, width: f32, past: vec4<f32>, most: vec4<f32>) -> Limits {
    let last = half_size(step.internal) - 1;
    // Where the blocks take turns, a square that stands on its corner finds 25 that had theirs.
    let own = textureLoad(picture, at, 0).a >= 0.0;
    let taking_turns = !own || textureLoad(picture, min(at + vec2(1, 0), last), 0).a < 0.0;
    let middle = at + vec2(i32(!own), 0);
    var sum = vec4(0.0);
    var squares = vec4(0.0);
    var count = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let offset = select(vec2(x, y), vec2(x + y, x - y), taking_turns);
            let v = textureLoad(picture, clamp(middle + offset, vec2(0), last), 0);
            if v.a < 0.0 { continue; }
            sum += v;
            squares += v * v;
            count += 1.0;
        }
    }
    let mean = sum / max(count, 1.0);
    let deviation = sqrt(max(squares / max(count, 1.0) - mean * mean, vec4(0.0)));
    let luck = sqrt(max(past * (most - past), vec4(0.0)) / max(count, 1.0));
    let spread = max(deviation * width, luck * BAD_LUCK);
    return Limits(mean - spread, mean + spread);
}

/// What the ray of a pixel found. Without one of its own it takes what its neighbours on the same surface
/// have.
fn found(picture: texture_2d<f32>, at: vec2<i32>, here: vec4<f32>) -> vec4<f32> {
    let own = textureLoad(picture, at, 0);
    if own.a >= 0.0 { return own; }
    let last = half_size(step.internal) - 1;
    let normal = octahedral_normal(here.yz);
    var sum = vec4(0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let way = (i & 1) * 2 - 1;
        let there = clamp(at + select(vec2(0, way), vec2(way, 0), i < 2), vec2(0), last);
        let v = textureLoad(picture, there, 0);
        if v.a < 0.0 { continue; }
        let weight = alike(here, textureLoad(guide, there, 0), normal, 1.0) + 1e-4;
        sum += v * weight;
        total += weight;
    }
    return select(vec4(0.0), sum / max(total, 1e-4), total > 0.0);
}

@compute @workgroup_size(8, 8, 1)
fn settle(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let size = half_size(step.internal);
    if any(at >= size) { return; }
    let here = textureLoad(guide, at, 0);
    let near = found(near_in, at, here);
    @if(TRACED) let mirror = found(mirror_in, at, here);
    @if(TRACED) let shadow = textureLoad(shadow_in, at, 0);
    if here.x <= 0.0 {
        textureStore(guide_out, at, vec4(0.0));
        textureStore(near_out, at, near);
        @if(TRACED) {
            textureStore(mirror_out, at, vec4(0.0));
            textureStore(shadow_out, at, vec4(1.0));
        }
        return;
    }
    let uv = (vec2<f32>(at) + 0.5) / vec2<f32>(size);
    let moved = textureLoad(motion, vec2<i32>(uv * step.internal), 0).xy;
    let before_size = half_size(step.previous_internal);
    let place = (uv - moved) * vec2<f32>(before_size) - 0.5;
    let base = floor(place);
    let part = place - base;
    let normal = octahedral_normal(here.yz);
    var total = 0.0;
    var age = 0.0;
    var plain = 0.0;
    var near_past = vec4(0.0);
    @if(TRACED) var mirror_past = vec4(0.0);
    @if(TRACED) var shadow_past = vec4(0.0);
    if step.history > 0.0 {
        for (var i = 0; i < PLACES; i++) {
            if i == 4 && total >= 0.01 { break; }
            let corner = neighbour(i);
            let there = vec2<i32>(base) + corner;
            if any(there < vec2(0)) || any(there >= before_size) { continue; }
            let old = textureLoad(guide_before, there, 0);
            if !same_surface(old, here.x, normal) { continue; }
            let blend = mix(1.0 - part, part, vec2<f32>(corner));
            let weight = select(1.0, blend.x * blend.y + 0.001, i < 4);
            total += weight;
            age += abs(old.w) * weight;
            plain -= sign(old.w) * weight;
            near_past += textureLoad(near_before, there, 0) * weight;
            @if(TRACED) mirror_past += textureLoad(mirror_before, there, 0) * weight;
            @if(TRACED) shadow_past += textureLoad(shadow_before, there, 0) * weight;
        }
    }
    if total < 0.01 {
        let there = vec2<i32>(round(place));
        let inside = step.history > 0.0 && all(there >= vec2(0)) && all(there < before_size);
        let special = inside && came_out(textureLoad(guide_before, there, 0).x, here.x);
        textureStore(guide_out, at, vec4(here.xyz, select(-1.0, 1.0, special)));
        textureStore(near_out, at, near);
        @if(TRACED) {
            textureStore(mirror_out, at, mirror);
            textureStore(shadow_out, at, shadow);
        }
        return;
    }
    age = min(age / total + 1.0, LONGEST_HISTORY);
    near_past /= total;
    let near_limits = limits(near_in, at, 2.0, near_past, vec4(vec3(BRIGHTEST_NEAR * step.white), 1.0));
    let near_kept = clamp(near_past, near_limits.low, near_limits.high);
    textureStore(near_out, at, mix(near_kept, near, 1.0 / min(age, LONGEST_NEAR_HISTORY)));
    @if(TRACED) {
        // The rougher the surface, the wider the cone it gathers light from. Until the eye has moved by
        // that angle, the sheen stays about the same and can be averaged.
        let blurry = smoothstep(0.03, 0.3, shadow.b);
        let cone = shadow.b * shadow.b;
        let sheen = clamp(cone * here.x / max(step.travelled, 1e-4), SHORTEST_SHEEN_HISTORY, LONGEST_SHEEN_HISTORY);
        let mirror_age = min(age, mix(LONGEST_MIRROR_HISTORY, sheen, blurry));
        mirror_past /= total;
        let mirror_limits = limits(mirror_in, at, 1.6, mirror_past, vec4(vec3(BRIGHTEST_SHEEN * step.white), 1.0) * blurry);
        let mirror_kept = clamp(mirror_past, mirror_limits.low, mirror_limits.high);
        textureStore(mirror_out, at, mix(mirror_kept, mirror, 1.0 / mirror_age));
        shadow_past /= total;
        let shadow_limits = limits(shadow_in, at, 0.9, shadow_past, vec4(0.0));
        let shadow_kept = clamp(shadow_past, shadow_limits.low, shadow_limits.high);
        textureStore(shadow_out, at, mix(shadow_kept, shadow, 1.0 / min(age, LONGEST_SHADOW_HISTORY)));
    }
    textureStore(guide_out, at, vec4(here.xyz, select(age, -age, plain > 0.0)));
}

/// How much two half pixels belong to the same surface.
fn alike(a: vec4<f32>, b: vec4<f32>, normal: vec3<f32>, gap: f32) -> f32 {
    if b.x <= 0.0 { return 0.0; }
    let facing = saturate(dot(octahedral_normal(b.yz), normal));
    let deeper = abs(a.x - b.x) / (a.x * 0.012 * max(gap, 1.0) + 0.05);
    let f2 = facing * facing;
    let f4 = f2 * f2;
    return f4 * f4 * exp(-deeper * deeper);
}

@compute @workgroup_size(8, 8, 1)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let size = half_size(step.internal);
    if any(at >= size) { return; }
    let here = textureLoad(guide, at, 0);
    var near = textureLoad(near_in, at, 0);
    @if(TRACED) var mirror = textureLoad(mirror_in, at, 0);
    @if(TRACED) var shadow = textureLoad(shadow_in, at, 0);
    if here.x > 0.0 && step.clean > 0u {
        let normal = octahedral_normal(here.yz);
        let fresh = 1.0 - saturate((abs(here.w) - 2.0) / (FRESH - 2.0));
        let stride = step.stride + select(0, i32(round(2.0 * fresh)), step.stride > 1);
        let narrow = mix(0.35, 0.12, fresh);
        var total = 1.0;
        @if(TRACED) var mirror_total = 1.0;
        @if(TRACED) var shadow_total = 1.0;
        @if(TRACED) let mirror_middle = mirror;
        // Smooth surfaces mirror without noise and stay sharp; rough ones need all the help they can get.
        @if(TRACED) let blurry = smoothstep(0.03, 0.3, shadow.b);
        for (var y = -2; y <= 2; y++) {
            for (var x = -2; x <= 2; x++) {
                // Neither the middle nor the four corners.
                if (x == 0 && y == 0) || abs(x * y) == 4 { continue; }
                let there = at + vec2(x, y) * stride;
                if any(there < vec2(0)) || any(there >= size) { continue; }
                let gap = length(vec2<f32>(vec2(x, y)));
                let weight = alike(here, textureLoad(guide, there, 0), normal, gap * f32(stride)) * exp(-gap * gap * narrow);
                if weight < 0.005 { continue; }
                near += textureLoad(near_in, there, 0) * weight;
                total += weight;
                @if(TRACED) {
                    let m = textureLoad(mirror_in, there, 0);
                    let mirror_weight = weight * blurry * edge_weight(m, mirror_middle, blurry);
                    mirror += m * mirror_weight;
                    mirror_total += mirror_weight;
                    // Shadows get only a narrow blur, to keep the stripes of the blinds.
                    let shadow_weight = weight * exp(-gap * gap * 0.6 * f32(stride));
                    shadow += textureLoad(shadow_in, there, 0) * shadow_weight;
                    shadow_total += shadow_weight;
                }
            }
        }
        near /= total;
        @if(TRACED) {
            mirror /= mirror_total;
            shadow /= shadow_total;
        }
        if step.stride > 1 {
            // Only the light. The shade where two things touch stays as sharp as it is.
            let glow = reach_of_glow(near.rgb, stride);
            if glow > stride { near = vec4(from_afar(near_in, at, here, normal, glow, 1.0).rgb, near.a); }
            @if(TRACED) {
                let sheen = reach_of_sheen(shadow, here.x, stride);
                if sheen > stride { mirror = from_afar(mirror_in, at, here, normal, sheen, blurry); }
            }
        }
    }
    textureStore(near_out, at, near);
    @if(TRACED) textureStore(mirror_out, at, mirror);
    @if(TRACED) textureStore(shadow_out, at, shadow);
}

/// How far apart the samples of light from near by are in the second blur.
fn reach_of_glow(near: vec3<f32>, stride: i32) -> i32 {
    let glow = saturate(dot(near, vec3(0.3, 0.6, 0.1)) / (GLOWS * step.white));
    return i32(mix(1.0, WIDER, glow) * f32(stride));
}

@if(TRACED)
/// The same for a reflection: a part of the width that the cone it comes from has in the picture. That is
/// little for a smooth surface, and for what stands right on a rough one.
fn reach_of_sheen(shadow: vec4<f32>, far: f32, stride: i32) -> i32 {
    let cone = shadow.b * shadow.b * shadow.a / (shadow.a + far);
    return clamp(i32(cone * step.internal.y * 0.19), stride, i32(WIDER) * stride);
}

/// Blends a picture with samples that lie `stride` apart on the same surface.
fn from_afar(picture: texture_2d<f32>, at: vec2<i32>, here: vec4<f32>, normal: vec3<f32>, stride: i32, blurry: f32) -> vec4<f32> {
    let size = half_size(step.internal);
    let middle = textureLoad(picture, at, 0);
    var sum = middle;
    var total = 1.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            if (x == 0 && y == 0) || abs(x * y) == 4 { continue; }
            let there = at + vec2(x, y) * stride;
            if any(there < vec2(0)) || any(there >= size) { continue; }
            let gap = length(vec2<f32>(vec2(x, y)));
            let v = textureLoad(picture, there, 0);
            let weight = alike(here, textureLoad(guide, there, 0), normal, gap * f32(stride))
                * exp(-gap * gap * 0.15) * blurry * edge_weight(v, middle, blurry);
            sum += v * weight;
            total += weight;
        }
    }
    return sum / total;
}

/// Keeps edges inside a reflection, the more the smoother the surface.
fn edge_weight(a: vec4<f32>, b: vec4<f32>, blurry: f32) -> f32 {
    let la = dot(a.rgb, vec3(0.3, 0.6, 0.1));
    let lb = dot(b.rgb, vec3(0.3, 0.6, 0.1));
    let difference = abs(la - lb) / (max(la, lb) + 1.0);
    return exp(-difference * difference * mix(12.0, 1.0, blurry));
}
