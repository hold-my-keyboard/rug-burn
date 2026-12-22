// Motion blur, after McGuire and others, "A Reconstruction Filter for Plausible Motion Blur": the
// picture is smeared along the fastest motion nearby, and every sample counts only if it is seen
// from here: a fast thing over a still one, a still one behind a fast one, or both fast. The car
// the camera follows does not move on the screen, so it stays sharp.
import package::lens::shaders::bindings::{lens, linear_clamp};
import package::lens::shaders::base::{FLAG_CUT, clamp_bright, hash12};

@group(1) @binding(0) var motion_in: texture_2d<f32>;
@group(1) @binding(1) var tiles_out: texture_storage_2d<rg16float, write>;

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var motion: texture_2d<f32>;
@group(1) @binding(2) var depth: texture_depth_2d;
@group(1) @binding(3) var fastest: texture_2d<f32>;
@group(1) @binding(4) var dest: texture_storage_2d<rgba16float, write>;

/// Edge of a tile in internal pixels.
const TILE: i32 = 20;
/// Time the shutter is open, in seconds, whatever the frame rate is.
const SHUTTER: f32 = 1.0 / 110.0;
/// Longest smear to each side, as a share of the picture height.
const LONGEST: f32 = 0.022;
/// Samples to each side.
const SAMPLES: i32 = 6;
/// Relative difference in distance at which one thing counts as in front of another.
const DEPTH_EDGE: f32 = 0.06;

/// Half of the smear of a pixel, in output pixels.
fn smear(uv_motion: vec2<f32>) -> vec2<f32> {
    // From one camera to another nothing moves, whatever the motion vectors say.
    if (lens.flags.x & FLAG_CUT) != 0u {
        return vec2<f32>(0.0);
    }
    let open = min(SHUTTER / max(lens.timing.z, 1.0e-4), 1.0);
    let v = uv_motion * lens.sizes.xy * (0.5 * open);
    let l = length(v);
    // Broken motion vectors must not smear the whole screen.
    if !(l < 1.0e5) {
        return vec2<f32>(0.0);
    }
    return v * min(LONGEST * lens.sizes.y / max(l, 1.0e-4), 1.0);
}

@compute @workgroup_size(8, 8, 1)
fn tiles(@builtin(global_invocation_id) id: vec3<u32>) {
    let last = vec2<i32>(lens.sizes.zw) - 1;
    let corner = vec2<i32>(id.xy) * TILE;
    if any(corner > last) {
        return;
    }
    var most = vec2<f32>(0.0);
    var most_length = 0.0;
    // Every second pixel is plenty: nothing that moves is thinner.
    for (var y = 0; y < TILE; y += 2) {
        for (var x = 0; x < TILE; x += 2) {
            let v = smear(textureLoad(motion_in, min(corner + vec2<i32>(x, y), last), 0).xy);
            let l = dot(v, v);
            if l > most_length {
                most = v;
                most_length = l;
            }
        }
    }
    textureStore(tiles_out, id.xy, vec4<f32>(most, 0.0, 0.0));
}

@compute @workgroup_size(8, 8, 1)
fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
    let last = vec2<i32>(textureDimensions(motion_in)) - 1;
    var most = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let at = clamp(vec2<i32>(id.xy) + vec2<i32>(x, y), vec2<i32>(0), last);
            let v = textureLoad(motion_in, at, 0).xy;
            most = select(most, v, dot(v, v) > dot(most, most));
        }
    }
    textureStore(tiles_out, id.xy, vec4<f32>(most, 0.0, 0.0));
}

/// 1 if the thing at inverse distance a is in front of the one at b, soft around the same distance.
fn in_front(a: f32, b: f32) -> f32 {
    return saturate(0.5 + 0.5 * (a - b) / (DEPTH_EDGE * max(max(a, b), 1.0e-6)));
}

/// How much something that smears `reach` pixels far covers a point `far` pixels away.
fn covers(far: f32, reach: f32) -> f32 {
    return saturate(1.0 - far / max(reach, 0.5));
}

@compute @workgroup_size(8, 8, 1)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(lens.sizes.xy);
    if any(id.xy >= size) {
        return;
    }
    let pixel = vec2<f32>(id.xy) + 0.5;
    let uv = pixel / lens.sizes.xy;
    let here = textureLoad(src, vec2<i32>(id.xy), 0);
    let internal = lens.sizes.zw;
    let tile = uv * internal / f32(TILE) / vec2<f32>(textureDimensions(fastest));
    // Jitter between the tiles, so their borders do not show.
    let grain = hash12(pixel + f32(lens.flags.z % 16u) * vec2<f32>(7.0, 13.0)) - 0.5;
    let wobble = grain * 0.7 / vec2<f32>(textureDimensions(fastest));
    let most = textureSampleLevel(fastest, linear_clamp, tile + wobble, 0.0).xy;
    let reach = length(most);
    if reach < 0.6 {
        textureStore(dest, vec2<i32>(id.xy), here);
        return;
    }

    let last = vec2<i32>(internal) - 1;
    let own_texel = min(vec2<i32>(uv * internal), last);
    let own_depth = textureLoad(depth, own_texel, 0);
    let own_reach = length(smear(textureLoad(motion, own_texel, 0).xy));
    var sum = clamp_bright(here.rgb) / max(own_reach, 0.5);
    var weights = 1.0 / max(own_reach, 0.5);
    for (var i = -SAMPLES; i <= SAMPLES; i += 1) {
        if i == 0 {
            continue;
        }
        let along = (f32(i) + grain) / f32(SAMPLES);
        let at = uv + most * along / lens.sizes.xy;
        if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) {
            continue;
        }
        let far = abs(along) * reach;
        let texel = min(vec2<i32>(at * internal), last);
        let other_depth = textureLoad(depth, texel, 0);
        let other_reach = length(smear(textureLoad(motion, texel, 0).xy));
        let both = step(far, other_reach) * step(far, own_reach);
        let w = in_front(other_depth, own_depth) * covers(far, other_reach)
            + in_front(own_depth, other_depth) * covers(far, own_reach) + both;
        sum += clamp_bright(textureSampleLevel(src, linear_clamp, at, 0.0).rgb) * w;
        weights += w;
    }
    textureStore(dest, vec2<i32>(id.xy), vec4<f32>(sum / weights, here.a));
}
