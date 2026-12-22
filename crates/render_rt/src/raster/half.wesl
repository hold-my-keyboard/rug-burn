// Takes the noise out of light worked out at half resolution, and brings it to full resolution:
//
// 1. `settle`: follows every point back to the last frame and averages over time.
// 2. `blur`: blends neighbours that lie on the same surface, wider where there is little history.
// 3. `raise`: gives every full pixel the light of the half pixels on its own surface.
//
// With TRACED there are three signals (near light, reflections, shadows), otherwise only the first.

import bevy_pbr::deferred::types::unpack_24bit_normal;
import bevy_render::utils::octahedral_decode;

struct Step {
    /// Internal resolution of this frame and the last.
    internal: vec2<f32>,
    previous_internal: vec2<f32>,
    /// Distance between the samples of a blur step.
    stride: i32,
    /// 1 when the last frame can be used.
    history: f32,
    near: f32,
    /// 0 shows the raw light, noise and all.
    clean: u32,
}

@group(0) @binding(0) var<uniform> step: Step;
@group(0) @binding(1) var guide: texture_2d<f32>;
@group(0) @binding(2) var guide_before: texture_2d<f32>;
@group(0) @binding(3) var guide_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var motion: texture_2d<f32>;
@group(0) @binding(5) var depth_picture: texture_depth_2d;
@group(0) @binding(6) var gbuffer: texture_2d<u32>;
@group(0) @binding(7) var near_in: texture_2d<f32>;
@group(0) @binding(8) var near_before: texture_2d<f32>;
@group(0) @binding(9) var near_out: texture_storage_2d<rgba16float, write>;
@if(TRACED) {
@group(0) @binding(10) var mirror_in: texture_2d<f32>;
@group(0) @binding(11) var mirror_before: texture_2d<f32>;
@group(0) @binding(12) var mirror_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(13) var shadow_in: texture_2d<f32>;
@group(0) @binding(14) var shadow_before: texture_2d<f32>;
@group(0) @binding(15) var shadow_out: texture_storage_2d<rgba16float, write>;
}

/// Frames that are averaged when nothing moves.
const LONGEST_HISTORY = 24.0;
/// Shadows of moving cars must not drag behind.
const LONGEST_SHADOW_HISTORY = 10.0;
const LONGEST_MIRROR_HISTORY = 14.0;

fn half_size(internal: vec2<f32>) -> vec2<i32> {
    return vec2<i32>((internal + 1.0) * 0.5);
}

fn octahedral_normal(p: vec2<f32>) -> vec3<f32> {
    var n = vec3(p, 1.0 - abs(p.x) - abs(p.y));
    let t = saturate(-n.z);
    n = vec3(n.xy + select(vec2(t), vec2(-t), n.xy >= vec2(0.0)), n.z);
    return normalize(n);
}

struct Limits {
    low: vec4<f32>,
    high: vec4<f32>,
}

/// Where the values around a pixel lie, for throwing out history that does not fit any more.
fn limits(picture: texture_2d<f32>, at: vec2<i32>, width: f32) -> Limits {
    let last = half_size(step.internal) - 1;
    var sum = vec4(0.0);
    var squares = vec4(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let v = textureLoad(picture, clamp(at + vec2(x, y), vec2(0), last), 0);
            sum += v;
            squares += v * v;
        }
    }
    let mean = sum / 25.0;
    let spread = sqrt(max(squares / 25.0 - mean * mean, vec4(0.0))) * width;
    return Limits(mean - spread, mean + spread);
}

@compute @workgroup_size(8, 8, 1)
fn settle(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let size = half_size(step.internal);
    if any(at >= size) { return; }
    let here = textureLoad(guide, at, 0);
    let near = textureLoad(near_in, at, 0);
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
    var near_past = vec4(0.0);
    @if(TRACED) var mirror_past = vec4(0.0);
    @if(TRACED) var shadow_past = vec4(0.0);
    if step.history > 0.0 {
        for (var i = 0; i < 4; i++) {
            let corner = vec2(i & 1, i >> 1u);
            let there = vec2<i32>(base) + corner;
            if any(there < vec2(0)) || any(there >= before_size) { continue; }
            let old = textureLoad(guide_before, there, 0);
            if old.x <= 0.0 { continue; }
            // Same surface: about the same distance, facing the same way.
            if abs(old.x - here.x) > 0.06 * here.x || dot(octahedral_normal(old.yz), normal) < 0.75 { continue; }
            let blend = mix(1.0 - part, part, vec2<f32>(corner));
            let weight = blend.x * blend.y + 0.001;
            total += weight;
            age += old.w * weight;
            near_past += textureLoad(near_before, there, 0) * weight;
            @if(TRACED) mirror_past += textureLoad(mirror_before, there, 0) * weight;
            @if(TRACED) shadow_past += textureLoad(shadow_before, there, 0) * weight;
        }
    }
    if total < 0.01 {
        textureStore(guide_out, at, vec4(here.xyz, 1.0));
        textureStore(near_out, at, near);
        @if(TRACED) {
            textureStore(mirror_out, at, textureLoad(mirror_in, at, 0));
            textureStore(shadow_out, at, textureLoad(shadow_in, at, 0));
        }
        return;
    }
    age = min(age / total + 1.0, LONGEST_HISTORY);
    let near_limits = limits(near_in, at, 2.0);
    let near_kept = clamp(near_past / total, near_limits.low, near_limits.high);
    textureStore(near_out, at, mix(near_kept, near, 1.0 / age));
    @if(TRACED) {
        let mirror_limits = limits(mirror_in, at, 1.6);
        let mirror_kept = clamp(mirror_past / total, mirror_limits.low, mirror_limits.high);
        textureStore(mirror_out, at, mix(mirror_kept, textureLoad(mirror_in, at, 0), 1.0 / min(age, LONGEST_MIRROR_HISTORY)));
        let shadow_limits = limits(shadow_in, at, 0.9);
        let shadow_kept = clamp(shadow_past / total, shadow_limits.low, shadow_limits.high);
        textureStore(shadow_out, at, mix(shadow_kept, textureLoad(shadow_in, at, 0), 1.0 / min(age, LONGEST_SHADOW_HISTORY)));
    }
    textureStore(guide_out, at, vec4(here.xyz, age));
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
        var total = 1.0;
        @if(TRACED) var mirror_total = 1.0;
        @if(TRACED) var shadow_total = 1.0;
        @if(TRACED) let mirror_middle = mirror;
        // Smooth surfaces mirror without noise and stay sharp; rough ones need all the help they can get.
        @if(TRACED) let blurry = smoothstep(0.03, 0.3, shadow.b);
        for (var y = -2; y <= 2; y++) {
            for (var x = -2; x <= 2; x++) {
                if x == 0 && y == 0 { continue; }
                let there = at + vec2(x, y) * step.stride;
                if any(there < vec2(0)) || any(there >= size) { continue; }
                let gap = length(vec2<f32>(vec2(x, y)));
                let weight = alike(here, textureLoad(guide, there, 0), normal, gap * f32(step.stride)) * exp(-gap * gap * 0.35);
                if weight < 0.005 { continue; }
                near += textureLoad(near_in, there, 0) * weight;
                total += weight;
                @if(TRACED) {
                    let m = textureLoad(mirror_in, there, 0);
                    let mirror_weight = weight * blurry * edge_weight(m, mirror_middle, blurry);
                    mirror += m * mirror_weight;
                    mirror_total += mirror_weight;
                    // Shadows get only a narrow blur, to keep the stripes of the blinds.
                    let shadow_weight = weight * exp(-gap * gap * 0.6 * f32(step.stride));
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
    }
    textureStore(near_out, at, near);
    @if(TRACED) textureStore(mirror_out, at, mirror);
    @if(TRACED) textureStore(shadow_out, at, shadow);
}

@if(TRACED)
/// Keeps edges inside a reflection, the more the smoother the surface.
fn edge_weight(a: vec4<f32>, b: vec4<f32>, blurry: f32) -> f32 {
    let la = dot(a.rgb, vec3(0.3, 0.6, 0.1));
    let lb = dot(b.rgb, vec3(0.3, 0.6, 0.1));
    let difference = abs(la - lb) / (max(la, lb) + 1.0);
    return exp(-difference * difference * mix(12.0, 1.0, blurry));
}

@compute @workgroup_size(8, 8, 1)
fn raise(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<i32>(id.xy);
    if any(pixel >= vec2<i32>(step.internal)) { return; }
    let depth = textureLoad(depth_picture, pixel, 0);
    if depth <= 0.0 {
        textureStore(near_out, pixel, vec4(0.0, 0.0, 0.0, 1.0));
        @if(TRACED) textureStore(mirror_out, pixel, vec4(0.0));
        @if(TRACED) textureStore(shadow_out, pixel, vec4(1.0));
        return;
    }
    let far = step.near / depth;
    let normal = octahedral_decode(unpack_24bit_normal(textureLoad(gbuffer, pixel, 0).a));
    let size = half_size(step.internal);
    let place = (vec2<f32>(pixel) + 0.5) * 0.5 - 0.5;
    let base = floor(place);
    let part = place - base;
    var total = 0.0;
    var near = vec4(0.0);
    @if(TRACED) var mirror = vec4(0.0);
    @if(TRACED) var shadow = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let corner = vec2(i & 1, i >> 1u);
        let there = clamp(vec2<i32>(base) + corner, vec2(0), size - 1);
        let g = textureLoad(guide, there, 0);
        let blend = mix(1.0 - part, part, vec2<f32>(corner));
        let facing = saturate(dot(octahedral_normal(g.yz), normal));
        let deeper = abs(g.x - far) / (far * 0.015 + 0.03);
        let same = pow(facing, 8.0) * exp(-deeper * deeper) + 1e-4;
        let weight = (blend.x * blend.y + 0.01) * select(same, 1e-6, g.x <= 0.0);
        near += textureLoad(near_in, there, 0) * weight;
        @if(TRACED) mirror += textureLoad(mirror_in, there, 0) * weight;
        @if(TRACED) shadow += textureLoad(shadow_in, there, 0) * weight;
        total += weight;
    }
    textureStore(near_out, pixel, near / total);
    @if(TRACED) textureStore(mirror_out, pixel, mirror / total);
    @if(TRACED) textureStore(shadow_out, pixel, shadow / total);
}
