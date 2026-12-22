//! Constants, the compact G-buffer and small helpers shared by the denoiser passes.

import bevy_render::utils::{octahedral_decode, octahedral_encode};

/// Something that moves as a whole, relative to the camera. As `MoverParams` in `state.rs`.
struct Mover {
    /// In `w`: the radius.
    center: vec4<f32>,
    /// Rows of the matrix that takes a point back to last frame.
    back_x: vec4<f32>,
    back_y: vec4<f32>,
    back_z: vec4<f32>,
}

/// Per frame constants. Keep in step with `DenoiseParams` in `state.rs`.
struct Params {
    /// `right * ndc.x + up * ndc.y + forward` is the ray through a point of the picture, one unit
    /// deep. In `w`: the near plane.
    right: vec4<f32>,
    /// In `w`: the height of a pixel one unit away.
    up: vec4<f32>,
    /// In `w`: this frame's exposure divided by last frame's.
    forward: vec4<f32>,
    previous_right: vec4<f32>,
    previous_up: vec4<f32>,
    previous_forward: vec4<f32>,
    /// Last frame's camera position as seen from this frame's. In `w`: the exposure.
    camera_step: vec4<f32>,
    /// Rows of the matrix that takes a point into the box around the player's own car, where every side
    /// is one unit away and `y` points up. All zero without a car, see `readable.rs`.
    own_x: vec4<f32>,
    own_y: vec4<f32>,
    own_z: vec4<f32>,
    size: vec2<f32>,
    previous_size: vec2<f32>,
    /// Size of the textures, which are filled from the top left corner.
    capacity: vec2<f32>,
    /// Camera jitter in pixels. Pixel `i` shows the scene at `i + 0.5 + jitter`.
    jitter: vec2<f32>,
    previous_jitter: vec2<f32>,
    /// 0 when there is no usable history (first frame, camera cut, resize).
    history_valid: f32,
    frame: u32,
    mover_count: u32,
    movers: array<Mover, 16>,
}

/// Where a point of a moving thing was last frame, relative to this frame's camera.
fn moved_back(mover: Mover, position: vec3<f32>) -> vec3<f32> {
    let p = vec4<f32>(position, 1.0);
    return vec3<f32>(dot(mover.back_x, p), dot(mover.back_y, p), dot(mover.back_z, p));
}

/// The same for a direction.
fn turned_back(mover: Mover, way: vec3<f32>) -> vec3<f32> {
    return moved_back(mover, way) - vec3<f32>(mover.back_x.w, mover.back_y.w, mover.back_z.w);
}

/// Longest history in frames.
const MAX_LENGTH: f32 = 60.0;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

/// Everything but the depth a filter asks its neighbours, in 32 bits: normal (22), perceptual
/// roughness (5, finer steps for smooth surfaces), glass (1), softness (1) and how fast the thing moves
/// on its own (3, see `speed_level`).
fn pack_surface(normal: vec3<f32>, roughness: f32, glass: bool, soft_: bool, level: u32) -> u32 {
    let n = vec2<u32>(round(saturate(octahedral_encode(normal)) * 2047.0));
    let r = u32(round(sqrt(saturate(roughness)) * 31.0));
    return n.x | (n.y << 11u) | (r << 22u) | (select(0u, 1u, glass) << 27u)
        | (select(0u, 1u, soft_) << 28u) | (level << 29u);
}

fn packed_normal(bits: u32) -> vec3<f32> {
    return octahedral_decode(vec2<f32>(f32(bits & 2047u), f32((bits >> 11u) & 2047u)) / 2047.0);
}

fn packed_roughness(bits: u32) -> f32 {
    let root = f32((bits >> 22u) & 31u) / 31.0;
    return root * root;
}

/// Panes: their specular light is mostly what is seen through them.
fn packed_glass(bits: u32) -> bool {
    return (bits & 0x08000000u) != 0u;
}

/// Pile, fur and fabric: every pixel ends on another fibre, and on another one next frame. Depth and
/// normal then say little about whether two pixels belong together.
fn packed_soft(bits: u32) -> bool {
    return (bits & 0x10000000u) != 0u;
}

fn packed_level(bits: u32) -> i32 {
    return i32(bits >> 29u);
}

/// Speed over the picture that the camera does not explain, in pixels per frame, on a rough
/// logarithmic scale from 0 (stands still) to 7.
fn speed_level(pixels: f32) -> u32 {
    return u32(clamp(round(log2(1.0 + pixels)), 0.0, 7.0));
}

/// Two history lengths (steps of a quarter frame) and a distance.
fn pack_meta(length_diffuse: f32, length_specular: f32, hit: f32) -> u32 {
    let d = u32(round(clamp(length_diffuse, 0.0, 63.0) * 4.0));
    let s = u32(round(clamp(length_specular, 0.0, 63.0) * 4.0));
    return d | (s << 8u) | (pack2x16float(vec2<f32>(clamp(hit, 0.0, 60000.0), 0.0)) << 16u);
}

fn unpack_meta(bits: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(bits & 255u) * 0.25,
        f32((bits >> 8u) & 255u) * 0.25,
        unpack2x16float(bits >> 16u).x,
    );
}

fn to_ndc(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}

/// Position on the picture's rays at `depth`, relative to the camera.
fn position_at(params: Params, uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = to_ndc(uv);
    return (params.right.xyz * ndc.x + params.up.xyz * ndc.y + params.forward.xyz) * depth;
}

/// The same for last frame's camera, relative to this frame's.
fn previous_position_at(params: Params, uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = to_ndc(uv);
    let ray = params.previous_right.xyz * ndc.x + params.previous_up.xyz * ndc.y + params.previous_forward.xyz;
    return params.camera_step.xyz + ray * depth;
}

/// Where a point that stands still was in last frame's picture (xy, uv) and how deep (z).
fn previous_uv(params: Params, position: vec3<f32>) -> vec3<f32> {
    let from_camera = position - params.camera_step.xyz;
    let depth = max(dot(from_camera, params.previous_forward.xyz), 1.0e-3);
    let x = dot(from_camera, params.previous_right.xyz) / dot(params.previous_right.xyz, params.previous_right.xyz);
    let y = dot(from_camera, params.previous_up.xyz) / dot(params.previous_up.xyz, params.previous_up.xyz);
    let ndc = vec2<f32>(x, y) / depth;
    return vec3<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, depth);
}

/// Normal of the flat surface through a pixel, from the slope of the depth buffer: reversed depth
/// is linear over the picture for every plane.
fn face_normal(params: Params, uv: vec2<f32>, depth: f32, slope: vec2<f32>) -> vec3<f32> {
    let ndc = to_ndc(uv);
    // Change of relative inverse depth per unit of ndc.
    let gx = slope.x * params.size.x * 0.5;
    let gy = -slope.y * params.size.y * 0.5;
    let right = params.right.xyz / dot(params.right.xyz, params.right.xyz);
    let up = params.up.xyz / dot(params.up.xyz, params.up.xyz);
    let n = normalize(right * gx + up * gy + params.forward.xyz * (1.0 - gx * ndc.x - gy * ndc.y));
    return -n;
}

/// Zero for anything that is not a finite, non-negative colour.
fn sanitize(c: vec3<f32>) -> vec3<f32> {
    let safe = clamp(c, vec3<f32>(0.0), vec3<f32>(60000.0));
    return select(vec3<f32>(0.0), safe, safe == safe);
}

/// Tangent of the cone that holds most of what a rough mirror reflects.
fn lobe_tangent(roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    return alpha * 1.4;
}

/// How much of a reflection moves with what is reflected rather than with the surface.
/// The fit used by most denoisers for the direction a rough lobe is centred on.
fn mirror_share(roughness: f32, NdotV: f32) -> f32 {
    let a = 0.298475 * log(39.4115 - 39.0029 * roughness);
    return saturate(pow(1.0 - NdotV, 10.8649) * (1.0 - a) + a);
}

/// How far a pixel of a soft surface may lie off its middle, in world units: the pile of a rug is half
/// a unit deep, and its slope is only roughly known.
const SOFT_DEPTH: f32 = 1.0;

/// True if two surfaces cannot be one: only one of them is soft or a pane, or only one moves with a car.
fn strangers(a: u32, b: u32) -> bool {
    return packed_soft(a) != packed_soft(b) || packed_glass(a) != packed_glass(b)
        || abs(packed_level(a) - packed_level(b)) > 1;
}

/// How alike two roughnesses are, 1 to 0. Differences of about one step of the packed number count for
/// nothing.
fn alike(a: f32, b: f32, strictness: f32) -> f32 {
    return 1.0 - saturate((abs(a - b) - 0.01 - 0.1 * max(a, b)) * strictness);
}

/// How well a neighbour is about as far away, whichever way it faces, 1 to 0. For pixels at an outline
/// that have nobody in their own plane.
fn near_enough(d: f32, other: f32) -> f32 {
    return 1.0 - saturate(abs(other - d) / max(max(other, d), 1.0e-9) * 12.0);
}

/// Side of a tile in pixels, see `tiles.wesl`.
const TILE: i32 = 8;

/// How well a neighbour lies in the plane of the middle pixel, 0 to 1. `facing` is the cosine between
/// the surface and the view, `play` the share of the distance that a soft surface is deep.
fn plane_weight(d: f32, slope: vec2<f32>, offset: vec2<f32>, other: f32, facing: f32, play: f32) -> f32 {
    let expected = d * max(1.0 + dot(slope, offset), 0.0);
    let off = abs(other - expected) / max(max(other, d), 1.0e-9) * max(facing, 0.05);
    // Half a percent of the distance halves the weight twice over.
    return exp(-max(off - play, 0.0) * 280.0);
}

/// Weight of a neighbour by the angle between the normals, for light from everywhere.
fn normal_weight(cosine: f32, power: f32) -> f32 {
    return pow(max(cosine, 0.0), power);
}

/// Weight of a neighbour by the angle between the normals, for a reflection.
fn lobe_weight(cosine: f32, roughness: f32) -> f32 {
    let spread = lobe_tangent(roughness) * 0.6 + 0.02;
    let angle2 = 2.0 * max(1.0 - cosine, 0.0);
    return exp(-angle2 / (2.0 * spread * spread));
}

/// How far a reflection may be blurred, in pixels: the size of the lobe where it meets the reflected
/// thing, as seen in the picture.
fn lobe_pixels(params: Params, roughness: f32, hit: f32, depth: f32) -> f32 {
    return lobe_tangent(roughness) * hit / max(hit + depth, 1.0e-3) / params.up.w;
}

/// Cheap random numbers per pixel and frame, 0 to 1.
fn noise2(p: vec2<i32>, frame: u32) -> vec2<f32> {
    var x = u32(p.x) * 1973u + u32(p.y) * 9277u + frame * 26699u;
    x = (x ^ (x >> 15u)) * 0x2c1b3c6du;
    x = (x ^ (x >> 12u)) * 0x297a2d39u;
    x = x ^ (x >> 15u);
    return vec2<f32>(f32(x & 0xffffu), f32(x >> 16u)) / 65536.0;
}
