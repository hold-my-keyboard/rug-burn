//! Denoiser passes 6 to 9: one round of the edge-avoiding blur. Each round looks about twice as far as
//! the one before, at four neighbours in a cross that every pixel turns its own way. A neighbour counts
//! if it lies in the same plane, faces the same way and is about as bright, where "about" follows from
//! how noisy the pixel still is: what has converged stays sharp.

import package::denoise::common::{
    Params, SOFT_DEPTH, alike, face_normal, lobe_pixels, lobe_weight, luma, near_enough, noise2,
    normal_weight, packed_normal, packed_roughness, packed_soft, plane_weight, position_at, strangers,
    unpack_meta,
};

struct Round {
    /// Distance to the neighbours in pixels.
    step: i32,
    number: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<uniform> round_: Round;
@group(0) @binding(2) var guide_texture: texture_2d<u32>;
@group(0) @binding(3) var slope_texture: texture_2d<f32>;
@group(0) @binding(4) var facts_texture: texture_2d<u32>;
@group(0) @binding(5) var diffuse_texture: texture_2d<f32>;
@group(0) @binding(6) var specular_texture: texture_2d<f32>;
@group(0) @binding(7) var out_diffuse: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var out_specular: texture_storage_2d<rgba16float, write>;

/// Difference in brightness that is accepted, in standard deviations of what is left of the noise.
const BRIGHT_DIFFUSE: f32 = 3.0;
const BRIGHT_SPECULAR: f32 = 2.0;
/// And as a share of the brightness: nobody sees less.
const BRIGHT_SHARE: f32 = 0.01;
/// Frames that count towards lowering the noise. Neighbouring frames share some of their errors.
const TRUSTED_FRAMES: f32 = 16.0;
const NORMAL_POWER: f32 = 24.0;
/// The pixel itself counts for as much as this many neighbours.
const MIDDLE: f32 = 2.0;

/// Frames after which a pixel only listens to its own plane. Before that, one at an outline also takes
/// what is about as far away, at this weight.
const YOUNG: f32 = 6.0;
const LOOSE: f32 = 0.25;

/// The four neighbours of a round, 1 to 4: a cross with this arm.
fn neighbour(i: i32, arm: vec2<f32>) -> vec2<i32> {
    let way = select(vec2<f32>(-arm.y, arm.x), arm, i < 3);
    return vec2<i32>(round(select(-way, way, (i & 1) == 1)));
}

@compute @workgroup_size(8, 8, 1)
fn atrous(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(params.size);
    let p = vec2<i32>(id.xy);
    if any(p >= size) { return; }
    let guide = textureLoad(guide_texture, p, 0).xy;
    let d = bitcast<f32>(guide.x);
    if d <= 0.0 {
        textureStore(out_diffuse, p, vec4<f32>(0.0));
        textureStore(out_specular, p, vec4<f32>(0.0));
        return;
    }
    let first = round_.number == 0u;
    let last = size - vec2<i32>(1);
    // A cross that always lies the same way weaves its own pattern into whatever is still noisy.
    let turn = noise2(p, params.frame * 8u + round_.number);
    let arm = vec2<f32>(cos(turn.x * 1.5707963), sin(turn.x * 1.5707963)) * f32(round_.step) * mix(0.8, 1.2, turn.y);

    // The middle comes first.
    var diffuse: array<vec4<f32>, 5>;
    var specular: array<vec4<f32>, 5>;
    var places: array<vec2<i32>, 5>;
    var noise = vec2<f32>(0.0);
    var noise_weight = 0.0;
    for (var i = 0; i < 5; i++) {
        let moved = select(neighbour(i, arm), vec2<i32>(0), i == 0);
        let q = clamp(p + moved, vec2<i32>(0), last);
        places[i] = q;
        diffuse[i] = textureLoad(diffuse_texture, q, 0);
        specular[i] = textureLoad(specular_texture, q, 0);
        if first {
            // The history stores the noise of one frame. What is left of it after averaging counts.
            let facts = unpack_meta(textureLoad(facts_texture, q, 0).x);
            diffuse[i].a /= clamp(facts.x, 1.0, TRUSTED_FRAMES);
            specular[i].a /= clamp(facts.y, 1.0, TRUSTED_FRAMES);
        }
        let weight = select(1.0, 2.0, i == 0);
        noise += vec2<f32>(diffuse[i].a, specular[i].a) * weight;
        noise_weight += weight;
    }
    noise = sqrt(max(noise / noise_weight, vec2<f32>(0.0)));

    let normal = packed_normal(guide.y);
    let roughness = packed_roughness(guide.y);
    let slope = textureLoad(slope_texture, p, 0).xy;
    let uv = (vec2<f32>(p) + 0.5) / params.size;
    let depth = params.right.w / d;
    let facing = abs(dot(face_normal(params, uv, depth, slope), normalize(position_at(params, uv, 1.0))));
    let facts = unpack_meta(textureLoad(facts_texture, p, 0).x);
    let lobe = max(lobe_pixels(params, roughness, facts.z, depth), 0.6);
    // A mirror has no noise and would only blur.
    let young = LOOSE * saturate(1.0 - facts.xy / YOUNG) * vec2<f32>(1.0, smoothstep(0.05, 0.25, roughness));

    let is_soft = packed_soft(guide.y);
    let play = select(0.0, SOFT_DEPTH / depth, is_soft);

    let middle_d = diffuse[0];
    let middle_s = specular[0];
    let bright_d = luma(middle_d.rgb);
    let bright_s = luma(middle_s.rgb);
    let accept_d = 1.0 / (BRIGHT_DIFFUSE * noise.x + BRIGHT_SHARE * bright_d + 1.0e-6);
    let accept_s = 1.0 / (BRIGHT_SPECULAR * noise.y + BRIGHT_SHARE * bright_s + 1.0e-6);

    var sum_d = middle_d * vec4<f32>(vec3<f32>(MIDDLE), MIDDLE * MIDDLE);
    var sum_s = middle_s * vec4<f32>(vec3<f32>(MIDDLE), MIDDLE * MIDDLE);
    var weight_d = MIDDLE;
    var weight_s = MIDDLE;
    for (var i = 1; i < 5; i++) {
        let q = places[i];
        let bits = textureLoad(guide_texture, q, 0).xy;
        if strangers(guide.y, bits.y) { continue; }
        let offset = vec2<f32>(q - p);
        let near = plane_weight(d, slope, offset, bitcast<f32>(bits.x), facing, play);
        let loose = young * near_enough(d, bitcast<f32>(bits.x));
        let cosine = dot(normal, packed_normal(bits.y));
        let facing_alike = select(normal_weight(cosine, NORMAL_POWER), 1.0, is_soft);
        let w_d = max(near * facing_alike, loose.x) * exp(-abs(luma(diffuse[i].rgb) - bright_d) * accept_d);
        let in_lobe = near * lobe_weight(cosine, roughness) * exp(-dot(offset, offset) / (2.0 * lobe * lobe));
        let w_s = max(in_lobe, loose.y) * alike(packed_roughness(bits.y), roughness, 8.0)
            * exp(-abs(luma(specular[i].rgb) - bright_s) * accept_s);
        sum_d += diffuse[i] * vec4<f32>(vec3<f32>(w_d), w_d * w_d);
        sum_s += specular[i] * vec4<f32>(vec3<f32>(w_s), w_s * w_s);
        weight_d += w_d;
        weight_s += w_s;
    }
    textureStore(out_diffuse, p, sum_d / vec4<f32>(vec3<f32>(weight_d), weight_d * weight_d));
    textureStore(out_specular, p, sum_s / vec4<f32>(vec3<f32>(weight_s), weight_s * weight_s));
}
