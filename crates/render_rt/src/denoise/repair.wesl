//! Denoiser pass 5: shifts history where the light has changed, and fills pixels that know little (new
//! in view) from their neighbours. What leaves this pass is next frame's history.

import package::denoise::common::{
    Params, SOFT_DEPTH, TILE, alike, face_normal, lobe_pixels, lobe_weight, luma, near_enough, noise2,
    normal_weight, pack_meta, packed_normal, packed_roughness, packed_soft, plane_weight, position_at,
    strangers, unpack_meta,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var guide_texture: texture_2d<u32>;
@group(0) @binding(2) var slope_texture: texture_2d<f32>;
@group(0) @binding(3) var diffuse_texture: texture_2d<f32>;
@group(0) @binding(4) var specular_texture: texture_2d<f32>;
@group(0) @binding(5) var facts_texture: texture_2d<u32>;
@group(0) @binding(6) var diffuse_change: texture_2d<f32>;
@group(0) @binding(7) var specular_change: texture_2d<f32>;
@group(0) @binding(8) var linear_sampler: sampler;
@group(0) @binding(9) var out_diffuse: texture_storage_2d<rgba16float, write>;
@group(0) @binding(10) var out_specular: texture_storage_2d<rgba16float, write>;
@group(0) @binding(11) var out_facts: texture_storage_2d<r32uint, write>;

/// Pixels with fewer frames than this get help from their neighbours.
const SHORT: f32 = 4.0;
/// Neighbours asked, on a spiral of this radius in pixels for a pixel that knows nothing.
const TAPS: i32 = 10;
const REACH: f32 = 18.0;
const NORMAL_POWER: f32 = 8.0;
/// What a neighbour that is only about as far away counts, next to 1 for one in the same plane. A pixel
/// at the outline of a car, on a spoke or a wire has no other friends, and one ray alone is a dot. Where
/// there are better ones, this many change nothing.
const LOOSE: f32 = 0.05;
/// The same for reflections as clear as a mirror, which have no noise and would only blur.
const LOOSE_MIRROR: f32 = 0.2;
const GOLDEN_ANGLE: f32 = 2.399963;
/// A shifted history counts for no more frames than this.
const SHIFTED_LENGTH: f32 = 6.0;

struct Pixel {
    diffuse: vec4<f32>,
    specular: vec4<f32>,
    facts: vec3<f32>,
}

/// A pixel with the change of its tile put in.
fn pixel(q: vec2<i32>) -> Pixel {
    let tiles = vec2<f32>(textureDimensions(diffuse_change));
    let last = floor((params.size + f32(TILE - 1)) / f32(TILE)) - 0.5;
    let at = min((vec2<f32>(q) + 0.5) / f32(TILE), last) / tiles;
    let change_d = textureSampleLevel(diffuse_change, linear_sampler, at, 0.0);
    let change_s = textureSampleLevel(specular_change, linear_sampler, at, 0.0);
    var diffuse = textureLoad(diffuse_texture, q, 0);
    var specular = textureLoad(specular_texture, q, 0);
    var facts = unpack_meta(textureLoad(facts_texture, q, 0).x);
    diffuse = vec4<f32>(max(diffuse.rgb + change_d.rgb, vec3<f32>(0.0)), diffuse.a);
    specular = vec4<f32>(max(specular.rgb + change_s.rgb, vec3<f32>(0.0)), specular.a);
    facts.x = mix(facts.x, min(facts.x, SHIFTED_LENGTH), change_d.a);
    facts.y = mix(facts.y, min(facts.y, SHIFTED_LENGTH), change_s.a);
    return Pixel(diffuse, specular, facts);
}

@compute @workgroup_size(8, 8, 1)
fn repair(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.size);
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }
    let guide = textureLoad(guide_texture, p, 0).xy;
    let d = bitcast<f32>(guide.x);
    if d <= 0.0 {
        textureStore(out_diffuse, p, vec4<f32>(0.0));
        textureStore(out_specular, p, vec4<f32>(0.0));
        textureStore(out_facts, p, vec4<u32>(0u));
        return;
    }

    let here = pixel(p);
    var diffuse = here.diffuse;
    var specular = here.specular;
    let need = max(vec2<f32>(0.0), 1.0 - (here.facts.xy - 1.0) / (SHORT - 1.0));
    if max(need.x, need.y) > 0.0 {
        let normal = packed_normal(guide.y);
        let roughness = packed_roughness(guide.y);
        let slope = textureLoad(slope_texture, p, 0).xy;
        let uv = (vec2<f32>(p) + 0.5) / params.size;
        let depth = params.right.w / d;
        let facing = abs(dot(face_normal(params, uv, depth, slope), normalize(position_at(params, uv, 1.0))));
        let lobe = max(lobe_pixels(params, roughness, here.facts.z, depth), 1.5);
        let blurry = mix(LOOSE_MIRROR, 1.0, smoothstep(0.05, 0.25, roughness));
        let is_soft = packed_soft(guide.y);
        let play = select(0.0, SOFT_DEPTH / depth, is_soft);
        let last = size - vec2<i32>(1);
        let turn = noise2(p, params.frame);

        // The pixel itself counts for as much as it knows.
        var weights = max(here.facts.xy, vec2<f32>(0.25));
        var sum_d = vec4<f32>(diffuse.rgb * weights.x, 0.0);
        var sum_s = vec4<f32>(specular.rgb * weights.y, 0.0);
        var level = vec2<f32>(luma(diffuse.rgb), luma(specular.rgb));
        var first = level * weights;
        var second = level * level * weights;
        for (var i = 0; i < TAPS; i++) {
            // Closer together near the middle: what is seen through a small gap has no other friends.
            let radius = 1.0 + REACH * max(need.x, need.y) * (f32(i) + turn.x) / f32(TAPS);
            let angle = f32(i) * GOLDEN_ANGLE + turn.y * 6.2831853;
            let way = vec2<f32>(cos(angle), sin(angle)) * radius;
            let q = clamp(p + vec2<i32>(round(way)), vec2<i32>(0), last);
            let bits = textureLoad(guide_texture, q, 0).xy;
            let offset = vec2<f32>(q - p);
            let near = plane_weight(d, slope, offset, bitcast<f32>(bits.x), facing, play);
            let loose = LOOSE * near_enough(d, bitcast<f32>(bits.x));
            if max(near, loose) < 0.005 || strangers(guide.y, bits.y) { continue; }
            let other = pixel(q);
            let cosine = dot(normal, packed_normal(bits.y));
            let facing_alike = select(normal_weight(cosine, NORMAL_POWER), 1.0, is_soft);
            let w_d = max(near * facing_alike, loose) * clamp(other.facts.x, 0.25, SHORT);
            let in_lobe = near * lobe_weight(cosine, roughness) * exp(-dot(offset, offset) / (2.0 * lobe * lobe));
            let w_s = max(in_lobe, loose * blurry) * alike(packed_roughness(bits.y), roughness, 5.0)
                * clamp(other.facts.y, 0.25, SHORT);
            sum_d += vec4<f32>(other.diffuse.rgb * w_d, 0.0);
            sum_s += vec4<f32>(other.specular.rgb * w_s, 0.0);
            level = vec2<f32>(luma(other.diffuse.rgb), luma(other.specular.rgb));
            let w = vec2<f32>(w_d, w_s);
            first += level * w;
            second += level * level * w;
            weights += w;
        }
        let spread = max(second / weights - (first / weights) * (first / weights), vec2<f32>(0.0));
        let filled_d = sum_d.rgb / weights.x;
        let filled_s = sum_s.rgb / weights.y;
        diffuse = vec4<f32>(mix(diffuse.rgb, filled_d, need.x), max(diffuse.a, spread.x * need.x));
        specular = vec4<f32>(mix(specular.rgb, filled_s, need.y), max(specular.a, spread.y * need.y));
    }

    textureStore(out_diffuse, p, diffuse);
    textureStore(out_specular, p, specular);
    textureStore(out_facts, p, vec4<u32>(pack_meta(here.facts.x, here.facts.y, here.facts.z), 0u, 0u, 0u));
}
