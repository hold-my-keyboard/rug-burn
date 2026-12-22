// Rays through the depth buffer, for small shadows and for reflections of what is on the screen.
// Works on the internal resolution, which fills only the top left part of the textures.

import bevy_pbr::render::mesh_view_bindings::{depth_prepass_texture, view};

struct ScreenHit {
    hit: bool,
    uv: vec2<f32>,
}

/// Distance to the camera plane of what is drawn at a pixel.
fn distance_at(pixel: vec2<i32>) -> f32 {
    return view.clip_from_view[3][2] / max(textureLoad(depth_prepass_texture, pixel, 0), 1e-7);
}

fn pixel_at(uv: vec2<f32>) -> vec2<i32> {
    let size = view.main_pass_viewport.zw;
    return vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0));
}

fn uv_of(clip: vec4<f32>) -> vec2<f32> {
    return clip.xy / clip.w * vec2(0.5, -0.5) + 0.5;
}

/// The direction the triangle under a pixel faces, from its neighbours in the depth buffer.
fn flat_normal_at(pixel: vec2<i32>, position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let last = vec2<i32>(view.main_pass_viewport.zw) - 1;
    let here = distance_at(pixel);
    let left = max(pixel - vec2(1, 0), vec2(0));
    let right = min(pixel + vec2(1, 0), last);
    let up = max(pixel - vec2(0, 1), vec2(0));
    let down = min(pixel + vec2(0, 1), last);
    let step_x = select(left, right, abs(distance_at(right) - here) < abs(distance_at(left) - here));
    let step_y = select(up, down, abs(distance_at(down) - here) < abs(distance_at(up) - here));
    let along_x = world_at(step_x) - position;
    let along_y = world_at(step_y) - position;
    let flat = cross(along_x, along_y);
    let length_squared = dot(flat, flat);
    if length_squared < 1e-14 { return normal; }
    let n = flat * inverseSqrt(length_squared);
    let turned = select(n, -n, dot(n, normal) < 0.0);
    // At a silhouette the neighbours belong to something else: keep the shading normal there.
    return select(normal, turned, dot(turned, normal) > 0.5);
}

fn world_at(pixel: vec2<i32>) -> vec3<f32> {
    let depth = max(textureLoad(depth_prepass_texture, pixel, 0), 1e-7);
    let uv = (vec2<f32>(pixel) + 0.5) / view.main_pass_viewport.zw;
    let world = view.world_from_clip * vec4((uv - 0.5) * vec2(2.0, -2.0), depth, 1.0);
    return world.xyz / world.w;
}

/// Walks from one point of the world to another and reports the first thing in front of the line
/// that is no thicker than `thickness`.
fn march(start: vec3<f32>, end: vec3<f32>, steps: u32, offset: f32, thickness: f32, refine: bool) -> ScreenHit {
    let a = view.clip_from_world * vec4(start, 1.0);
    var b = view.clip_from_world * vec4(end, 1.0);
    let near = view.clip_from_view[3][2] * 1.5;
    if a.w <= near { return ScreenHit(false, vec2(0.0)); }
    if b.w < near { b = mix(a, b, (a.w - near) / (a.w - b.w)); }
    let uv_a = uv_of(a);
    let uv_b = uv_of(b);
    // One over the distance changes evenly along a line on the screen.
    let inverse_a = 1.0 / a.w;
    let inverse_b = 1.0 / b.w;
    var before = 0.0;
    var before_distance = a.w;
    for (var i = 0u; i < steps; i++) {
        let even = (f32(i) + offset) / f32(steps);
        // Short steps first: most of what matters is near.
        let t = even * mix(even, 1.0, 0.3);
        let uv = mix(uv_a, uv_b, t);
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { break; }
        let ray = 1.0 / mix(inverse_a, inverse_b, t);
        let behind = ray - distance_at(pixel_at(uv));
        let step_depth = abs(ray - before_distance);
        if behind > 0.002 * ray && behind < thickness + step_depth {
            if !refine { return ScreenHit(true, uv); }
            var low = before;
            var high = t;
            for (var j = 0u; j < 5u; j++) {
                let middle = 0.5 * (low + high);
                let there = 1.0 / mix(inverse_a, inverse_b, middle);
                if there > distance_at(pixel_at(mix(uv_a, uv_b, middle))) { high = middle; } else { low = middle; }
            }
            let found = mix(uv_a, uv_b, high);
            let miss = 1.0 / mix(inverse_a, inverse_b, high) - distance_at(pixel_at(found));
            // The steps landed behind something the line never touched.
            if miss < thickness { return ScreenHit(true, found); }
        }
        before = t;
        before_distance = ray;
    }
    return ScreenHit(false, vec2(0.0));
}
