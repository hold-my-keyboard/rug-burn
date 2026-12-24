//! Deep pile. The mesh is the ground things stand on; the vertex shader lifts it to the tips of the
//! pile, and each pixel walks down between the tufts and writes the depth where it stops. So tyres
//! sink in, and the ray-traced scene, which only knows the ground, still agrees with physics.

import package::materials::bindings::globals;
import package::materials::bindings::{Toy, TEXTURED, albedo_at, height_at, height_size, noise_at, normal_at, orm_at, sharpen};
import package::materials::gbuffer::{Pixel, CLASS_CLOTH};
import package::materials::noise::{noise2, noise3, pebbles, random2, visible};
import package::materials::spot::{Spot, bumped, footprint, slope_uv};
import package::materials::wear::dusted;

const TUFT: f32 = 0.30;
/// Thickness of a loose fibre.
const FIBRE: f32 = 0.022;
/// Rendered pixels of this size (cm) show single tufts. For those of the second size the tufts have
/// melted into an even, woolly surface: drawn one by one they would look like the grain of a stone.
const TUFTS_CLEAR: f32 = 0.035;
const TUFTS_GONE: f32 = 0.12;
/// From there on colour and shape are blurred over this much of the pile, in cm. A bit less than the
/// 0.8 from tuft to tuft, so that a soft trace of them stays.
const FAR_BLUR: f32 = 0.6;
/// How deep the eye gets into the pile on average, in parts of its depth.
const MEAN_DEPTH: f32 = 0.35;
/// Share of the light that reaches the roots and the tips, and the mean over the whole pile, which
/// belongs to the texture: with it near and far are equally bright.
const ROOT_LIGHT: f32 = 0.42;
const TIP_LIGHT: f32 = 1.05;
const MEAN_LIGHT: f32 = 0.95;
/// Light that comes back from deep in the wool has met more of it and has more of its colour.
const DEEP_COLOR: f32 = 0.35;
/// Even steps on the way down until the eye is inside a yarn, and closer looks from there on.
const MOST_STEPS: f32 = 18.0;
const FEWEST_STEPS: f32 = 8.0;
const CLOSER_LOOKS: i32 = 2;

struct Fur {
    pixel: Pixel,
    /// Where the pixel ended up, in the world.
    world: vec3<f32>,
}

/// Height of the pile, 1 = tip.
fn pile_height(s: Spot, toy: Toy, uv: vec2<f32>, lod: f32) -> f32 {
    if (toy.ids.z & TEXTURED) != 0u {
        return height_at(s.slot, uv / toy.tint.w, lod);
    }
    // Tufts that lean and split into strands.
    let sway = noise2(uv * 0.55, 111);
    let p = uv / TUFT + sway.yz * 0.35;
    let t = pebbles(p, 112);
    let strand = noise2(vec2(atan2(t.z, t.w) * 3.2 + random2(vec2<i32>(floor(p)), 113).x * 9.0, t.x * 2.1), 114).x;
    let dome = saturate(1.08 - t.x * t.x * 1.55);
    return saturate(dome * (0.86 + 0.20 * strand));
}

fn fur(s: Spot, toy: Toy, frag: vec2<f32>) -> Fur {
    let depth = toy.optics.z;
    let down = max(dot(s.to_eye, s.normal), 0.12);
    // Texture shift in cm for one cm of depth.
    let drift = -vec2(dot(s.to_eye, s.tangent), -dot(s.to_eye, s.bitangent)) / down;
    // The mean of the short and the long side of a rendered pixel.
    let pixel = sqrt(s.pixel * s.pixel_long) / sharpen();
    let near = 1.0 - smoothstep(TUFTS_CLEAR, TUFTS_GONE, pixel);
    let lod = log2(max(pixel / (toy.tint.w / height_size(s.slot)), 1.0));

    var t = MEAN_DEPTH;
    var h = 1.0 - MEAN_DEPTH;
    if near > 0.0 {
        let steps = floor(mix(MOST_STEPS, FEWEST_STEPS, down) * (0.35 + 0.65 * near));
        // A different start every frame turns the steps into noise that the upscaler averages out.
        let jitter = fract(52.9829189 * fract(dot(frag + 5.588238 * f32(globals.frame_count % 64u), vec2(0.06711056, 0.00583715))));
        var before = 0.0;
        var gap_before = 1.0;
        for (var i = 0.0; i < steps; i += 1.0) {
            let at = (i + jitter) / steps;
            let ground = pile_height(s, toy, s.uv + drift * depth * at, lod);
            let gap = (1.0 - at) - ground;
            if gap <= 0.0 {
                // The surface lies between the last two steps. Straight lines through what is known find it.
                var above = vec2(before, gap_before);
                var below = vec2(at, gap);
                t = mix(above.x, below.x, above.y / max(above.y - below.y, 1e-4));
                for (var look = 0; look < CLOSER_LOOKS; look++) {
                    let left = (1.0 - t) - pile_height(s, toy, s.uv + drift * depth * t, lod);
                    if left > 0.0 {
                        above = vec2(t, left);
                    } else {
                        below = vec2(t, left);
                    }
                    t = mix(above.x, below.x, above.y / max(above.y - below.y, 1e-4));
                }
                break;
            }
            before = at;
            gap_before = gap;
            t = at;
        }
        t = mix(MEAN_DEPTH, t, near);
        h = 1.0 - t;
    }

    let uv = s.uv + drift * depth * t;
    var color = toy.tint.rgb;
    var slope = vec2(0.0);
    var hollow = 1.0;
    if (toy.ids.z & TEXTURED) != 0u {
        let tile = toy.tint.w;
        let part = footprint(s, vec2((1.0 - near) * FAR_BLUR));
        let dx = part.dx / tile;
        let dy = part.dy / tile;
        let texel = albedo_at(s.slot, uv / tile, dx, dy);
        color = texel.rgb * mix(vec3(1.0), toy.tint.rgb, texel.a);
        let bump = normal_at(s.slot, uv / tile, dx, dy) * 2.0 - 1.0;
        slope = vec2(-bump.x, bump.y) / sqrt(max(1.0 - dot(bump, bump), 0.05));
        hollow = orm_at(s.slot, uv / tile, dx, dy).x;
    } else {
        let yarn = random2(vec2<i32>(floor(uv / TUFT)), 115);
        color *= 1.0 + 0.28 * (yarn.x - 0.5) * near;
        // Slope of the pile where the walk stopped.
        let e = max(0.02, s.pixel);
        let here = pile_height(s, toy, uv, lod);
        let du = pile_height(s, toy, uv + vec2(e, 0.0), lod) - here;
        let dv = pile_height(s, toy, uv + vec2(0.0, e), lod) - here;
        slope = clamp(vec2(du, dv) / e * depth, vec2(-1.6), vec2(1.6)) * near;
    }
    // Loose fibres on the yarn, finer than the texture. On the steep sides of a yarn the texture is
    // pulled long, there they have to do most of the work.
    let wool_seen = visible(FIBRE, s.pixel) * (1.0 + saturate(length(slope) * 0.6));
    if wool_seen > 0.0 {
        let wool = noise3(vec3(uv.x, t * depth, uv.y) / FIBRE + 3.0);
        color *= 1.0 + 0.22 * wool.x * wool_seen;
        slope += wool.yw * 0.3 * wool_seen;
    }
    // Trodden and brushed areas lie differently and look lighter or darker.
    let brushed = noise_at(s.slot, s.world / 13.0) * 0.6 + noise_at(s.slot, s.world / 4.1 + 7.0) * 0.4;
    color *= 1.0 + toy.variation.y * brushed;
    // Less light reaches the roots, but wool is no cave: they are a darker, warmer wool, not black.
    let open = mix(MEAN_LIGHT, mix(ROOT_LIGHT, TIP_LIGHT, smoothstep(0.0, 0.95, h)), near) * mix(0.7, 1.0, hollow);
    let deep = saturate(1.0 - open);
    let glance = 1.0 - saturate(dot(s.normal, s.to_eye));
    color = pow(max(color, vec3(0.0)), vec3(1.0 + DEEP_COLOR * deep * near)) * open * (1.0 + 0.35 * glance * glance);

    var out: Fur;
    var p: Pixel;
    p.kind = CLASS_CLOTH;
    p.color = saturate(color);
    p.roughness = 0.95;
    p.metallic = 0.0;
    p.reflectance = 0.3;
    p.clearcoat = 0.0;
    p.thickness = toy.optics.x * open;
    p.emission = vec3(0.0);
    p.normal = bumped(s.normal, slope_uv(s, slope) * 0.85 + slope_uv(s, vec2(brushed, -brushed)) * 0.12);
    out.pixel = dusted(p, s, toy.marks.z);
    out.world = s.world - s.to_eye * (depth * t / down);
    return out;
}
