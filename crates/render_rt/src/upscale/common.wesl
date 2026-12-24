//! Parameters and colour helpers shared by the upscaler passes.

/// Per frame constants. Keep in step with `UpscaleParams` in `state.rs`.
struct Params {
    /// Where a point that stands still was last frame, see `still_before`.
    previous_from_now: mat4x4<f32>,
    /// Size of the internal image in pixels.
    internal_size: vec2<f32>,
    /// Size of the picture that is put together from many internal ones.
    output_size: vec2<f32>,
    /// Size of the screen that it is stretched over.
    screen_size: vec2<f32>,
    /// Internal size of the frame before, for reading last frame's depth.
    previous_internal_size: vec2<f32>,
    /// Size of the internal textures, which are filled from the top left corner.
    capacity: vec2<f32>,
    /// This frame's camera jitter in internal pixels: pixel `i` shows the scene at `i + 0.5 + jitter`.
    jitter: vec2<f32>,
    /// The same of the frame that wrote the history, in the pixels it had then.
    previous_jitter: vec2<f32>,
    /// Near plane of the perspective projection (infinite, reversed depth).
    depth_near: f32,
    sharpness: f32,
    /// 0 when there is no usable history (first frame, reset, resize).
    history_valid: f32,
    /// Most samples a pixel collects, which sets the smallest blend factor: standing still and
    /// moving fast. A frame adds about `scale * scale` samples per output pixel.
    max_accumulation: f32,
    max_accumulation_moving: f32,
    /// How much narrower than an internal pixel the reconstruction filter may get.
    kernel_scale: f32,
}

/// The sky: farther than anything in the room, and still a number that a half float holds.
const SKY_DEPTH: f32 = 60000.0;

/// Light squeezed into 0..1 per pixel, so one very bright pixel cannot swamp a blend or a clamp.
fn compress(c: vec3<f32>) -> vec3<f32> {
    return c / (max(c.r, max(c.g, c.b)) + 1.0);
}

fn expand(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - max(c.r, max(c.g, c.b)), 1.0e-4);
}

fn to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn from_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

/// Zero for anything that is not a finite, non-negative colour.
fn sanitize(c: vec3<f32>) -> vec3<f32> {
    let safe = clamp(c, vec3<f32>(0.0), vec3<f32>(60000.0));
    return select(vec3<f32>(0.0), safe, safe == safe);
}

/// Where a point of this picture (`uv`, `depth`) was on last frame's picture if it stands still (xy) and
/// how deep (z).
fn still_before(params: Params, uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let clip = params.previous_from_now * vec4<f32>(ndc * depth, depth, 1.0);
    let before = clip.xy / max(clip.w, 1.0e-4);
    return vec3<f32>(before.x * 0.5 + 0.5, 0.5 - before.y * 0.5, clip.w);
}

/// View space distance of a depth buffer value (reversed, infinite far plane).
fn linear_depth(depth: f32, near: f32) -> f32 {
    return select(SKY_DEPTH, min(near / depth, SKY_DEPTH), depth > 0.0);
}

fn max3(v: vec3<f32>) -> f32 {
    return max(v.x, max(v.y, v.z));
}
