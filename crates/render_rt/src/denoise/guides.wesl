//! Denoiser pass 1: the few surface facts all later passes ask for, in a small format.

import package::denoise::common::{Params, pack_surface, speed_level, position_at, previous_uv};
import room_solari::realtime::surface::{CLASS_CLOTH, CLASS_GLASS, lobe_albedos, unpack_surface};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var gbuffer: texture_2d<u32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var motion_texture: texture_2d<f32>;
@group(0) @binding(4) var out_guide: texture_storage_2d<rg32uint, write>;
@group(0) @binding(5) var out_slope: texture_storage_2d<rg16float, write>;

/// Motion this small (pixels, and share of the whole motion) is rounding, not movement.
const STILL_PIXELS: f32 = 0.3;
const STILL_SHARE: f32 = 0.01;

/// Pixels to either side over which the slope of a soft surface is measured, and the largest
/// difference (share of the distance) between both sides that is still its fibres and no edge.
const SOFT_REACH: i32 = 6;
const SOFT_BUMPS: f32 = 0.25;

/// Surfaces smoother than this are looked at for bumps, among neighbours whose depth differs by no more
/// than a share.
const BUMPY_BELOW: f32 = 0.6;
const BUMP_DEPTH: f32 = 0.03;
/// Of the squared unevenness of the normals, and the most it can add.
const BUMP_GAIN: f32 = 0.17;
const BUMP_MOST: f32 = 0.18;

/// The smaller of the two one-sided differences: the one that does not cross an edge.
fn flatter(a: f32, b: f32) -> f32 {
    return select(b, a, abs(a) < abs(b));
}

/// Slope along one axis under the fibres of a soft surface.
fn soft_slope(p: vec2<i32>, axis: vec2<i32>, d: f32, last: vec2<i32>) -> f32 {
    let ahead = clamp(p + axis * SOFT_REACH, vec2<i32>(0), last);
    let behind = clamp(p - axis * SOFT_REACH, vec2<i32>(0), last);
    let rise = textureLoad(depth_texture, ahead, 0) - d;
    let fall = d - textureLoad(depth_texture, behind, 0);
    let steps = vec2<f32>(f32(dot(ahead - p, axis)), f32(dot(p - behind, axis)));
    if steps.x < f32(SOFT_REACH) { return fall / steps.y; }
    if steps.y < f32(SOFT_REACH) { return rise / steps.x; }
    if abs(rise - fall) < SOFT_BUMPS * d { return (rise + fall) / (steps.x + steps.y); }
    return flatter(rise, fall) / steps.x;
}

/// How much rougher a surface acts because of bumps the size of a pixel, as a share added to the square
/// of its roughness. The pores of lacquered wood would otherwise be mirrors of their own, and glitter.
/// Even bends, like a bumper's, do not count: there the two neighbours differ in opposite directions.
fn bumps(p: vec2<i32>, normal: vec3<f32>, d: f32, last: vec2<i32>) -> f32 {
    var uneven = 0.0;
    for (var i = 0; i < 2; i++) {
        let axis = vec2<i32>(1 - i, i);
        let ahead = min(p + axis, last);
        let behind = max(p - axis, vec2<i32>(0));
        let depths = vec2<f32>(textureLoad(depth_texture, ahead, 0), textureLoad(depth_texture, behind, 0));
        if any(abs(depths - d) > vec2<f32>(BUMP_DEPTH * d)) { continue; }
        let bend = unpack_surface(textureLoad(gbuffer, ahead, 0)).normal
            + unpack_surface(textureLoad(gbuffer, behind, 0)).normal - 2.0 * normal;
        uneven += dot(bend, bend);
    }
    return min(uneven * BUMP_GAIN, BUMP_MOST);
}

@compute @workgroup_size(8, 8, 1)
fn guides(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.size);
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }

    let d = textureLoad(depth_texture, p, 0);
    let drawn = textureLoad(gbuffer, p, 0);
    // The sky, or something that was drawn without the G-buffer and has its light already.
    if d <= 0.0 || all(drawn == vec4<u32>(0u)) {
        textureStore(out_guide, p, vec4<u32>(0u));
        textureStore(out_slope, p, vec4<f32>(0.0));
        return;
    }
    let last = size - vec2<i32>(1);
    let right = textureLoad(depth_texture, min(p + vec2<i32>(1, 0), last), 0) - d;
    let left = d - textureLoad(depth_texture, max(p - vec2<i32>(1, 0), vec2<i32>(0)), 0);
    let below = textureLoad(depth_texture, min(p + vec2<i32>(0, 1), last), 0) - d;
    let above = d - textureLoad(depth_texture, max(p - vec2<i32>(0, 1), vec2<i32>(0)), 0);
    var slope = vec2<f32>(flatter(left, right), flatter(above, below)) / d;
    // The picture's border has no neighbour on one side.
    if p.x == 0 { slope.x = right / d; }
    if p.x == last.x { slope.x = left / d; }
    if p.y == 0 { slope.y = below / d; }
    if p.y == last.y { slope.y = above / d; }

    let surface = unpack_surface(drawn);
    let is_soft = surface.kind == CLASS_CLOTH;
    if is_soft {
        slope = vec2<f32>(soft_slope(p, vec2<i32>(1, 0), d, last), soft_slope(p, vec2<i32>(0, 1), d, last)) / d;
    }

    let uv = (vec2<f32>(p) + 0.5 + params.jitter) / params.size;
    let position = position_at(params, uv, params.right.w / d);
    let motion = textureLoad(motion_texture, p, 0).xy;
    let still = uv - previous_uv(params, position).xy;
    let own = length((motion - still) * params.size) - STILL_PIXELS - STILL_SHARE * length(motion * params.size);

    // Of what the specular light is reflected by: under a clear coat that is the coat, not the paint.
    var roughness = lobe_albedos(surface, dot(surface.normal, -normalize(position))).specular_roughness;
    if !is_soft && roughness < BUMPY_BELOW {
        let squared = roughness * roughness;
        roughness = sqrt(sqrt(squared * squared + bumps(p, surface.normal, d, last)));
    }

    let bits = pack_surface(
        surface.normal,
        roughness,
        surface.kind == CLASS_GLASS,
        is_soft,
        speed_level(max(own, 0.0)),
    );
    textureStore(out_guide, p, vec4<u32>(bitcast<u32>(d), bits, 0u, 0u));
    textureStore(out_slope, p, vec4<f32>(slope, 0.0, 0.0));
}
