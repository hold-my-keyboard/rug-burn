//! What a child's room does to things: polished and worn edges, scratches, dust, fingerprints, soot.

import package::materials::bindings::{noise_at, sharpen};
import package::materials::gbuffer::Pixel;
import package::materials::noise::{fbm3, noise2, noise3, random2, turned, visible};
import package::materials::spot::{Spot, to_world};

/// Edges sharper than this radius (cm) count as fully worn.
const SHARP_EDGE: f32 = 0.09;
const ROUND_EDGE: f32 = 0.7;
const DUST: vec3<f32> = vec3(0.40, 0.37, 0.33);
/// Single grains that cover less than this part of a surface leave its gloss alone.
const THIN_DUST: f32 = 0.015;
/// From ridge to ridge of a fingertip, in cm.
const RIDGE: f32 = 0.042;
/// Width of the strip along the frame of a mirror that the cloth does not reach, in cm.
const UNWIPED: f32 = 6.0;

/// 0 on flat parts, 1 on sharp outer edges.
fn edge(s: Spot) -> f32 {
    let k = smoothstep(1.0 / ROUND_EDGE, 1.0 / SHARP_EDGE, s.bend);
    return k * visible(SHARP_EDGE, s.pixel);
}

/// 0 on flat parts, 1 in tight inner corners.
fn corner(s: Spot) -> f32 {
    return smoothstep(1.0 / ROUND_EDGE, 1.0 / SHARP_EDGE, -s.bend) * visible(SHARP_EDGE, s.pixel);
}

struct Lines {
    /// How much of the pixel is scratched.
    amount: f32,
    slope: vec2<f32>,
}

/// Thin straight or slightly bent lines, one per grid cell. `size`: length and spacing in cm.
/// `chance`: part of the cells with a line. `width` in cm. `curl`: bend in parts of the spacing; with
/// more than 0.7 the most bent lines touch the border of their cell and end there as if cut off.
fn hairlines(p: vec2<f32>, size: vec2<f32>, chance: f32, width: f32, curl: f32, salt: i32, pixel: f32) -> Lines {
    let q = p / size;
    let id = vec2<i32>(floor(q));
    let r = random2(id, salt);
    if r.x > chance {
        return Lines(0.0, vec2(0.0));
    }
    let more = random2(id, salt + 77);
    // Position in the cell in cm, turned and bent a little so that neighbours are not parallel.
    var f = (fract(q) - 0.5) * size;
    let along = 2.0 * f.x / size.x;
    f.y -= size.y * ((r.z - 0.5) * 0.36 + along * (r.y - 0.5) * 0.3 + curl * (along * along - 0.3) * (more.x - 0.5));
    let half_length = size.x * (0.14 + 0.3 * more.y);
    let ends = 1.0 - smoothstep(half_length * 0.4, half_length, abs(f.x));
    let w = width * (0.5 + more.z);
    // A line thinner than a pixel covers only part of it.
    let drawn = max(w, pixel * 0.75);
    let across = f.y / drawn;
    let amount = (1.0 - smoothstep(0.3, 1.0, abs(across))) * ends * min(w / drawn, 1.0);
    return Lines(amount, vec2(0.0, clamp(across, -1.0, 1.0)) * amount);
}

/// Hairline scratches in three directions, with a few deep ones.
fn scratches(s: Spot, density: f32) -> Lines {
    var out = Lines(0.0, vec2(0.0));
    if density <= 0.0 || s.pixel > 0.12 {
        return out;
    }
    let shift = s.dice.xy * 40.0;
    for (var layer = 0; layer < 3; layer++) {
        let angle = 0.35 + f32(layer) * 1.27 + s.dice.z * 6.0;
        let size = vec2(1.3 + f32(layer) * 0.9, 0.16 + f32(layer) * 0.13);
        let p = turned(s.uv + shift, angle);
        let line = hairlines(p, size, density, 0.006 + 0.003 * f32(layer), 0.7, 40 + layer, s.pixel);
        out.amount = max(out.amount, line.amount);
        out.slope += turned(line.slope, -angle);
    }
    return out;
}

/// Smudged spots where fingers held the thing, with the ridges of the fingertip.
fn fingerprints(s: Spot, strength: f32) -> f32 {
    if strength <= 0.0 || s.pixel_long > 0.15 {
        return 0.0;
    }
    let grid = 2.9;
    let q = s.uv / grid + s.dice.yz * 9.0;
    let id = vec2<i32>(floor(q));
    let r = random2(id, 61);
    if r.x > 0.38 {
        return 0.0;
    }
    let f = turned((fract(q) - 0.5) * grid, r.y * 6.283) / vec2(0.55, 0.78);
    let press = noise2(f * 2.1 + r.zy * 30.0, 62).x;
    let spot = 1.0 - smoothstep(0.45, 1.0, length(f) + press * 0.35);
    if spot <= 0.0 {
        return 0.0;
    }
    // Ridges flow around the core of the print in loops that slow noise pulls out of shape.
    let bent = f + noise2(f * 1.3 + r.xz * 20.0, 63).yz * 0.16;
    let loops = length(vec2(bent.x, max(bent.y, 0.0) * 0.75 + min(bent.y, 0.0) * 0.35));
    let ridge = 0.5 + 0.5 * sin(loops * 78.0);
    // Ridges are as regular as threads, see `threads_seen`.
    let lines = mix(0.5, ridge, smoothstep(2.0, 4.0, RIDGE * sharpen() / s.pixel_long));
    return spot * (0.35 + 0.65 * lines) * (0.7 + 0.3 * press) * strength;
}

/// Dust lies on what faces up, thicker in corners, wiped off edges, with a few fibres in it.
fn dusted(p_in: Pixel, s: Spot, amount: f32) -> Pixel {
    var p = p_in;
    if amount <= 0.0 {
        return p;
    }
    let up = smoothstep(0.55, 0.95, s.normal.y);
    let lies = up + 0.5 * corner(s);
    // On a wall there is too little of it to see where it is thicker.
    var patches = 0.62;
    if lies > 0.0 {
        patches += 0.38 * noise_at(s.slot, s.field / 4.3 + s.dice * 20.0);
    }
    var cover = amount * patches * (lies + 0.04) * (1.0 - 0.7 * edge(s)) * 0.55;
    // Single grains, lighter than the film between them.
    var grain = visible(0.028, s.pixel_long);
    if grain > 0.0 {
        grain *= noise3(s.world / 0.028).x;
    }
    cover = saturate(cover * (1.0 + 0.45 * grain) + up * amount * 0.5 * smoothstep(0.62, 0.8, grain));
    if up > 0.0 && s.pixel_long < 0.06 {
        for (var layer = 0; layer < 2; layer++) {
            let angle = 1.1 + 2.2 * f32(layer);
            let q = turned(s.world.xz, angle);
            let fibre = hairlines(q, vec2(1.9, 0.8), 0.35 * saturate(amount * 1.6), 0.007, 1.3, 71 + layer, s.pixel);
            cover = max(cover, fibre.amount * up * 0.85);
        }
    }
    p.color = mix(p.color, DUST, cover * 0.75);
    // A film of dust dulls a surface long before it hides it. The little that sticks to a wall or a
    // window does not: that would make frosted glass of every mirror.
    let dull = sqrt(max(cover - THIN_DUST, 0.0));
    p.roughness = mix(p.roughness, 0.95, dull);
    p.gloss = mix(p.gloss, 0.6, dull);
    p.metallic *= 1.0 - cover;
    p.clearcoat *= 1.0 - cover;
    p.thickness *= 1.0 - cover;
    return p;
}

/// A mirror is wiped now and then, but nobody gets into the corners. x: dust, y: marks of fingers. Both
/// lie near the frame, the rest of the glass is clean.
fn unwiped(s: Spot) -> vec2<f32> {
    // To the nearest edge of the pane. Its front and back do not count as edges.
    let away = (vec3(1.0) - abs(s.inside)) * s.half_size + abs(s.normal_local) * 1000.0;
    let edge_away = max(min(away.x, min(away.y, away.z)), 0.0);
    if edge_away > UNWIPED * 1.3 {
        return vec2(0.0);
    }
    let strip = 1.0 - smoothstep(0.0, UNWIPED, edge_away);
    let dust = strip * strip * (0.06 + 0.05 * noise3(s.local / 2.3).x);
    // Whoever slides the door takes it by the frame and touches the glass next to it, here and there.
    let held = smoothstep(0.8, 2.0, edge_away) * (1.0 - smoothstep(UNWIPED * 0.6, UNWIPED * 1.3, edge_away));
    let rare = smoothstep(0.25, 0.5, noise3(s.local / 9.0 + 4.0).x);
    return vec2(dust, fingerprints(s, held * rare));
}

/// Black film from fire and explosions, 0..1.
fn sooty(p_in: Pixel, s: Spot, amount: f32) -> Pixel {
    var p = p_in;
    if amount <= 0.0 {
        return p;
    }
    let cloud = fbm3(s.local * 0.9 + 3.0).x;
    let fine = noise3(s.local * 7.0).x;
    let cover = smoothstep(0.0, 0.55, amount * 1.5 - 0.5 + cloud * 0.75 + fine * 0.12) * saturate(amount * 3.0);
    let ash = smoothstep(0.35, 0.8, fine) * 0.25;
    p.color = mix(p.color, vec3(0.012 + 0.07 * ash), cover * 0.94);
    p.roughness = mix(p.roughness, 0.92, cover);
    p.gloss = mix(p.gloss, 0.8, cover);
    p.metallic *= 1.0 - cover;
    p.clearcoat *= 1.0 - cover;
    p.reflectance = mix(p.reflectance, 0.2, cover);
    p.thickness *= 1.0 - cover;
    return p;
}

/// Damage of the part of a vehicle the pixel is on, 0..1, and soot. See `state.rs` for the bits.
fn damage_at(s: Spot, position: vec3<f32>, outward: vec3<f32>) -> vec2<f32> {
    if (s.tag >> 7u) == 0u {
        return vec2(0.0);
    }
    let unit = 1.0 / 15.0;
    let front = f32((s.tag >> 7u) & 15u) * unit;
    let rear = f32((s.tag >> 11u) & 15u) * unit;
    let left = f32((s.tag >> 15u) & 15u) * unit;
    let right = f32((s.tag >> 19u) & 15u) * unit;
    let top = f32((s.tag >> 23u) & 15u) * unit;
    let soot = f32(s.tag >> 27u) / 31.0;
    // -Z is forward, +X is right.
    let p = position;
    var d = front * smoothstep(-0.12, -0.42, p.z);
    d = max(d, rear * smoothstep(0.12, 0.42, p.z));
    d = max(d, left * smoothstep(-0.18, -0.42, p.x) * (0.4 + 0.6 * smoothstep(0.2, 0.7, -outward.x)));
    d = max(d, right * smoothstep(0.18, 0.42, p.x) * (0.4 + 0.6 * smoothstep(0.2, 0.7, outward.x)));
    d = max(d, top * smoothstep(0.5, 0.85, p.y) * (0.4 + 0.6 * smoothstep(0.2, 0.8, outward.y)));
    return vec2(d, soot);
}

/// Creases and dents of beaten sheet, as a world-space slope.
fn dents(s: Spot, instance: u32, amount: f32) -> vec3<f32> {
    if amount <= 0.0 {
        return vec3(0.0);
    }
    let a = noise3(s.local * 1.25 + 8.0);
    let b = noise3(s.local * 2.9 + 1.0);
    // Folding the noise at zero gives sharp creases between smooth hollows.
    let fold = a.yzw * sign(a.x) * 0.55 + b.yzw * sign(b.x) * 0.3;
    return to_world(instance, fold) * amount * 0.55;
}
