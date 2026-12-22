//! Denoiser pass 2: finds each pixel's surface in last frame's picture and averages the new rays into
//! what is known about it.
//!
//! Three kinds of light need three places to look. Light from the room sticks to the surface. The
//! shadow of a car, its headlights on the floor and its reflection there move with the car. And what
//! a mirror shows moves like the reflected thing itself, a virtual point behind the mirror.
//! Whichever fits the rays around the pixel is used, and what still contradicts them is pulled
//! towards them.
//!
//! What belongs to a moving thing is looked up with the step of that thing (`Ride`): how deep it lay
//! last frame, how its panels were turned, which part of the room they mirrored, and, for a wheel whose
//! own surface has turned away, where the same place of the car was.

import package::denoise::average::{
    Around, FIREFLY, Known, better, correct, learn, merge, rare_in_reflection, summary,
};
import package::denoise::common::{
    MAX_LENGTH, Params, SOFT_DEPTH, face_normal, lobe_tangent, mirror_share, moved_back, pack_meta,
    packed_glass, packed_level, packed_normal, packed_roughness, packed_soft, position_at,
    previous_position_at, previous_uv, turned_back, unpack_meta,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var raw_diffuse: texture_2d<f32>;
@group(0) @binding(2) var raw_specular: texture_2d<f32>;
@group(0) @binding(3) var guide_texture: texture_2d<u32>;
@group(0) @binding(4) var slope_texture: texture_2d<f32>;
@group(0) @binding(5) var motion_texture: texture_2d<f32>;
@group(0) @binding(6) var previous_guide: texture_2d<u32>;
@group(0) @binding(7) var history_diffuse: texture_2d<f32>;
@group(0) @binding(8) var history_specular: texture_2d<f32>;
@group(0) @binding(9) var history_facts: texture_2d<u32>;
@group(0) @binding(10) var linear_sampler: sampler;
@group(0) @binding(11) var out_diffuse: texture_storage_2d<rgba16float, write>;
@group(0) @binding(12) var out_specular: texture_storage_2d<rgba16float, write>;
@group(0) @binding(13) var out_facts: texture_storage_2d<r32uint, write>;

/// How far a point of last frame may lie off the pixel's surface, as a share of the distance.
const PLANE_TOLERANCE: f32 = 0.004;
/// How far the depth may be off where no plane helps, as a share of the distance and in units on top. The
/// last is added for things that move by a step nobody knows.
const DEPTH_TOLERANCE: f32 = 0.01;
const RIDING_PLAY: f32 = 0.6;
const LOOSE_PLAY: f32 = 2.0;
/// A point belongs to a moving thing up to this many of its radii from its middle.
const RIDE_REACH: f32 = 1.3;
/// Pixels that one radius is worth when several things could be the one.
const RIDE_NEARNESS: f32 = 4.0;
/// A surface that moves by more than this against its car in one frame (world units) is a wheel's.
const SPINNING: f32 = 0.15;
/// Movement below the first `speed_level` that is no rounding: in pixels, and as a share of the motion.
const CREEP: f32 = 0.06;
const CREEP_SHARE: f32 = 0.002;
/// Cosine between normals that still count as the same surface.
const SAME_NORMAL: f32 = 0.6;
/// Difference of `speed_level` between two frames of the same thing.
const LEVEL_STEP: i32 = 2;
/// A face narrower than a pixel is hit now and then only, and what it remembers goes from pixel to pixel:
/// one coloured ray could stay for ever. If this many of the nine pixels around it are as far away but
/// face elsewhere, only a share of the frames counts each time, and the neighbours help out.
const THIN_AMONG: i32 = 4;
const THIN_WORTH: f32 = 0.5;
/// Frames in a clear reflection that slides over its mirror: every step is a little wrong, and a clear
/// reflection has little noise to average. And if it was not found at all: what lies there is another
/// part of the room.
const SLIDING_LENGTH: f32 = 10.0;
const LOST_LENGTH: f32 = 2.0;
/// How far a moving thing's shadow and light reach, in its own radii.
const MOVER_REACH: f32 = 9.0;
/// Up to where, in radii, its shadow is the most important thing on the ground, and from where on it no
/// longer matters. There the light that came along with the thing is preferred, by this many times the
/// noise: the dark line under a tyre is gone from the ground's own memory before anything is sure.
const SHADE_FULL: f32 = 1.3;
const SHADE_NONE: f32 = 3.0;
const SHADE_TRUST: f32 = 2.5;
/// Above 1, history that was seen from afar is given up a little sooner than its share of the rays
/// asks for: it has also been filtered once for every frame since.
const GROWTH_POWER: f32 = 1.5;
/// Perceptual roughness up to which a reflection is a picture of its own, and from which on it is
/// mostly light on the surface.
const SMOOTH: f32 = 0.2;
const ROUGH: f32 = 0.45;
/// Distance in pixels over which the curvature of a mirror is measured, and what two normals differ by
/// only because they are stored with 11 bits a side. Far reflections in a flat bonnet hang on that.
const CURVE_STEP: i32 = 12;
const NORMAL_STEP: f32 = 0.0015;

struct Here {
    position: vec3<f32>,
    /// Of the flat surface through the pixel, and with all bumps.
    face: vec3<f32>,
    normal: vec3<f32>,
    /// The same three last frame.
    was: vec3<f32>,
    face_was: vec3<f32>,
    normal_was: vec3<f32>,
    depth: f32,
    previous_depth: f32,
    /// How far off `previous_depth` may be.
    play: f32,
    level: i32,
    is_soft: bool,
    is_glass: bool,
}

/// The moving thing a pixel belongs to.
struct Ride {
    /// Where the point was last frame if it sits fast on the thing, and its normals.
    place: vec3<f32>,
    face: vec3<f32>,
    normal: vec3<f32>,
    /// How far from there the motion vector ends, in pixels.
    off: f32,
    known: bool,
}

/// Four pixels of last frame and how much each counts.
struct Footprint {
    corner: vec2<i32>,
    weights: vec4<f32>,
    total: f32,
    /// Share of the frames in them that counts.
    worth: f32,
}

struct Memory {
    diffuse: vec4<f32>,
    specular: vec4<f32>,
    /// Lengths of both histories in frames, distance of the reflected thing.
    facts: vec3<f32>,
}

/// What was found at one place of last frame.
struct Found {
    memory: Memory,
    at: vec2<f32>,
    total: f32,
}

fn tap(corner: vec2<i32>, i: i32) -> vec2<i32> {
    return corner + vec2<i32>(i & 1, i >> 1u);
}

/// What makes a pixel of last frame the same surface: the very same plane, or a plane or a depth that is
/// about right.
const SAME_PLANE: u32 = 0u;
const EITHER: u32 = 1u;

/// Checks which of the four pixels around `at` showed the same surface. Everything is compared with
/// where the surface was last frame, so a car's door is as easy to find as a wall.
fn find(here: Here, at: vec2<f32>, rule: u32, same_normal: f32) -> Footprint {
    let corner = vec2<i32>(floor(at));
    let f = at - vec2<f32>(corner);
    var weights = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let last = vec2<i32>(params.previous_size) - vec2<i32>(1);
    let play = select(PLANE_TOLERANCE * here.depth, SOFT_DEPTH, here.is_soft);
    for (var i = 0; i < 4; i++) {
        let q = tap(corner, i);
        if any(q < vec2<i32>(0)) || any(q > last) {
            weights[i] = 0.0;
            continue;
        }
        let bits = textureLoad(previous_guide, q, 0).xy;
        let d = bitcast<f32>(bits.x);
        let depth = params.right.w / max(d, 1.0e-9);
        // The pixel showed what lay under its jittered sample.
        let uv = (vec2<f32>(q) + 0.5 + params.previous_jitter) / params.previous_size;
        let off = dot(here.face_was, previous_position_at(params, uv, depth) - here.was);
        var near = abs(off) < play;
        if rule == EITHER { near = near || abs(depth - here.previous_depth) < here.play; }
        let same = near && d > 0.0
            && packed_soft(bits.y) == here.is_soft
            && packed_glass(bits.y) == here.is_glass
            && (here.is_soft || dot(packed_normal(bits.y), here.normal_was) > same_normal)
            && abs(packed_level(bits.y) - here.level) <= LEVEL_STEP;
        if !same { weights[i] = 0.0; }
    }
    let total = dot(weights, vec4<f32>(1.0));
    return Footprint(corner, weights / max(total, 1.0e-4), total, 1.0);
}

/// Things thinner than a pixel are hit by one jittered sample and missed by the next. Their history is
/// close by: this takes the best of the nine pixels around `at`. The bright edge of a moulding lies as deep
/// as the wall beside it, so the best is the one that also faces the same way.
fn find_thin(here: Here, at: vec2<f32>) -> Footprint {
    let middle = vec2<i32>(round(at));
    let last = vec2<i32>(params.previous_size) - vec2<i32>(1);
    let play = (DEPTH_TOLERANCE * here.depth + select(0.0, RIDING_PLAY, here.level > 0)) * 1.5;
    var best = 1.0e9;
    var place = middle;
    var found = 0.0;
    var turned = 0;
    for (var i = 0; i < 9; i++) {
        let q = middle + vec2<i32>(i % 3 - 1, i / 3 - 1);
        if any(q < vec2<i32>(0)) || any(q > last) { continue; }
        let bits = textureLoad(previous_guide, q, 0).xy;
        let d = bitcast<f32>(bits.x);
        if d <= 0.0 || packed_glass(bits.y) != here.is_glass { continue; }
        if abs(packed_level(bits.y) - here.level) > LEVEL_STEP { continue; }
        let off = abs(params.right.w / d - here.previous_depth) / play;
        if off > 1.0 { continue; }
        let cosine = dot(packed_normal(bits.y), here.normal_was);
        if cosine < SAME_NORMAL && !here.is_soft { turned += 1; }
        let score = off + 4.0 * (1.0 - cosine);
        if cosine > 0.3 && score < best {
            best = score;
            place = q;
            found = 1.0;
        }
    }
    let worth = select(1.0, THIN_WORTH, turned >= THIN_AMONG);
    return Footprint(place, vec4<f32>(found, 0.0, 0.0, 0.0), found, worth);
}

/// Catmull-Rom filtered read with five bilinear taps, for footprints that are valid as a whole.
fn sharp_read(source: texture_2d<f32>, at: vec2<f32>) -> vec4<f32> {
    let center = floor(at) + 0.5;
    let f = at - floor(at);
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let limit = (params.previous_size - 0.5) / params.capacity;
    let uv0 = max((center - 1.0) / params.capacity, 0.5 / params.capacity);
    let uv3 = min((center + 2.0) / params.capacity, limit);
    let uv12 = (center + w2 / w12) / params.capacity;
    var sum = textureSampleLevel(source, linear_sampler, vec2<f32>(uv12.x, uv0.y), 0.0) * (w12.x * w0.y);
    sum += textureSampleLevel(source, linear_sampler, vec2<f32>(uv0.x, uv12.y), 0.0) * (w0.x * w12.y);
    sum += textureSampleLevel(source, linear_sampler, uv12, 0.0) * (w12.x * w12.y);
    sum += textureSampleLevel(source, linear_sampler, vec2<f32>(uv3.x, uv12.y), 0.0) * (w3.x * w12.y);
    sum += textureSampleLevel(source, linear_sampler, vec2<f32>(uv12.x, uv3.y), 0.0) * (w12.x * w3.y);
    let total = (w12.x * w0.y) + (w0.x * w12.y) + (w12.x * w12.y) + (w3.x * w12.y) + (w12.x * w3.y);
    return max(sum / total, vec4<f32>(0.0));
}

fn nothing() -> Memory {
    return Memory(vec4<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0));
}

/// What last frame knew at `at`.
fn recall(print: Footprint, at: vec2<f32>) -> Memory {
    var memory = nothing();
    if print.total < 0.02 { return memory; }
    let between = any(abs(fract(at + 0.5) - 0.5) > vec2<f32>(0.02));
    let sharp = print.total > 0.999 && between && print.weights.x < 0.999;
    for (var i = 0; i < 4; i++) {
        let weight = print.weights[i];
        if weight <= 0.0 { continue; }
        let q = tap(print.corner, i);
        if !sharp {
            memory.diffuse += textureLoad(history_diffuse, q, 0) * weight;
            memory.specular += textureLoad(history_specular, q, 0) * weight;
        }
        memory.facts += unpack_meta(textureLoad(history_facts, q, 0).x) * weight;
    }
    if sharp {
        memory.diffuse = sharp_read(history_diffuse, at);
        memory.specular = sharp_read(history_specular, at);
    }
    return memory;
}

/// How much larger the picture of a surface has become since last frame, as an area. Older rays are
/// spread over that many more pixels, and each pixel knows that much less from them. Without this, a
/// shadow the camera drives towards stays as coarse as it was in the distance.
fn growth(here: Here) -> f32 {
    let before = here.position - params.camera_step.xyz;
    let nearer = here.previous_depth / here.depth;
    let tilt = abs(dot(here.face, here.position)) / max(abs(dot(here.face, before)), 1.0e-3);
    let pixel_before = 2.0 * length(params.previous_up.xyz) / params.previous_size.y;
    let finer = pixel_before / params.up.w;
    return clamp(nearer * nearer * nearer * tilt * finer * finer, 1.0, 4.0);
}

/// Curvature along one axis of the picture, positive for a dome.
fn curvature(p: vec2<i32>, axis: vec2<i32>, here: Here) -> f32 {
    let last = vec2<i32>(params.size) - vec2<i32>(1);
    for (var reach = CURVE_STEP; reach > 0; reach /= 2) {
        for (var side = 1; side >= -1; side -= 2) {
            let q = clamp(p + axis * side * reach, vec2<i32>(0), last);
            let bits = textureLoad(guide_texture, q, 0).xy;
            let depth = params.right.w / max(bitcast<f32>(bits.x), 1.0e-9);
            let normal = packed_normal(bits.y);
            if abs(depth - here.depth) > 0.02 * here.depth || dot(normal, here.normal) < 0.5 { continue; }
            let uv = (vec2<f32>(q) + 0.5 + params.jitter) / params.size;
            let way = position_at(params, uv, depth) - here.position;
            let far = max(length(way), 1.0e-3);
            let turn = dot(normal - here.normal, way) / far;
            return sign(turn) * max(abs(turn) - NORMAL_STEP, 0.0) / far;
        }
    }
    // Thinner than two pixels: as good as a needle, whose highlight stays where it is.
    return 1.0e3;
}

/// The moving thing under a pixel whose motion vector says that it was at `before`, in pixels of last
/// frame.
fn ride_of(position: vec3<f32>, face: vec3<f32>, normal: vec3<f32>, before: vec2<f32>) -> Ride {
    var ride = Ride(position, face, normal, 0.0, false);
    var least = 1.0e9;
    for (var i = 0u; i < params.mover_count; i++) {
        let mover = params.movers[i];
        let away = distance(position, mover.center.xyz) / max(mover.center.w, 1.0e-3);
        if away > RIDE_REACH { continue; }
        let place = moved_back(mover, position);
        let off = distance(previous_uv(params, place).xy * params.previous_size, before);
        if off + RIDE_NEARNESS * away < least {
            least = off + RIDE_NEARNESS * away;
            ride = Ride(place, turned_back(mover, face), turned_back(mover, normal), off, true);
        }
    }
    return ride;
}

/// Where the light that a nearby moving thing casts onto `here` was last frame (xyz). In `w`: 0 if
/// there is no such thing, else 1, and up to 2 right beside it.
fn carried_from(here: Here) -> vec4<f32> {
    var nearest = MOVER_REACH;
    var place = vec4<f32>(0.0);
    for (var i = 0u; i < params.mover_count; i++) {
        let mover = params.movers[i];
        let radius = max(mover.center.w, 1.0e-3);
        let away = distance(here.position, mover.center.xyz) / radius;
        if away < nearest {
            nearest = away;
            let back = moved_back(mover, here.position);
            // A fan turns in place: the ground around it knows better.
            let travelled = distance(mover.center.xyz, moved_back(mover, mover.center.xyz));
            let beside = (1.0 - smoothstep(SHADE_FULL, SHADE_NONE, away)) * saturate(50.0 * travelled / radius);
            // On the same plane: a car that also bounces does not take its shadow off the floor.
            place = vec4<f32>(back + here.face * dot(here.face, here.position - back), 1.0 + beside);
        }
    }
    return place;
}

/// Where a point of the room was last frame if it is part of something that moves (xyz). In `w`: 1 if
/// there may be such a thing.
fn moving_at(point: vec3<f32>) -> vec4<f32> {
    var nearest = 1.0;
    var place = vec4<f32>(0.0);
    for (var i = 0u; i < params.mover_count; i++) {
        let mover = params.movers[i];
        let away = distance(point, mover.center.xyz) / max(mover.center.w, 1.0e-3);
        if away < nearest {
            nearest = away;
            place = vec4<f32>(moved_back(mover, point), 1.0);
        }
    }
    return place;
}

/// Where the mirror image of something that was at `thing` last frame was then. `scale`: a dome shows
/// everything smaller and closer behind its surface, and a rough mirror shows little of it.
fn image_of(here: Here, thing: vec3<f32>, scale: f32) -> vec3<f32> {
    return here.was + reflect(thing - here.was, here.normal_was) * scale;
}

/// The history at the pixel where last frame showed `place`. `middle` is the pixel, `uv` its jittered sample.
fn look_back(here: Here, place: vec3<f32>, middle: vec2<f32>, uv: vec2<f32>, same_normal: f32) -> Found {
    let at = (middle - (uv - previous_uv(params, place).xy)) * params.previous_size - 0.5;
    let print = find(here, at, EITHER, same_normal);
    return Found(recall(print, at), at, print.total);
}

/// The one of two places whose reflection agrees better with the rays.
fn fitting(a: Found, b: Found, around: Around) -> Found {
    if b.total < 0.3 { return a; }
    if a.total < 0.3 { return b; }
    let ratio = vec4<f32>(vec3<f32>(params.forward.w), params.forward.w * params.forward.w);
    if better(a.memory.specular * ratio, b.memory.specular * ratio, around, 0.0) > 0.5 { return b; }
    return a;
}

/// The rays of a group of 8 x 8 pixels and of `EDGE` pixels around it, read once for all of them.
const EDGE: i32 = 2;
const SIDE: i32 = 8 + 2 * EDGE;
var<workgroup> rays_diffuse: array<vec4<f32>, SIDE * SIDE>;
var<workgroup> rays_specular: array<vec4<f32>, SIDE * SIDE>;

@compute @workgroup_size(8, 8, 1)
fn temporal(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let size = vec2<i32>(params.size);
    let last = size - vec2<i32>(1);
    let corner = vec2<i32>(group.xy) * 8 - EDGE;
    for (var i = i32(index); i < SIDE * SIDE; i += 64) {
        let q = corner + vec2<i32>(i % SIDE, i / SIDE);
        // Below zero in the last number: no ray.
        var diffuse = vec4<f32>(0.0, 0.0, 0.0, -1.0);
        var specular = diffuse;
        if all(q >= vec2<i32>(0)) && all(q <= last) {
            diffuse = textureLoad(raw_diffuse, q, 0);
            specular = textureLoad(raw_specular, q, 0);
        }
        rays_diffuse[i] = diffuse;
        rays_specular[i] = specular;
    }
    workgroupBarrier();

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

    var sum_d = vec3<f32>(0.0);
    var sum_s = vec3<f32>(0.0);
    var squares_d = vec3<f32>(0.0);
    var squares_s = vec3<f32>(0.0);
    var count = 0.0;
    var nearness = 0.0;
    var hits = 0.0;
    let middle_ray = (i32(local.y) + EDGE) * SIDE + i32(local.x) + EDGE;
    for (var y = -EDGE; y <= EDGE; y++) {
        for (var x = -EDGE; x <= EDGE; x++) {
            let a = rays_diffuse[middle_ray + y * SIDE + x];
            let b = rays_specular[middle_ray + y * SIDE + x];
            if a.a < 0.0 { continue; }
            sum_d += a.rgb;
            squares_d += a.rgb * a.rgb;
            sum_s += b.rgb;
            squares_s += b.rgb * b.rgb;
            count += 1.0;
            if b.a > 0.0 {
                nearness += 1.0 / (b.a + 1.0);
                hits += 1.0;
            }
        }
    }
    let around_d = summary(sum_d, squares_d, count);
    let around_s = summary(sum_s, squares_s, count);
    // A picture shifts by the inverse of the distance: average that.
    let hit_now = select(0.0, max(hits / max(nearness, 1.0e-6) - 1.0, 0.01), hits > 0.0);

    // The surface and where it was.
    let depth = params.right.w / d;
    let uv = (vec2<f32>(p) + 0.5 + params.jitter) / params.size;
    let position = position_at(params, uv, depth);
    let face = face_normal(params, uv, depth, textureLoad(slope_texture, p, 0).xy);
    let normal = packed_normal(guide.y);
    let still = previous_uv(params, position);
    // The jitter is left out: light changes slowly over a pixel, and reading between the pixels of the
    // history every frame would wash it out.
    let middle = (vec2<f32>(p) + 0.5) / params.size;

    // The motion vector says where a moving point was on the picture, the step of its car how deep.
    let drawn = textureLoad(motion_texture, p, 0).xy;
    let own = length((drawn - (uv - still.xy)) * params.size);
    var ride = Ride(position, face, normal, 0.0, false);
    var moves = packed_level(guide.y) > 0;
    if moves || own > CREEP + CREEP_SHARE * length(drawn * params.size) {
        // What only creeps moves if there is a thing that creeps just like that.
        let found = ride_of(position, face, normal, (uv - drawn) * params.previous_size);
        if moves || (found.known && found.off < 0.5 * own) {
            ride = found;
            moves = true;
        }
    }
    // For what stands still the camera says exactly where it was. The rounded motion vectors would let
    // the light creep over the floor, a fraction of a pixel every frame.
    let motion = select(uv - still.xy, drawn, moves);
    let at = (middle - motion) * params.previous_size - 0.5;
    let spins = ride.known && ride.off * params.up.w * depth > SPINNING;
    let ridden = previous_uv(params, ride.place);
    var was = ride.place;
    if moves && !spins { was = previous_position_at(params, uv - motion, ridden.z); }
    // A thing without a known step may have stood still or kept its distance to the camera.
    var play = DEPTH_TOLERANCE * depth + RIDING_PLAY;
    if moves && !ride.known { play += LOOSE_PLAY + abs(still.z - depth); }
    let here = Here(
        position,
        face,
        normal,
        was,
        ride.face,
        ride.normal,
        depth,
        ridden.z,
        play,
        packed_level(guide.y),
        packed_soft(guide.y),
        packed_glass(guide.y),
    );
    let roughness = packed_roughness(guide.y);

    var diffuse = Known(vec4<f32>(0.0), 0.0);
    var specular = diffuse;
    var hit = hit_now;
    if params.history_valid > 0.5 {
        let ratio2 = vec4<f32>(vec3<f32>(params.forward.w), params.forward.w * params.forward.w);
        // Light that sticks to the surface. A wheel's surface has turned away since last frame, but the
        // light at the same place of the car is about the same.
        var seat = middle * params.previous_size - 0.5;
        if ride.known { seat = (middle - (uv - ridden.xy)) * params.previous_size - 0.5; }
        var used = select(at, seat, spins);
        var print = find(here, used, select(SAME_PLANE, EITHER, moves), SAME_NORMAL);
        if print.total < 0.5 && moves {
            let other = select(seat, at, spins);
            let second = find(here, other, EITHER, SAME_NORMAL);
            if second.total > print.total {
                print = second;
                used = other;
            }
        }
        if print.total < 0.1 { print = find_thin(here, used); }
        let memory = recall(print, used);
        diffuse = Known(memory.diffuse, memory.facts.x * print.worth);
        specular = Known(memory.specular, memory.facts.y * print.worth);
        if hits == 0.0 {
            hit = memory.facts.z;
        } else if memory.facts.z > 0.0 {
            hit = mix(hit_now, memory.facts.z, 0.7 * saturate(memory.facts.y));
        }

        // What a mirror shows, at the place of its virtual image.
        let to_point = normalize(position);
        let share = mirror_share(roughness, saturate(dot(normal, -to_point)));
        if hit > 0.0 && share > 0.02 {
            let bend = max(0.5 * (curvature(p, vec2<i32>(1, 0), here) + curvature(p, vec2<i32>(0, 1), here)), 0.0);
            let scale = share / (1.0 + 2.0 * bend * hit);
            let widest = cos(min(0.35 + atan(lobe_tangent(roughness)), 1.2));
            // The room stands still, whatever the mirror does.
            let shown = position + reflect(to_point, normal) * hit;
            var seen = look_back(here, image_of(here, shown, scale), middle, uv, widest);
            if here.is_glass {
                // Behind a pane is the room as well, or a seat of the car.
                let behind = position + to_point * hit;
                seen = fitting(seen, look_back(here, behind, middle, uv, widest), around_s);
                if ride.known {
                    seen = fitting(seen, look_back(here, behind - position + was, middle, uv, widest), around_s);
                }
            } else if roughness < SMOOTH {
                // Unless a car drives through the picture in the mirror.
                let driven = moving_at(shown);
                if driven.w > 0.0 {
                    seen = fitting(seen, look_back(here, image_of(here, driven.xyz, scale), middle, uv, widest), around_s);
                }
            }
            // On a rough surface most of the reflection's shape is the shadow that falls on it, which
            // stays where it is. There the rays decide.
            let fits = better(specular.light * ratio2, seen.memory.specular * ratio2, around_s, 0.0);
            let sure = max(1.0 - smoothstep(SMOOTH, ROUGH, roughness), fits);
            let known = smoothstep(0.2, 0.9, seen.total);
            let mixed = known * select(1.0, share, moves) * sure;
            specular = Known(
                mix(specular.light, seen.memory.specular, mixed),
                mix(specular.frames, seen.memory.facts.y, mixed),
            );
            let clear = 1.0 - smoothstep(0.08, SMOOTH, roughness);
            let slides = clear * smoothstep(0.5, 3.0, distance(seen.at, used));
            let longest = mix(MAX_LENGTH, SLIDING_LENGTH, slides);
            specular.frames = min(specular.frames, mix(longest, LOST_LENGTH, clear * (1.0 - known)));
        }

        // Shadows, lights and reflections of the moving thing nearby.
        var from_mover = vec4<f32>(0.0);
        if !moves && count > 4.0 { from_mover = carried_from(here); }
        if from_mover.w > 0.0 {
            let there = previous_uv(params, from_mover.xyz).xy;
            let along = (middle - (uv - there)) * params.previous_size - 0.5;
            let seen = find(here, along, SAME_PLANE, SAME_NORMAL);
            if seen.total > 0.5 {
                let carried = recall(seen, along);
                let trust = SHADE_TRUST * (from_mover.w - 1.0);
                let t_d = better(diffuse.light * ratio2, carried.diffuse * ratio2, around_d, trust);
                diffuse = merge(diffuse, Known(carried.diffuse, carried.facts.x), max(t_d, 1.0 - saturate(diffuse.frames)));
                let t_s = better(specular.light * ratio2, carried.specular * ratio2, around_s, 0.0);
                specular = merge(specular, Known(carried.specular, carried.facts.y), max(t_s, 1.0 - saturate(specular.frames)));
            }
        }
        if !moves {
            let spread = pow(growth(here), GROWTH_POWER);
            diffuse.frames /= spread;
            specular.frames /= spread;
        }
        // To this frame's exposure.
        diffuse.light *= ratio2;
        specular.light *= ratio2;
        if count > 4.0 {
            diffuse = correct(diffuse, around_d);
            specular = correct(specular, around_s);
        }
    }

    diffuse = learn(diffuse, rays_diffuse[middle_ray], around_d, FIREFLY);
    specular = learn(specular, rays_specular[middle_ray], around_s, rare_in_reflection(roughness));
    textureStore(out_diffuse, p, diffuse.light);
    textureStore(out_specular, p, specular.light);
    textureStore(out_facts, p, vec4<u32>(pack_meta(diffuse.frames, specular.frames, hit), 0u, 0u, 0u));
}
