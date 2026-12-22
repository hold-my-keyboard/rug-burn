//! Die-cast car paint, bottom to top: zinc, primer, base coat with metal flake, stripes, stickers,
//! clear coat; then what driving and fighting did to it.
//!
//! Everything is laid out in body space: origin on the ground under the middle, -Z forward.

import package::materials::bindings::{Toy, STICKERS};
import package::materials::gbuffer::{Pixel, CLASS_COAT};
import package::materials::noise::{noise2, noise3, random2, random3, turned, visible};
import package::materials::spot::{Spot, bumped, slope_uv, to_local, to_world};
import package::materials::wear::{damage_at, dents, dusted, edge, fingerprints, scratches, sooty};
import package::materials::sticker::sticker_shape;

/// Diameter of the flakes in cm.
const FLAKE_SIZE: f32 = 0.003;
/// How far flakes lean from the surface they lie in. More spreads the glitter over the whole car.
const FLAKE_TILT: f32 = 0.55;
/// Cosine of the angle within which a flake throws the sun into the eye.
const GLINT_CONE: f32 = 0.988;
const ZINC: vec3<f32> = vec3(0.40, 0.41, 0.42);
const PRIMER: vec3<f32> = vec3(0.50, 0.49, 0.46);
/// Scrapes are strewn over cells of this size (cm, along and across); so many of the cells have one where
/// the car is wrecked.
const SCRAPE_CELL: vec2<f32> = vec2(2.2, 1.3);
const SCRAPE_CHANCE: f32 = 0.6;
/// Width of a single streak in a scrape, in cm.
const SCRAPE_STREAK: f32 = 0.03;

fn band(x: f32, lo: f32, hi: f32, soft: f32) -> f32 {
    return smoothstep(lo - soft, lo + soft, x) * (1.0 - smoothstep(hi - soft, hi + soft, x));
}

/// How much of the accent colour is on a spot. x: accent, y: thin outline around it.
fn stripes(pattern: u32, p: vec3<f32>, size: vec3<f32>, out_dir: vec3<f32>, soft: f32) -> vec2<f32> {
    let f = p / size;
    let side = abs(p.x);
    // 0 at the nose, 1 at the tail.
    let t = f.z + 0.5;
    let on_side = step(0.55, abs(out_dir.x));
    switch pattern {
        case 1u: {
            let w = size.x;
            return vec2(band(side, 0.055 * w, 0.175 * w, soft), band(side, 0.19 * w, 0.2 * w, soft) * 0.8);
        }
        case 2u: {
            let w = size.x;
            return vec2(band(side, -1.0, 0.13 * w, soft) + band(side, 0.155 * w, 0.17 * w, soft), 0.0);
        }
        case 3u: {
            let middle = 0.40 + 0.10 * t;
            let half_height = mix(0.0, 0.15, smoothstep(0.05, 1.0, t));
            let h = abs(f.y - middle);
            let shown = step(0.3, abs(f.x));
            let s = soft / size.y;
            return vec2(
                1.0 - smoothstep(half_height - s, half_height + s, h),
                band(h, half_height + 0.025, half_height + 0.04, s) * step(0.02, half_height),
            ) * shown;
        }
        case 4u: {
            // Arrow heads pointing forward, on the bonnet, roof and flanks.
            let arm = select(side, abs(p.y - 0.45 * size.y) * 1.3, on_side > 0.5);
            let pitch = 0.17 * size.z;
            let q = (p.z - arm * 0.9) / pitch;
            let x = abs(fract(q) - 0.5) * pitch;
            let shown = 1.0 - smoothstep(0.62, 0.64, t);
            return vec2(1.0 - smoothstep(pitch * 0.25 - soft, pitch * 0.25 + soft, x), 0.0) * shown;
        }
        case 5u: {
            return flames(p, size, t, on_side, soft);
        }
        case 6u: {
            // Dips behind the front wheels like on cars of the fifties.
            let line = 0.47 - 0.10 * smoothstep(0.2, 0.75, t);
            let s = soft / size.y;
            return vec2(1.0 - smoothstep(line - s, line + s, f.y), band(f.y, line + 0.015, line + 0.035, s));
        }
        case 7u: {
            let check = 0.052 * size.z;
            let q = select(vec2(p.x, p.z), vec2(p.y, p.z), on_side > 0.5) / check;
            let odd = f32((i32(floor(q.x)) + i32(floor(q.y))) & 1);
            // Blend across the borders of the squares over one pixel.
            let blur = smoothstep(0.5 - soft / check, 0.5, max(abs(fract(q.x) - 0.5), abs(fract(q.y) - 0.5)));
            let squares = mix(odd, 0.5, blur);
            // The squares break up towards the front.
            let cell = random3(vec3(vec2<i32>(floor(q)), 91)).x;
            let shown = step(cell * 0.35 + 0.52, t);
            return vec2(squares * shown, 0.0);
        }
        default: {
            return vec2(0.0);
        }
    }
}

/// Tongues licking back from the nose, bent by the wind.
fn flames(p: vec3<f32>, size: vec3<f32>, t: f32, on_side: f32, soft: f32) -> vec2<f32> {
    let lane = select(p.x, p.y * 1.1, on_side > 0.5) + 0.16 * sin(t * 13.0 + 0.7) * smoothstep(0.1, 0.5, t);
    let pitch = 0.52;
    let q = lane / pitch + 0.25;
    let id = i32(floor(q));
    let r = random3(vec3(id, i32(on_side), 17));
    let x = abs(fract(q) - 0.5) * 2.0;
    let reach = 0.26 + 0.34 * r.x;
    // Wide at the root, a hooked point at the end.
    let width = sqrt(saturate(1.0 - (t - 0.12) / reach));
    let distance = (width - x) * pitch * 0.5;
    let root = 1.0 - smoothstep(0.10, 0.12, t);
    let fill = max(smoothstep(-soft, soft, distance) * step(t, 0.12 + reach), root);
    let line = band(distance, -0.05, 0.0, soft) * (1.0 - root) * step(t, 0.14 + reach);
    return vec2(fill, line);
}

/// What the flakes in the base coat do to its colour. x: fine grain around 0, y: single flakes that
/// throw the sun into the eye.
///
/// Flakes sit in the colour and not in the normal: the lacquer above them stays smooth, and the
/// denoiser cannot smear them. Each has its own tilt, so they light up and go out as the car turns,
/// but only around the reflection of the sun; anywhere else bright dots look like dust.
fn flakes(s: Spot, instance: u32, sun: vec3<f32>) -> vec2<f32> {
    let level = max(log2(s.pixel * 1.3 / FLAKE_SIZE), 0.0);
    let step = floor(level);
    let mirror = normalize(to_local(instance, s.to_eye + sun));
    let near = flake_layer(s, mirror, i32(step)) * calm(step);
    let far = flake_layer(s, mirror, i32(step) + 1) * calm(step + 1.0);
    let glints = select(0.0, 1.0, dot(sun, sun) > 0.0);
    return mix(near, far, level - step) * vec2(1.0, glints);
}

/// The more flakes share a pixel, the more they average out. Bright ones stay visible longer.
fn calm(level: f32) -> vec2<f32> {
    return vec2(exp2(-level), exp2(-0.6 * level));
}

/// `mirror`: where a flake has to face to reflect the sun into the eye.
fn flake_layer(s: Spot, mirror: vec3<f32>, level: i32) -> vec2<f32> {
    let p = s.local / (FLAKE_SIZE * exp2(f32(level))) + 0.37;
    let cell = floor(p);
    let id = vec3<i32>(cell) + vec3(0, 0, level * 5003);
    let tilt = random3(id) - 0.5;
    let r = random3(id.zxy + vec3(911, 3, 77));
    // Round, anywhere in their cell. How deep the surface cuts through the cell must not matter, or
    // rings like the lines of a map appear on gently curved sheet metal.
    let away = p - cell - 0.5 - (r - 0.5) * 0.35;
    let disc = 1.0 - smoothstep(0.30, 0.56, length(away - s.normal_local * dot(away, s.normal_local)));
    let facing = dot(normalize(s.normal_local + tilt * 2.0 * FLAKE_TILT), mirror);
    let glint = saturate((facing - GLINT_CONE) / (1.0 - GLINT_CONE));
    return vec2(r.x - 0.5, glint * (0.3 + 0.7 * r.z)) * disc;
}

struct Scrape {
    /// How much of the paint is gone.
    ground: f32,
    /// In the space of the mesh.
    slope: vec3<f32>,
}

/// Where something ground past the car: here and there a bundle of ragged streaks with a place, a length
/// and a direction of its own. Single lines in even rows would look like a grid drawn on the car.
fn scrapes(s: Spot, hit: f32) -> Scrape {
    let none = Scrape(0.0, vec3(0.0));
    let chance = SCRAPE_CHANCE * smoothstep(0.15, 0.9, hit);
    if chance <= 0.0 {
        return none;
    }
    // Along the flanks and the roof they run lengthwise, across nose and tail sideways.
    let facing = abs(s.normal_local);
    var along = vec3(0.0, 0.0, 1.0);
    var across = vec3(1.0, 0.0, 0.0);
    if facing.z > 0.6 {
        along = vec3(1.0, 0.0, 0.0);
        across = vec3(0.0, 1.0, 0.0);
    } else if facing.x > 0.6 {
        across = vec3(0.0, 1.0, 0.0);
    }
    // None where one side turns into the next: it would end there as if cut off.
    let sure = smoothstep(0.0, 0.12, abs(facing.z - 0.6)) * smoothstep(0.0, 0.12, abs(facing.x - 0.6));
    let other_side = select(0.0, 40.0, dot(s.normal_local, cross(along, across)) > 0.0);
    var p = vec2(dot(s.local, along) + other_side, dot(s.local, across));
    // Each row of cells is moved by its own amount, or the bundles would stand in columns.
    p.x += SCRAPE_CELL.x * random2(vec2(i32(floor(p.y / SCRAPE_CELL.y)), 0), 50).x;
    let cell = floor(p / SCRAPE_CELL);
    let id = vec2<i32>(cell);
    let r = random2(id, 51);
    if r.x > chance {
        return none;
    }
    // Half length and half width. A turned bundle of this size stays inside its cell.
    let more = random2(id, 52);
    let size = vec2(0.35 + 0.45 * more.x, 0.07 + 0.14 * more.y);
    let angle = (r.y - 0.5) * 0.7;
    let middle = (cell + 0.5 + (vec2(r.z, more.z) - 0.5) * 0.2) * SCRAPE_CELL;
    let q = turned(p - middle, -angle);
    if abs(q.x) >= size.x || abs(q.y) >= size.y {
        return none;
    }
    // Every streak begins and ends somewhere else.
    let row = q.y / SCRAPE_STREAK;
    let ragged = 0.4 * abs(noise2(vec2(row, r.y * 90.0), 53).x);
    let ends = 1.0 - smoothstep(0.45, 1.0, abs(q.x) / size.x + ragged);
    let sides = 1.0 - smoothstep(0.4, 1.0, abs(q.y) / size.y);
    let streak = noise2(vec2(q.x / (SCRAPE_STREAK * 24.0), row) + r.yz * 50.0, 54);
    // Seen from afar a bundle is an even grey smear.
    let drawn = visible(SCRAPE_STREAK, s.pixel);
    let cut = mix(0.4, smoothstep(-0.1, 0.35, streak.x), drawn);
    // The damage changes across a panel. A bundle fades where it gets too small for one, without an edge.
    let there = smoothstep(0.0, 0.08, chance - r.x) * (0.6 + 0.4 * smoothstep(0.3, 0.9, hit));
    let ground = cut * ends * sides * sure * there;
    let tilt = turned(vec2(0.0, -clamp(streak.z, -1.0, 1.0)), angle) * ground * drawn;
    return Scrape(ground, along * tilt.x + across * tilt.y);
}

fn painted(s: Spot, instance: u32, toy: Toy) -> Pixel {
    let size = toy.body.xyz;
    let position = vec3(s.local.x / size.x, s.local.y / size.y, s.local.z / size.z);
    let soft = max(s.pixel * 0.7, 0.002);
    let facing = saturate(dot(s.normal, s.to_eye));
    let weathering = toy.paint.y;
    let hit = damage_at(s, position, s.normal_local);
    var slope = vec3(0.0);

    // Base coat and stripes.
    var color = toy.tint.rgb;
    let stripe = stripes(u32(toy.accent.w), s.local, size, s.normal_local, soft);
    color = mix(color, toy.accent.rgb, saturate(stripe.x));
    color = mix(color, mix(toy.accent.rgb, vec3(0.02), 0.7), saturate(stripe.y) * (1.0 - saturate(stripe.x)));

    // Flake: darker and richer towards the horizon, glints on top.
    let flake = toy.paint.x;
    if flake > 0.0 {
        let glance = 1.0 - facing;
        let deep = color * color * 1.1;
        color = mix(color, deep, flake * glance * glance * 0.75);
        let g = flakes(s, instance, toy.sun.xyz);
        color *= 1.0 + 0.55 * flake * g.x;
        // Aluminium under tinted lacquer: nearly white.
        color = mix(color, mix(color, vec3(1.0), 0.75), saturate(g.y * (0.4 + 0.6 * flake)));
    }
    var metallic = toy.base.y;
    var roughness = toy.base.x;
    var clearcoat = toy.base.w;
    var gloss = toy.optics.x;

    // Orange peel of sprayed lacquer.
    let peel = noise3(s.local / 0.13);
    slope += to_world(instance, peel.yzw) * toy.micro.y * visible(0.13, s.pixel);

    // Stickers lie on the paint and catch light on their edges.
    for (var i = 0u; i < 4u; i++) {
        let head = toy.decals[i * 3u];
        if head.x < 0.5 {
            continue;
        }
        let shape = sticker_shape(s, head, toy.decals[i * 3u + 1u], size, toy.paint.zw, (toy.ids.z & STICKERS) != 0u);
        if shape.cover <= 0.0 {
            continue;
        }
        let ink = toy.decals[i * 3u + 2u].rgb;
        let print = mix(vec3(0.86, 0.85, 0.82), ink, shape.ink);
        color = mix(color, mix(print, vec3(0.02), shape.dark), shape.cover);
        metallic *= 1.0 - shape.cover;
        roughness = mix(roughness, 0.45, shape.cover);
        slope += shape.slope * 0.6;
    }

    // Chips: edges first, then everywhere something hit.
    let rim = edge(s);
    let coarse = noise3(s.local * 5.5 + 2.0);
    let fine = noise3(s.local * 17.0 + 6.0);
    // Real chips come in patches: a corner that was hit often, then a stretch of whole paint.
    let patch_noise = noise3(s.local * 0.85 + s.dice * 7.0 + 11.0).x;
    let ragged = coarse.x * 0.55 + fine.x * 0.45;
    let worn = weathering * (0.75 + 0.6 * patch_noise);
    let bare = rim * worn * 1.15 + weathering * weathering * 0.16
        + hit.x * (0.50 + 0.35 * rim + 0.35 * patch_noise);
    let chip_edge = bare - 0.50 + ragged * 0.42;
    let blur = max(0.03, s.pixel * 2.0);
    let chip = smoothstep(0.0, blur, chip_edge);
    let ring = smoothstep(-0.07, -0.07 + blur, chip_edge) * (1.0 - chip);
    // The lacquer has a thickness: light catches the border of a chip.
    let border = band(chip_edge, -0.05, 0.05, 0.04) * visible(0.06, s.pixel);
    slope += to_world(instance, coarse.yzw * 0.6 + fine.yzw * 0.5) * -0.35 * border;

    let scrape = scrapes(s, hit.x);
    let ground = scrape.ground;
    slope += to_world(instance, scrape.slope) * 0.2;

    let zinc = max(chip, smoothstep(0.45, 0.8, ground));
    color = mix(color, PRIMER, max(ring, saturate(ground * 1.4) * (1.0 - zinc)));
    color = mix(color, ZINC * (0.85 + 0.3 * fine.x), zinc);
    let torn = max(max(zinc, ring), ground);
    metallic = mix(metallic, 0.0, ring);
    metallic = mix(metallic, 1.0, zinc);
    roughness = mix(roughness, 0.8, ring);
    roughness = mix(roughness, 0.42 + 0.12 * coarse.x, zinc);
    clearcoat *= 1.0 - torn;

    slope += dents(s, instance, smoothstep(0.15, 1.0, hit.x));

    // Swirl marks from being played with; they only show in the gloss.
    let marks = scratches(s, 0.08 + 0.75 * weathering + 0.3 * hit.x);
    slope += slope_uv(s, marks.slope) * (0.08 + 0.12 * weathering);
    clearcoat *= 1.0 - 0.5 * marks.amount;
    // Everything that touches a car touches the lacquer, not the colour under it.
    let touched = marks.amount * 0.15 + fingerprints(s, toy.marks.w) * 0.16;
    gloss += touched + 0.10 * weathering * saturate(0.5 + patch_noise);
    roughness += touched * (1.0 - clearcoat);

    var p: Pixel;
    p.color = color;
    p.roughness = clamp(roughness, 0.05, 1.0);
    p.metallic = metallic;
    p.reflectance = toy.base.z;
    p.clearcoat = clearcoat;
    p.gloss = gloss;
    p.kind = CLASS_COAT;
    p.thickness = 0.0;
    p.emission = vec3(0.0);
    p.normal = bumped(s.normal, slope);
    p = dusted(p, s, toy.marks.z);
    return sooty(p, s, hit.y);
}
