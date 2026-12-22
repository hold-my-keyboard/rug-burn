//! The place a pixel looks at, in every coordinate system the layers need.

import bevy_pbr::render::mesh_bindings::mesh;
import package::materials::bindings::sharpen;

/// A regular pattern is gone when one thread is this many pixels wide, and clear from here on.
const FEWEST_PIXELS: f32 = 2.0;
const ENOUGH_PIXELS: f32 = 4.0;

struct Spot {
    slot: u32,
    /// Three numbers in 0..1 that differ between copies of the same thing.
    dice: vec3<f32>,
    /// State of the instance: damage or glow, see `state.rs`.
    tag: u32,
    world: vec3<f32>,
    /// In the space of the mesh; body space for painted parts.
    local: vec3<f32>,
    /// Middle and half the size of the box around the mesh, and the position inside it, -1..1.
    centre: vec3<f32>,
    half_size: vec3<f32>,
    inside: vec3<f32>,
    /// World space, turned towards the camera.
    normal: vec3<f32>,
    normal_local: vec3<f32>,
    /// Directions in which U and -V grow.
    tangent: vec3<f32>,
    bitangent: vec3<f32>,
    to_eye: vec3<f32>,
    /// Texture coordinates in centimetres, and how they change from pixel to pixel.
    uv: vec2<f32>,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    /// Centimetres one pixel covers, along its short and its long side. Smaller than a rendered pixel
    /// by `sharpen`, because the upscaler puts finer detail together from many frames.
    pixel: f32,
    pixel_long: f32,
    /// Bend of the surface in 1/cm: positive on outer edges, negative in inner corners.
    bend: f32,
    /// Position for slow variation: the room for large surfaces, the object for small ones.
    field: vec3<f32>,
}

/// Turns a slope measured in mesh space into world space. Instances are not scaled unevenly.
fn to_world(instance: u32, v: vec3<f32>) -> vec3<f32> {
    let m = mesh[instance].world_from_local;
    return vec3(dot(m[0].xyz, v), dot(m[1].xyz, v), dot(m[2].xyz, v));
}

fn to_local(instance: u32, v: vec3<f32>) -> vec3<f32> {
    let m = mesh[instance].world_from_local;
    return v.x * m[0].xyz + v.y * m[1].xyz + v.z * m[2].xyz;
}

/// Bends the surface normal by collected slopes.
fn bumped(normal: vec3<f32>, slope: vec3<f32>) -> vec3<f32> {
    let along = slope - dot(slope, normal) * normal;
    return normalize(normal - along);
}

/// Slope in world space of a height given over the texture coordinates in centimetres.
fn slope_uv(s: Spot, d: vec2<f32>) -> vec3<f32> {
    return s.tangent * d.x - s.bitangent * d.y;
}

/// Roughness of a surface with extra unresolved bumps.
fn roughened(roughness: f32, lost: f32) -> f32 {
    let r = roughness * roughness;
    return sqrt(sqrt(saturate(r * r + lost * lost)));
}

/// How well threads, stitches or rows this far apart (cm) can be drawn along U and along V, 0..1.
///
/// A regular pattern needs more pixels than noise does: with fewer than two for each thread it beats
/// against the pixel grid, and waves appear that are not in the cloth. Rendered pixels count here. The
/// upscaler sharpens a pattern, but it cannot repair one that was caught wrong.
fn threads_seen(s: Spot, spacing: f32) -> vec2<f32> {
    let pixel = sqrt(s.uv_dx * s.uv_dx + s.uv_dy * s.uv_dy);
    return smoothstep(vec2(FEWEST_PIXELS), vec2(ENOUGH_PIXELS), vec2(spacing) / max(pixel, vec2(1e-6)));
}

/// The part of a texture a pixel looks at, as the two vectors that reading a texture takes, in cm.
struct Footprint {
    dx: vec2<f32>,
    dy: vec2<f32>,
}

/// The footprint of a pixel, blurred by so many centimetres along U and along V.
fn footprint(s: Spot, blur: vec2<f32>) -> Footprint {
    if blur.x <= 0.0 && blur.y <= 0.0 {
        return Footprint(s.uv_dx, s.uv_dy);
    }
    // The textures are read finer than the pixel grid by `sharpen`; the blur has to stay as it is.
    let more = blur / sharpen();
    // Two blurs after each other: the squares of their ellipses add up.
    let uu = s.uv_dx.x * s.uv_dx.x + s.uv_dy.x * s.uv_dy.x + more.x * more.x;
    let uv = s.uv_dx.x * s.uv_dx.y + s.uv_dy.x * s.uv_dy.y;
    let vv = s.uv_dx.y * s.uv_dx.y + s.uv_dy.y * s.uv_dy.y + more.y * more.y;
    // The longest and the shortest radius of the sum.
    let middle = (uu + vv) * 0.5;
    let lean = (uu - vv) * 0.5;
    let spread = sqrt(lean * lean + uv * uv);
    let towards = select(vec2(uv, spread - lean), vec2(spread + lean, uv), lean >= 0.0);
    // A circle has no longest one, every direction is as good.
    let axis = select(vec2<f32>(1.0, 0.0), towards / max(length(towards), 1e-20), spread > middle * 1e-4);
    return Footprint(
        axis * sqrt(middle + spread),
        vec2(-axis.y, axis.x) * sqrt(max(middle - spread, 0.0)),
    );
}
