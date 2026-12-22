//! Things one looks into: marbles, puddles, and the garden behind the window.
//!
//! They are opaque to the renderer. What light does inside is worked out here and handed over as
//! colour, so it looks the same with and without rays; the smooth surface on top reflects for real.

import package::materials::bindings::globals;
import package::materials::bindings::Toy;
import package::materials::gbuffer::{Pixel, CLASS_GLOW_THROUGH, CLASS_STANDARD};
import package::materials::noise::{fbm3, noise2, noise3, pebbles, random3, visible};
import package::materials::spot::{Spot, bumped, to_local, to_world};
import package::materials::wear::{dusted, fingerprints, scratches};

const GLASS_BEND: f32 = 1.0 / 1.5;
const WATER_BEND: f32 = 1.0 / 1.34;
const SWIRL_STEPS: i32 = 24;
/// Divided by the colour of the liquid: the share of light one centimetre swallows, as an exponent.
/// Cola comes out brown and clear, oil nearly black.
const SWALLOWED: vec3<f32> = vec3(0.046, 0.022, 0.012);

/// Colour of one ribbon of the swirl.
fn ribbon_color(toy: Toy, index: f32, seed: f32) -> vec3<f32> {
    let r = random3(vec3(i32(index), i32(seed * 255.0), 41));
    if r.x < 0.45 {
        return toy.tint.rgb;
    }
    if r.x < 0.8 {
        return toy.accent.rgb;
    }
    return vec3(0.9, 0.88, 0.82);
}

fn marble(s: Spot, instance: u32, toy: Toy) -> Pixel {
    let radius = max(length(s.local - s.centre), 0.01);
    let entry = (s.local - s.centre) / radius;
    let n = normalize(s.normal_local);
    let eye = normalize(to_local(instance, s.to_eye));
    let ray = refract(-eye, n, GLASS_BEND);
    // The way through the ball, in radii.
    let chord = max(-2.0 * dot(entry, ray), 0.0);
    let seed = f32(toy.ids.x) + floor(s.dice.x * 6.0);
    let twist = 1.6 + 1.8 * s.dice.y;
    let ribbons = 3.0 + floor(s.dice.z * 3.0);
    let stride = chord / f32(SWIRL_STEPS);
    var light = vec3(0.0);
    var clear = 1.0;
    for (var i = 0; i < SWIRL_STEPS; i++) {
        let at = entry + ray * stride * (f32(i) + 0.5);
        let r = length(at.xz);
        let bend = noise3(at * 2.3 + seed * 3.1);
        let angle = atan2(at.z, at.x) + at.y * twist + bend.x * 0.35 + r * 1.3;
        let q = angle / 6.28318 * ribbons;
        let id = floor(q + 0.5);
        let off = abs(q - id) * 6.28318 / ribbons * r;
        // Ribbons run from the axis outwards, pinch at the poles and leave clear glass around them.
        let reach = (0.46 + 0.08 * bend.y) * sqrt(max(1.0 - at.y * at.y * 1.35, 0.0));
        let thick = 0.050 + 0.035 * bend.x;
        let density = (1.0 - smoothstep(thick * 0.5, thick, off)) * smoothstep(0.05, 0.13, r) * (1.0 - smoothstep(reach * 0.85, reach, r));
        if density > 0.0 {
            let index = id - ribbons * floor(id / ribbons);
            let shine = 0.72 + 0.45 * at.y;
            let covered = 1.0 - exp2(-density * stride * 26.0);
            light += clear * covered * ribbon_color(toy, index, seed) * shine;
            clear *= 1.0 - covered;
        }
        // Tiny bubbles.
        let cell = vec3<i32>(floor(at * 9.0));
        let dice = random3(cell + vec3(i32(seed) * 13, 0, 0));
        if dice.x > 0.93 {
            let d = length(fract(at * 9.0) - 0.3 - 0.4 * dice);
            light += clear * (1.0 - smoothstep(0.05, 0.16, d)) * 0.25;
        }
    }
    // Looking past the ribbons: tinted glass, bright where the light behind the ball is focused.
    let out_dir = normalize(entry + ray * chord + ray * 0.6);
    let up = to_world(instance, out_dir).y;
    let behind = mix(vec3(0.10, 0.09, 0.08), vec3(0.62, 0.66, 0.70), smoothstep(-0.9, 0.9, -up));
    let tinted = mix(vec3(0.86, 0.95, 0.90), toy.tint.rgb, 0.35);
    light += clear * behind * pow(tinted, vec3(0.4 + chord * 0.8));

    var p: Pixel;
    p.kind = CLASS_GLOW_THROUGH;
    p.color = saturate(light);
    let marks = scratches(s, toy.marks.x);
    p.roughness = 0.02 + 0.1 * fingerprints(s, toy.marks.w) + 0.12 * marks.amount;
    p.metallic = 0.0;
    p.reflectance = toy.base.z;
    p.clearcoat = 0.0;
    p.thickness = toy.optics.x * (0.5 + 0.5 * clear);
    p.emission = vec3(0.0);
    p.normal = s.normal;
    return dusted(p, s, toy.marks.z);
}

fn liquid(s: Spot, instance: u32, toy: Toy) -> Pixel {
    // The film is thin at its rim, where the mesh curves down to the floor.
    let height = (s.inside.y * 0.5 + 0.5) * toy.optics.z;
    let steep = 1.0 - saturate(s.normal.y);
    let depth = max(height * (1.0 - 0.7 * steep), 0.004);
    let ray = refract(-s.to_eye, s.normal, WATER_BEND);
    let way = depth * (1.0 + 1.0 / max(-ray.y, 0.3));
    let ripple = noise3(vec3(s.world.xz * 0.35, globals.time * 0.15));
    var slope = vec3(ripple.y, 0.0, ripple.z) * 0.006;
    // Caramel swallows blue first. Oil is so dark that nothing comes back from the floor.
    let swallowed = exp(-SWALLOWED / max(toy.tint.rgb, vec3(0.0002)) * way);
    let floor_color = vec3(0.50, 0.36, 0.22) * (0.9 + 0.2 * noise3(s.world * 0.6).x);
    var color = floor_color * swallowed + toy.tint.rgb * 0.5;
    // Froth along the rim and single bubbles.
    let foam_zone = smoothstep(0.55, 0.15, depth / toy.optics.z);
    let bubble = pebbles(s.world.xz / 0.16, 91);
    let shown = step(random3(vec3(vec2<i32>(floor(s.world.xz / 1.3)), 5)).x, 0.35 + 0.4 * foam_zone);
    let dome = (1.0 - smoothstep(0.30, 0.36, bubble.x)) * shown * foam_zone * visible(0.1, s.pixel);
    slope += vec3(bubble.z, 0.0, bubble.w) * -2.0 * dome;
    let film = smoothstep(0.24, 0.33, bubble.x) * dome;
    color = mix(color, vec3(0.55, 0.42, 0.28), film * 0.6);

    var p: Pixel;
    p.kind = CLASS_STANDARD;
    p.color = saturate(color);
    p.roughness = toy.base.x;
    p.metallic = 0.0;
    p.reflectance = 0.45;
    p.clearcoat = 0.0;
    p.thickness = 0.0;
    p.emission = vec3(0.0);
    p.normal = bumped(s.normal, slope);
    return p;
}

/// A summer afternoon, out of focus: sky, soft clouds, tree tops, a hedge.
fn garden(s: Spot, toy: Toy) -> Pixel {
    let h = s.inside.y * 0.5 + 0.5;
    let x = dot(s.world, normalize(vec3(s.normal.z, 0.0, -s.normal.x) + vec3(1e-4, 0.0, 0.0)));
    let clouds = fbm3(vec3(x / 46.0 + globals.time * 0.004, h * 3.4, 1.7)).x;
    let sky = mix(vec3(0.93, 1.02, 1.10), vec3(0.42, 0.66, 1.12), smoothstep(0.25, 1.0, h));
    var light = mix(sky, vec3(1.28, 1.24, 1.18), smoothstep(0.02, 0.55, clouds) * 0.8);
    let crowns = noise2(vec2(x / 21.0, 3.0), 101).x * 0.09 + noise2(vec2(x / 8.0, 9.0), 102).x * 0.035;
    let trees = 1.0 - smoothstep(-0.035, 0.035, h - 0.42 - crowns);
    let leaf = fbm3(vec3(x / 6.0, h * 22.0, 4.0)).x;
    let green = mix(vec3(0.10, 0.20, 0.05), vec3(0.42, 0.58, 0.17), saturate(leaf * 0.7 + 0.35 + (h - 0.3)));
    light = mix(light, green, trees);
    let hedge = 1.0 - smoothstep(-0.02, 0.02, h - 0.17 - noise2(vec2(x / 13.0, 1.0), 103).x * 0.012);
    light = mix(light, vec3(0.13, 0.22, 0.07) * (1.0 + 0.5 * leaf), hedge);

    var p: Pixel;
    p.kind = CLASS_STANDARD;
    p.color = vec3(0.0);
    p.roughness = 1.0;
    p.metallic = 0.0;
    p.reflectance = 0.0;
    p.clearcoat = 0.0;
    p.thickness = 0.0;
    p.emission = light * toy.optics.y;
    p.normal = s.normal;
    return p;
}
