// The last step, at output resolution: sharp picture and blur layers together, glow, exposure,
// colour, vignette, grain and the screen effects of the game.
import package::lens::shaders::bindings::{exposure_state, lens, linear_clamp, point_clamp};
import package::lens::shaders::base::{FLAG_BLOOM, FLAG_DOF, FLAG_MOTES, clamp_bright, hash12, luma};
import package::lens::shaders::focus::{blur_radii, depth_pixel, inverse_distance, ray_slope};
import package::lens::shaders::grade::{grade, tone_map};
import package::lens::shaders::local_light::burnt_in;
@if(SCREEN_FX) import package::lens::shaders::screen_fx::{
    after_tone, before_tone, displaced, split_colours
};

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var motion: texture_2d<f32>;
@group(1) @binding(3) var half_tex: texture_2d<f32>;
@group(1) @binding(4) var far_tex: texture_2d<f32>;
@group(1) @binding(5) var near_tex: texture_2d<f32>;
@group(1) @binding(6) var bloom_tex: texture_2d<f32>;
@group(1) @binding(7) var blend_before: texture_2d<f32>;
@group(1) @binding(8) var blend_after: texture_storage_2d<r16float, write>;
@group(1) @binding(9) var dest: texture_storage_2d<rgba16float, write>;
@group(1) @binding(10) var motes: texture_2d<f32>;
@group(1) @binding(11) var areas: texture_2d<f32>;

/// Share of the new frame in the steadied blur mask.
const MASK_BLEND: f32 = 0.12;
/// Blur radii (output pixels) between which the picture turns from the sharp to the blurred one.
const SHARP_BELOW: f32 = 0.55;
const BLURRED_ABOVE: f32 = 1.9;

/// How much a pixel takes of the far blur (x) and whether it belongs to a blurred thing in front
/// (y), 0 to 1. The depth buffer has a lower resolution than the picture and wobbles with the
/// sub-pixel offsets of the upscaler, so the far share is averaged over time: the outline of a
/// sharp car against the soft room then stands still.
fn blur_shares_at(pixel: vec2<u32>, uv: vec2<f32>) -> vec2<f32> {
    let p = depth_pixel(uv);
    let depth_size = vec2<f32>(textureDimensions(depth));
    let depths = textureGather(depth, point_clamp, p / depth_size);
    let radii = blur_radii(ray_slope(uv), inverse_distance(depths));
    let blends = smoothstep(vec4<f32>(SHARP_BELOW), vec4<f32>(BLURRED_ABOVE), radii);

    // Gather order: bottom left, bottom right, top right, top left.
    let f = fract(p - 0.5);
    let weights = vec4<f32>((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y));
    let now = dot(blends, weights);
    let lowest = min(min(blends.x, blends.y), min(blends.z, blends.w));
    let highest = max(max(blends.x, blends.y), max(blends.z, blends.w));

    var blend = now;
    if lens.flags.w != 0u {
        let before_uv = uv - textureLoad(motion, vec2<i32>(p), 0).xy;
        if all(before_uv > vec2<f32>(0.0)) && all(before_uv < vec2<f32>(1.0)) {
            let before = textureSampleLevel(blend_before, linear_clamp, before_uv, 0.0).r;
            blend = mix(clamp(before, lowest, highest), now, MASK_BLEND);
        }
    }
    textureStore(blend_after, vec2<i32>(pixel), vec4<f32>(blend, 0.0, 0.0, 1.0));
    let in_front = smoothstep(vec4<f32>(SHARP_BELOW), vec4<f32>(BLURRED_ABOVE), -radii);
    return vec2<f32>(blend, dot(in_front, weights));
}

/// A blur layer, smoothed over a few half resolution pixels: hides the pattern of the taps.
fn soft_sample(layer: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let t = 1.3 / lens.sizes.xy;
    return 0.25 * (textureSampleLevel(layer, linear_clamp, uv - t, 0.0)
        + textureSampleLevel(layer, linear_clamp, uv + t, 0.0)
        + textureSampleLevel(layer, linear_clamp, uv + vec2<f32>(t.x, -t.y), 0.0)
        + textureSampleLevel(layer, linear_clamp, uv + vec2<f32>(-t.x, t.y), 0.0));
}

@compute @workgroup_size(8, 8, 1)
fn composite(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<u32>(lens.sizes.xy);
    if any(id.xy >= size) {
        return;
    }
    let pixel = vec2<f32>(id.xy) + 0.5;
    let steady_uv = pixel / lens.sizes.xy;
    var uv = steady_uv;
    @if(SCREEN_FX) {
        uv = displaced(uv);
    }
    @else {
    }

    var c: vec3<f32>;
    @if(SCREEN_FX) {
        c = split_colours(src, half_tex, uv);
    }
    @else {
        c = clamp_bright(textureLoad(src, vec2<i32>(id.xy), 0).rgb);
    }

    if (lens.flags.x & FLAG_DOF) != 0u {
        let shares = blur_shares_at(id.xy, uv);
        if shares.y > 0.0 {
            // Below a blurred outline the sharp one must not show: take what is around it.
            c = mix(c, textureSampleLevel(half_tex, linear_clamp, uv, 0.0).rgb, shares.y);
        }
        let far = soft_sample(far_tex, uv);
        if far.a > 1.0e-3 {
            // An outline pixel holds some of the sharp thing: it keeps its own colour longer.
            c = mix(c, far.rgb / far.a, smoothstep(0.25, 1.0, shares.x));
        }
        let near = soft_sample(near_tex, uv);
        c = c * (1.0 - near.a) + near.rgb;
    }

    if (lens.flags.x & FLAG_MOTES) != 0u {
        c += textureSampleLevel(motes, linear_clamp, uv, 0.0).rgb;
    }
    let ev = exposure_state.ev;
    c *= exp2(ev - burnt_in(areas, uv, log2(max(luma(c), 1.0e-5)), ev));
    if (lens.flags.x & FLAG_BLOOM) != 0u {
        c += textureSampleLevel(bloom_tex, linear_clamp, uv, 0.0).rgb * lens.bloom.x;
    }

    // Light falls off towards the corners of a real lens too.
    let aspect = lens.sizes.x / lens.sizes.y;
    let from_middle = (steady_uv - 0.5) * vec2<f32>(min(aspect, 2.0), 1.0) * 2.0;
    let corner = dot(from_middle, from_middle) / (1.0 + min(aspect, 2.0) * min(aspect, 2.0));
    c *= 1.0 - lens.bloom.w * smoothstep(0.15, 1.15, corner);

    @if(SCREEN_FX) {
        c = before_tone(c, steady_uv);
    }
    @else {
    }
    c = tone_map(grade(c, lens.look.y, lens.look.z, lens.look.w));
    @if(SCREEN_FX) {
        c = after_tone(c, steady_uv, pixel);
    }
    @else {
    }

    // Film grain, strongest in the mid tones, and dither against banding in soft gradients. Both
    // are added as the eye sees brightness; 2 * sqrt(c) is the slope of a gamma of two.
    let scale = max(lens.sizes.y / 1440.0, 1.0);
    let frame = f32(lens.flags.z % 64u);
    let grain = hash12(floor(pixel / scale) + frame * vec2<f32>(37.0, 17.0)) - 0.5;
    let dither = hash12(pixel + frame * vec2<f32>(11.0, 47.0)) - 0.5;
    let shade = clamp(luma(c), 0.0, 1.0);
    let noise = grain * lens.look.x * (1.0 - 0.6 * shade) + dither / 255.0;
    c = clamp(c + 2.0 * sqrt(c + 1.0e-5) * noise, vec3<f32>(0.0), vec3<f32>(1.0));
    textureStore(dest, vec2<i32>(id.xy), vec4<f32>(c, 1.0));
}
