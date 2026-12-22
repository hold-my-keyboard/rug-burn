// Shared by every lens shader: the per frame numbers and small helpers.

const MAX_SPOTS: u32 = 16u;

/// Mirrors `LensUniform` in `uniform.rs`.
struct Lens {
    /// Height of a point above the subject: `d * dot(xyz, ray) + w` for a point at forward
    /// distance d on the view ray (right, up, 1).
    up: vec4<f32>,
    /// Near and far end of the sharp range, full blur radius in output pixels, blur that is
    /// allowed inside a sharp spot (pixels).
    range: vec4<f32>,
    /// Share of the blur that is left on the floor; heights between which the rest comes back.
    tilt: vec4<f32>,
    /// Output size, internal size (pixels).
    sizes: vec4<f32>,
    /// Lowest and highest exposure change (stops), exposure bias (stops), how much of the scene
    /// brightness the eye adapts to (0 to 1).
    exposure: vec4<f32>,
    /// Rate of adapting to brighter scenes and to darker ones (1 / seconds), frame time, time.
    timing: vec4<f32>,
    /// Bloom intensity, threshold (after exposure), softness of the threshold, vignette.
    bloom: vec4<f32>,
    /// Grain, saturation, contrast, split tone strength.
    look: vec4<f32>,
    /// Screen effects: emp, damage, boost, flash.
    fx: vec4<f32>,
    flash_color: vec4<f32>,
    /// Bits (see FLAG_*), number of sharp spots, frame counter, 1 when the history is usable.
    flags: vec4<u32>,
    /// Spheres in view space (right, up, forward) that stay readable, w = 1 / radius.
    spots: array<vec4<f32>, MAX_SPOTS>,
}

/// Slowly adapting exposure, kept between frames. The particles read it too.
struct ExposureState {
    /// Change of the camera's exposure, in stops, all of it.
    ev: f32,
    /// Measured brightness of the scene, log2.
    mean_log: f32,
    ready: u32,
    /// The part of `ev` that answers a sudden glare and is gone soon after it, 0 or less.
    reflex: f32,
}

const FLAG_DOF: u32 = 1u;
const FLAG_BLOOM: u32 = 2u;
const FLAG_MOTES: u32 = 4u;
/// The camera has jumped since the last frame: nothing of that frame is of any use.
const FLAG_CUT: u32 = 8u;

/// Brightest value that goes into a blur, so one glint cannot turn into a snow storm. After the
/// camera exposure, white paper in the sun is about 2.5.
const BLUR_CLAMP: f32 = 48.0;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

/// Cuts very bright pixels and broken values without changing the hue.
fn clamp_bright(c: vec3<f32>) -> vec3<f32> {
    let safe = max(c, vec3<f32>(0.0));
    let l = luma(safe);
    // The negated test also catches NaN.
    if !(l < 1.0e6) {
        return vec3<f32>(0.0);
    }
    return select(safe, safe * (BLUR_CLAMP / max(l, 1.0)), l > BLUR_CLAMP);
}

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

/// Merges four pixels (colour, signed blur) of the half resolution pyramid into one.
///
/// Things in front of the subject, things behind it and sharp things must not mix: the one that
/// owns the block wins, and blurred pixels win over sharp ones, because this picture only feeds
/// the blur and a sharp car must not leave its colours in the blur around it.
fn merge_blurred(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> vec4<f32> {
    let blur = vec4<f32>(a.a, b.a, c.a, d.a);
    let in_front = blur < vec4<f32>(-0.01);
    let front = dot(select(vec4<f32>(0.0), vec4<f32>(1.0), in_front), vec4<f32>(1.0)) > 1.5;
    let size = max(select(blur, -blur, front), vec4<f32>(0.0));
    // The tiny share keeps the colour when nothing in the block is blurred.
    let same_side = in_front == vec4<bool>(front);
    let w = size + select(vec4<f32>(1.0e-5), vec4<f32>(0.01), same_side);
    let weight = dot(w, vec4<f32>(1.0));
    let colour = (a.rgb * w.x + b.rgb * w.y + c.rgb * w.z + d.rgb * w.w) / weight;
    let radius = dot(size, w) / weight;
    return vec4<f32>(colour, select(radius, -radius, front));
}
