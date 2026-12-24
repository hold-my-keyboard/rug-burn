//! Everything solid: plastics, metals, wood, cloth, paper, stone. Textures if there are any, then fine
//! structure, slow variation, worn edges, scratches, fingerprints and dust.

import package::materials::bindings::{Toy, TEXTURED, albedo_at, albedo_size, noise_at, normal_at, orm_at};
import package::materials::gbuffer::{Pixel, CLASS_CLOTH, CLASS_COAT, CLASS_GLASS, CLASS_GLOW_THROUGH, MIN_ROUGHNESS};
import package::materials::noise::{noise2, noise3, pebbles, random2, visible};
import package::materials::relief::{FIBRES, PORES, SILVER, structure};
import package::materials::spot::{Spot, bumped, footprint, roughened, slope_uv, threads_seen, to_world};
import package::materials::wear::{DUST, corner, damage_at, dents, dusted, edge, fingerprints, scratches, sooty, unwiped};

/// Colour texture under the varnish seems to lie this deep (cm per unit of `optics.z`).
const VARNISH_BEND: f32 = 0.66;
/// Varnish and enamel run into the pores and leave this much of the relief below them.
const LEFT_OF_RELIEF: f32 = 0.4;
/// Threads too fine to draw are blurred over so many of their neighbours, which leaves one even colour.
const THREADS_BLENDED: f32 = 4.0;
/// How far fibres of wood shift the texture, in texels: bundles of them across the grain, single ones
/// along it.
const FRAYED: vec2<f32> = vec2(0.35, 1.5);

/// Dark years of the tree are redder as well, so they are a power of the colour.
const STREAKS: f32 = 0.34;
/// Safety glass breaks into shards this wide, with cracks this wide between them, in cm.
const SHARD: f32 = 0.13;
const CRACK: f32 = 0.007;

struct Layer {
    color: vec3<f32>,
    slope: vec3<f32>,
    /// Ambient occlusion, roughness, metallic.
    orm: vec3<f32>,
}

/// The texture set at a spot, tinted.
fn textured(s: Spot, toy: Toy) -> Layer {
    let tile = toy.tint.w;
    let threads = toy.maps.x;
    var at = s.uv;
    var blur = vec2(0.0);
    if threads > 0.0 {
        // From afar cloth is one even colour. Its threads would only make waves, see `threads_seen`.
        blur = (vec2(1.0) - threads_seen(s, threads)) * threads * THREADS_BLENDED;
    } else if toy.ids.w == FIBRES {
        at += frayed(s, toy, tile / albedo_size(s.slot));
    }
    let part = footprint(s, blur);
    let dx = part.dx / tile;
    let dy = part.dy / tile;
    // Grain under varnish shifts against the reflections on top of it.
    let down = dot(s.to_eye, s.normal);
    let sideways = vec2(dot(s.to_eye, s.tangent), -dot(s.to_eye, s.bitangent));
    let under = at - sideways * VARNISH_BEND * toy.optics.z / max(down, 0.35);
    let texel = albedo_at(s.slot, under / tile, dx, dy);
    let bump = normal_at(s.slot, at / tile, dx, dy) * 2.0 - 1.0;
    let up = sqrt(max(1.0 - dot(bump, bump), 0.05));
    var out: Layer;
    out.color = texel.rgb * mix(vec3(1.0), toy.tint.rgb, texel.a);
    out.slope = -(s.tangent * bump.x + s.bitangent * bump.y) / up;
    out.orm = orm_at(s.slot, at / tile, dx, dy);
    return out;
}

/// Shift of the texture in cm that dissolves its texels into fibres.
///
/// From a few centimetres away a pore of the floor is only some texels long, and one sees squares. Real
/// pores end in single fibres, so each fibre reads the texture a little further along the grain.
fn frayed(s: Spot, toy: Toy, texel: f32) -> vec2<f32> {
    let wide = toy.micro.x;
    let tall = wide * toy.micro.z;
    // Only where a texel covers more than the picture can show and the fibres can be drawn.
    let near = (1.0 - smoothstep(0.15, 0.4, s.pixel_long / texel)) * visible(wide, s.pixel_long);
    if near <= 0.0 {
        return vec2(0.0);
    }
    let bundle = noise2(vec2(s.uv.x / (wide * 2.6), s.uv.y / (tall * 0.4)), 46).x;
    let fibre = noise2(vec2(s.uv.x / wide, s.uv.y / tall), 45).x;
    return vec2(bundle, fibre) * FRAYED * texel * near;
}

/// Light and dark years of the tree, about -1..1: streaks along the grain, longer than any texture.
fn streaks(s: Spot) -> f32 {
    let wide = noise_at(s.slot, vec3(vec2(s.uv.x / 2.7, s.uv.y / 95.0) + s.dice.xy * 50.0, 3.0));
    let fine = noise_at(s.slot, vec3(vec2(s.uv.x / 0.8, s.uv.y / 38.0) + s.dice.yz * 50.0, 4.0));
    return wide * 0.65 + fine * 0.35;
}

fn solid(s: Spot, instance: u32, toy: Toy) -> Pixel {
    var color = toy.tint.rgb;
    var roughness = toy.base.x;
    var metallic = toy.base.y;
    var clearcoat = toy.base.w;
    var gloss = toy.optics.x;
    var slope = vec3(0.0);
    var hollow = 1.0;
    if (toy.ids.z & TEXTURED) != 0u {
        let t = textured(s, toy);
        color = t.color;
        slope = t.slope * select(1.0, LEFT_OF_RELIEF, toy.ids.y == CLASS_COAT);
        // The texture's gloss is that of the top layer: under varnish it belongs to the varnish.
        gloss *= t.orm.y / max(toy.base.x, 0.05);
        roughness = t.orm.y;
        metallic = t.orm.z;
        hollow = t.orm.x;
    }

    // Slow variation: no two boards, bricks or tyres look the same.
    let drift = noise_at(s.slot, s.field / toy.variation.x + s.dice * 31.0);
    let drift2 = noise_at(s.slot, s.field / (toy.variation.x * 0.31) + s.dice * 17.0 + 5.0);
    let slow = drift * 0.65 + drift2 * 0.35;
    let own = (s.dice.x - 0.5) * 1.2;
    color *= 1.0 + toy.variation.y * (slow + own);
    if toy.ids.w == PORES || toy.ids.w == FIBRES {
        color = pow(max(color, vec3(0.0)), vec3(1.0 + STREAKS * streaks(s)));
    }
    color *= vec3(1.0 + toy.variation.w * drift2, 1.0, 1.0 - toy.variation.w * drift2);
    roughness += toy.variation.z * slow;

    // Fine structure and moulding waviness. What the texture shows already is not drawn twice.
    let fine = structure(s, instance, toy.ids.w, toy.micro);
    let share = toy.maps.y;
    slope += fine.slope * share;
    color *= mix(1.0, fine.shade, share);
    roughness += fine.rough * share;
    if toy.micro.w > 0.0 {
        slope += to_world(instance, noise3(s.local / 1.7 + s.dice * 9.0).yzw) * toy.micro.w;
    }

    // The seam where the two halves of the mould met, around the widest part.
    if toy.edges.w > 0.0 {
        let line = parting_line(s, instance, toy.edges.w);
        slope += line.xyz;
        roughness += line.w * 0.1;
    }

    // Edges: polished by hands, lighter, and worn through where the coat is thin.
    let rim = edge(s);
    if rim > 0.0 {
        let ragged = noise3(s.local * 7.0 + 4.0).x * 0.6 + noise3(s.local * 19.0).x * 0.4;
        roughness -= rim * toy.edges.y * (0.75 + 0.25 * ragged);
        color = mix(color, min(color * 1.35 + 0.05, vec3(1.0)), rim * toy.edges.z);
        let through = smoothstep(0.35, 0.5, rim * toy.edges.x * 1.5 + ragged * 0.35 - 0.25);
        if toy.edges.x > 0.0 && through > 0.0 {
            color = mix(color, toy.accent.rgb, through);
            metallic = mix(metallic, toy.accent.w, through);
            roughness = mix(roughness, select(0.8, 0.42, toy.accent.w > 0.5), through);
            clearcoat *= 1.0 - through;
        }
    }
    color *= mix(1.0, 0.72, corner(s) * 0.8);

    // Hits: scuffs and folds on everything that is part of a vehicle.
    let hit = damage_at(s, vehicle_place(s), s.normal_local);
    var cracked = 0.0;
    if hit.x > 0.0 && toy.ids.y == CLASS_GLASS {
        let broken = shards(s, hit.x);
        slope += broken.xyz;
        cracked = broken.w;
    } else if hit.x > 0.0 {
        slope += dents(s, instance, hit.x * 0.6);
        let scuff = smoothstep(0.1, 0.6, hit.x * 1.2 + noise3(s.local * 6.0).x * 0.5 - 0.35);
        roughness = mix(roughness, max(roughness, 0.7), scuff);
        color = mix(color, min(color * 1.5 + 0.03, vec3(1.0)), scuff * 0.35);
        clearcoat *= 1.0 - scuff * 0.7;
    }
    let marks = scratches(s, toy.marks.x + hit.x * 0.5);
    slope += slope_uv(s, marks.slope) * toy.marks.y * 0.35;
    let touched = marks.amount * toy.marks.y * 0.3 + fingerprints(s, toy.marks.w) * 0.2;
    roughness += touched;
    gloss += touched * 0.6 + hit.x * 0.2;
    color = mix(color, min(color * 1.3 + 0.04, vec3(1.0)), marks.amount * toy.marks.y * 0.5 * (1.0 - metallic));
    if toy.ids.w == SILVER {
        let left = unwiped(s);
        color = mix(color, DUST, left.x);
        metallic *= 1.0 - left.x;
        roughness += 0.25 * left.x + 0.12 * left.y;
    }

    var p: Pixel;
    p.kind = toy.ids.y;
    p.reflectance = toy.base.z;
    p.emission = vec3(0.0);
    p.thickness = 0.0;
    if p.kind == CLASS_GLOW_THROUGH {
        // Thin at the edges, thick in the middle of a wall.
        p.thickness = saturate(toy.optics.x * (1.0 + 0.8 * rim) * (0.9 + 0.2 * slow));
    } else if p.kind == CLASS_GLASS {
        // Scratches and grease turn clear glass into haze, cracks into white lines.
        p.thickness = toy.optics.x * (1.0 - saturate(touched * 0.8 + cracked));
    } else if p.kind == CLASS_CLOTH {
        p.thickness = toy.optics.x;
        // Loose fibres catch light along the outline.
        let glance = 1.0 - saturate(dot(s.normal, s.to_eye));
        color = mix(color, min(color * 1.6 + 0.06, vec3(1.0)), glance * glance * glance * toy.optics.w);
    }
    p.color = color * mix(0.55, 1.0, hollow);
    let lost = fine.lost * share;
    p.roughness = roughened(clamp(roughness, MIN_ROUGHNESS, 1.0), lost);
    p.metallic = saturate(metallic);
    p.clearcoat = saturate(clearcoat);
    p.gloss = roughened(clamp(gloss, MIN_ROUGHNESS, 1.0), lost);
    p.normal = bumped(s.normal, slope);
    p = dusted(p, s, toy.marks.z);
    return sooty(p, s, hit.y);
}

/// Broken glass. xyz: slope of the shard in the world, so that every shard mirrors something else.
/// w: how much of a crack is here.
fn shards(s: Spot, hit: f32) -> vec4<f32> {
    // It breaks in patches that grow with every hit.
    let broken = smoothstep(0.0, 0.12, hit * 1.4 - 0.45 + noise3(s.local * 1.2 + s.dice * 9.0).x * 0.5);
    let seen = visible(SHARD, s.pixel);
    if broken * seen <= 0.0 {
        return vec4(0.0);
    }
    let p = s.uv / SHARD;
    let shard = pebbles(p, 97);
    // The middle of a shard is the same all over it and picks its tilt.
    let own = random2(vec2<i32>(floor((p - shard.zw) * 64.0)), 98);
    // A crack thinner than a pixel covers only part of it.
    let drawn = max(CRACK, s.pixel);
    let line = (1.0 - smoothstep(0.4, 1.0, shard.y * SHARD / drawn)) * CRACK / drawn;
    return vec4(slope_uv(s, (own.xy - 0.5) * 0.14), line) * broken * seen;
}

/// Parts of a vehicle that are not painted have no body box; a middle-sized car is close enough.
fn vehicle_place(s: Spot) -> vec3<f32> {
    return s.local / vec3(3.2, 2.4, 7.0);
}

/// xyz: slope in the world, w: how much of the line is here.
fn parting_line(s: Spot, instance: u32, strength: f32) -> vec4<f32> {
    let size = s.half_size;
    var axis = vec3(1.0, 0.0, 0.0);
    if size.y <= size.x && size.y <= size.z {
        axis = vec3(0.0, 1.0, 0.0);
    } else if size.z <= size.x {
        axis = vec3(0.0, 0.0, 1.0);
    }
    let across = 1.0 - abs(dot(s.normal_local, axis));
    let width = max(0.013, s.pixel);
    let x = dot(s.local - s.centre, axis) / width;
    if abs(x) > 2.0 || across < 0.4 {
        return vec4(0.0);
    }
    let ridge = exp2(-x * x * 2.0);
    let k = strength * across * visible(0.02, s.pixel);
    return vec4(to_world(instance, axis) * (-x * ridge) * 0.5 * k, ridge * k);
}
