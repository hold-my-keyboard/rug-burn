//! Things that give light. `glow_of` reads the switch of the instance: 0 is off, 1 is normal.

import package::materials::bindings::globals;
import package::materials::bindings::{Toy, TEXTURED, albedo_at};
import package::materials::gbuffer::{Pixel, CLASS_GLASS, CLASS_GLOW_THROUGH, CLASS_STANDARD};
import package::materials::noise::{noise2, noise3, visible};
import package::materials::relief::{structure, WEAVE};
import package::materials::spot::{Spot, bumped, slope_uv, threads_seen, to_world};
import package::materials::wear::{fingerprints, sooty};

// Same numbers as `Lamp` in `recipe.rs`.
const LENS: u32 = 32u;
const HEAT: u32 = 33u;
const ENERGY: u32 = 34u;
const PLAIN_GLOW: u32 = 35u;
const SHADE: u32 = 36u;
const BULB: u32 = 37u;
const SCREEN: u32 = 38u;

/// Brightest value of a glow switch, see `Glow` in `state.rs`.
const GLOW_RANGE: f32 = 4.0;

fn glow_of(tag: u32) -> f32 {
    let code = (tag >> 7u) & 0xffffu;
    if code == 0u {
        return 1.0;
    }
    return f32(code - 1u) / 65534.0 * GLOW_RANGE;
}

/// Colour of glowing metal, 0 = dark, 1 = yellow-white, relative to its brightest.
fn heat_color(t: f32) -> vec3<f32> {
    let red = smoothstep(0.02, 0.45, t);
    let green = smoothstep(0.25, 1.0, t) * 0.62;
    let blue = smoothstep(0.65, 1.35, t) * 0.38;
    return vec3(red, green, blue) * (0.06 + 0.94 * t * t);
}

/// Brightness of a lens seen from the side, compared to looking into the beam.
const SIDE_GLOW: f32 = 0.10;
/// Brightness of the silver bowl around the bulb, compared to the bulb.
const BOWL_GLOW: f32 = 0.05;

fn pow2(x: f32) -> f32 {
    return x * x;
}

/// Where a lamp shines: along the thinnest side of its mesh, outwards.
fn lamp_axis(s: Spot, instance: u32) -> vec3<f32> {
    let size = s.half_size;
    var axis = vec3(0.0, 0.0, 1.0);
    if size.y < size.z && size.y < size.x {
        axis = vec3(0.0, 1.0, 0.0);
    } else if size.x < size.z {
        axis = vec3(1.0, 0.0, 0.0);
    }
    let outward = select(-1.0, 1.0, dot(s.normal_local, axis) >= 0.0);
    return normalize(to_world(instance, axis * outward));
}

fn glowing(s: Spot, instance: u32, toy: Toy) -> Pixel {
    let on = glow_of(s.tag);
    let facing = saturate(dot(s.normal, s.to_eye));
    let nits = toy.optics.y;
    var p: Pixel;
    p.kind = CLASS_STANDARD;
    p.color = toy.tint.rgb;
    p.roughness = toy.base.x;
    p.metallic = toy.base.y;
    p.reflectance = toy.base.z;
    p.clearcoat = 0.0;
    p.thickness = 0.0;
    p.emission = toy.tint.rgb * nits * on;
    var slope = vec3(0.0);
    let soot = f32(s.tag >> 27u) / 31.0;
    switch toy.ids.w {
        case LENS: {
            // Ribs and small prisms moulded into the inside of the lens break the lamp into bright
            // strips. When it is off one sees the bulb and the silver bowl behind it.
            let seen = min(threads_seen(s, 0.07).x, threads_seen(s, 0.16).y);
            let q = s.uv / vec2(0.07, 0.16);
            let f = fract(q) - 0.5;
            let rib = 1.0 - 4.0 * f.x * f.x;
            let brick = 1.0 - smoothstep(0.38, 0.5, abs(f.y));
            slope = slope_uv(s, vec2(-f.x * 1.1, -f.y * 0.35)) * seen;
            let strip = mix(0.75, 0.25 + 1.05 * rib * brick, seen);
            // The bowl throws the light forward: dazzling from the front, a lit glass from the side.
            let forward = lamp_axis(s, instance);
            let beam = smoothstep(0.55, 0.985, dot(forward, s.to_eye));
            // On a domed lens the middle shows the bulb, the rest only its light on the bowl.
            let off = 1.0 - pow2(saturate(dot(s.normal, forward)));
            let core = BOWL_GLOW + (1.0 - BOWL_GLOW) * exp2(-off * 34.0);
            p.emission *= strip * core * (SIDE_GLOW + (1.0 - SIDE_GLOW) * beam);
            p.kind = CLASS_GLASS;
            // The prisms scatter some of the light; from afar one sees their mean.
            p.thickness = toy.optics.x * mix(0.87, 0.7 + 0.3 * rib * brick, seen);
            p.roughness = toy.base.x;
        }
        case HEAT: {
            let patchy = noise3(s.local / 0.21).x;
            let t = on * (0.9 + 0.16 * patchy);
            p.emission = heat_color(t) * nits;
            // Cold: steel with the straw and blue colours of annealing.
            let anneal = 0.5 + 0.5 * noise3(s.local / 0.5 + 2.0).x;
            let straw = vec3(0.42, 0.30, 0.17);
            let blue = vec3(0.16, 0.19, 0.30);
            p.color = mix(vec3(0.27, 0.26, 0.25), mix(straw, blue, smoothstep(0.35, 0.8, anneal)), 0.6);
            p.metallic = 1.0;
            p.roughness = 0.42 + 0.14 * patchy;
        }
        case ENERGY: {
            // Slow plasma behind smooth glass: bright veins, a dim body.
            let flow = globals.time * 0.9;
            let a = noise3(s.local * 3.1 + vec3(0.0, flow, 0.0)).x;
            let b = noise3(s.local * 6.3 - vec3(flow * 1.3, 0.0, flow)).x;
            let vein = exp2(-abs(a + 0.5 * b) * 7.0);
            let rim = 1.0 - facing;
            p.emission *= 0.35 + 1.5 * vein + 0.9 * rim * rim;
            p.emission = mix(p.emission, vec3(dot(p.emission, vec3(0.33))) * 1.5, vein * 0.45);
            p.roughness = 0.15;
        }
        case SHADE: {
            // Cloth stretched over wire: threads show against the light, seams are dark.
            let cloth = structure(s, instance, WEAVE, vec4(0.055, 0.35, 1.0, 0.0));
            slope = cloth.slope;
            let slub = noise2(vec2(s.uv.x / 0.09, s.uv.y / 3.0), 81).x * 0.5 + noise2(vec2(s.uv.x / 3.0, s.uv.y / 0.09), 82).x * 0.5;
            let height = s.inside.y;
            // The bulb hangs in the middle: brightest there, warmer towards the ends.
            let near_bulb = exp2(-height * height * 1.9);
            p.emission *= (0.42 + 0.95 * near_bulb) * (0.8 + 0.2 * cloth.shade) * (1.0 + 0.22 * slub);
            p.emission *= mix(vec3(1.0, 0.80, 0.58), vec3(1.0), near_bulb);
            p.color = toy.tint.rgb * cloth.shade * (1.0 + 0.1 * slub);
            p.kind = CLASS_GLOW_THROUGH;
            p.thickness = 0.8;
            p.roughness = 0.9;
        }
        case BULB: {
            // Frosted glass: hot in the middle, softer towards the outline.
            p.emission *= 0.35 + 0.9 * facing;
            p.color = vec3(0.88, 0.87, 0.84);
        }
        case SCREEN: {
            // Rows of the display, visible when the camera is close.
            let row = threads_seen(s, 0.05).y;
            let f = fract(s.uv.y / 0.05) - 0.5;
            p.emission *= mix(1.0, 0.45 + 1.1 * (1.0 - 4.0 * f * f), row);
            if (toy.ids.z & TEXTURED) != 0u {
                let tile = toy.tint.w;
                let texel = albedo_at(s.slot, s.uv / tile, s.uv_dx / tile, s.uv_dy / tile);
                p.emission *= texel.rgb;
            }
            p.color = vec3(0.012);
            p.roughness = 0.12 + 0.2 * fingerprints(s, 1.0);
        }
        default: {
            // Glow-in-the-dark and coloured plastic, lit from within.
            let slow = noise3(s.local / 0.8 + s.dice * 10.0).x;
            let rim = 1.0 - facing;
            p.emission *= (0.8 + 0.12 * slow) * (0.75 + 0.6 * rim);
            p.kind = CLASS_GLOW_THROUGH;
            p.thickness = max(toy.optics.x, 0.4);
            slope = to_world(instance, noise3(s.local / 0.07).yzw) * 0.03 * visible(0.07, s.pixel);
        }
    }
    p.normal = bumped(s.normal, slope);
    if soot > 0.0 {
        p = sooty(p, s, soot);
        // What the soot covers does not shine through it.
        p.emission *= mix(1.0, 0.12, soot);
    }
    return p;
}
