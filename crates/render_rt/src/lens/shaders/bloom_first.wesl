// First bloom level (a quarter of the output size): the picture after depth of field and
// exposure, with only what is much brighter than white kept. Sun glints, headlights and muzzle
// flashes glow; a sunlit floor does not.
import package::lens::shaders::bindings::{exposure_state, lens, linear_clamp};
import package::lens::shaders::base::{FLAG_DOF, luma};
import package::lens::shaders::local_light::burnt_in;

@group(1) @binding(0) var half_tex: texture_2d<f32>;
@group(1) @binding(1) var far_tex: texture_2d<f32>;
@group(1) @binding(2) var near_tex: texture_2d<f32>;
@group(1) @binding(3) var areas: texture_2d<f32>;
@group(1) @binding(4) var level0: texture_storage_2d<rgba16float, write>;

/// Glow of the brightest things levels off here: a headlight in daylight shines, but does not
/// swallow the front of the car.
const BRIGHTEST: f32 = 7.0;
/// When the exposure opens up in the dark, the glow follows only this share of the stops: under
/// the bed the bright room far away and the flames of the boost would drown the picture.
const FOLLOWS_OPENING: f32 = 0.4;

/// The half resolution picture with the two blur layers laid over it, bright parts only.
fn bright(uv: vec2<f32>) -> vec4<f32> {
    let h = textureSampleLevel(half_tex, linear_clamp, uv, 0.0);
    var c = h.rgb;
    if (lens.flags.x & FLAG_DOF) != 0u {
        let far = textureSampleLevel(far_tex, linear_clamp, uv, 0.0);
        c = mix(c, far.rgb / max(far.a, 1.0e-3), smoothstep(0.2, 0.8, h.a) * step(1.0e-3, far.a));
        let near = textureSampleLevel(near_tex, linear_clamp, uv, 0.0);
        c = c * (1.0 - near.a) + near.rgb;
    }
    let ev = exposure_state.ev;
    let knee = lens.bloom.z;
    // Below zero the smaller one is the full change: glow never stays brighter than the picture.
    var stops = min(ev, FOLLOWS_OPENING * ev);
    let strongest = max(c.r, max(c.g, c.b));
    if strongest * exp2(stops) <= lens.bloom.y - knee {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // Nor brighter than a window that has been burnt in.
    stops = min(stops, ev - burnt_in(areas, uv, log2(max(luma(c), 1.0e-5)), ev));
    let scaled = c * exp2(stops);
    let peak = strongest * exp2(stops);
    let soft = clamp(peak - lens.bloom.y + knee, 0.0, 2.0 * knee);
    let kept = max(peak - lens.bloom.y, soft * soft / (4.0 * knee + 1.0e-5));
    let glow = scaled * (kept / max(peak, 1.0e-5) / (1.0 + kept / BRIGHTEST));
    // Weighting by brightness keeps a lone hot pixel from making the glow flicker.
    return vec4<f32>(glow, 1.0) / (1.0 + 0.25 * luma(glow));
}

@compute @workgroup_size(8, 8, 1)
fn first(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(level0);
    if any(id.xy >= size) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let t = 1.0 / vec2<f32>(textureDimensions(half_tex));
    // Four taps in the middle and four around cover the 2x2 half resolution pixels and overlap
    // with the neighbours, so small glints do not blink when they move.
    var sum = bright(uv + t * vec2<f32>(-0.5, -0.5)) + bright(uv + t * vec2<f32>(0.5, -0.5))
        + bright(uv + t * vec2<f32>(-0.5, 0.5)) + bright(uv + t * vec2<f32>(0.5, 0.5));
    sum += 0.5 * (bright(uv + t * vec2<f32>(-1.5, 0.0)) + bright(uv + t * vec2<f32>(1.5, 0.0))
        + bright(uv + t * vec2<f32>(0.0, -1.5)) + bright(uv + t * vec2<f32>(0.0, 1.5)));
    textureStore(level0, vec2<i32>(id.xy), vec4<f32>(sum.rgb / max(sum.a, 1.0e-4), 1.0));
}
