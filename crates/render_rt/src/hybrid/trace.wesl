// The rays of the hybrid mode, at half resolution. One pixel of every block of four sends out
//
// * a ray to a point of the sun and one to a lamp: which share of their light arrives,
// * a short ray into the room: light and shade from things near by,
// * a ray along its reflection, and for a pane of glass one straight on.
//
// Light from farther away comes from the baked room. `raster/half.wesl` takes the noise out,
// `raster/room_lighting.wesl` puts the light onto the surfaces. Everything is in nits.

import bevy_render::maths::{orthonormalize, PI, PI_2};
import bevy_render::utils::octahedral_encode;
import bevy_render::view::View;
import room_solari::realtime::surface::{reconstruct_world_position, unpack_surface};
import room_solari::scene::{
    bindings::{
        INSTANCE_LAMP_LENS, LIGHT_LAMP, lights, RAY_MASK_VISIBLE, ray_offset, RAY_T_MAX, RayHit, resolve_ray_hit,
        tlas, trace_shadow_ray,
    },
    lights::{find_portal, is_looking_glass, light_reach, portal_sky, sample_light},
    random::{hash, random_1, random_2, random_3},
};
import package::raster::{
    past::{block_normal, came_out, NEAR_RANGE, neighbour, PLACES, same_surface},
    room::{brightness, room, room_ambient, room_ambient_rough, room_reflection},
    shading::{add_light, CLASS_GLASS, Light, rough_ray, shade_setup, Shaded},
};

enable wgpu_ray_query;

@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var depth_picture: texture_depth_2d;
@group(1) @binding(2) var gbuffer: texture_2d<u32>;
@group(1) @binding(3) var blue_noise: texture_2d_array<f32>;
/// Distance, normal as an octahedron, 1.
@group(1) @binding(4) var guide_out: texture_storage_2d<rgba16float, write>;
/// Light from things near by, and the share of the room that is free. Or NO_RAY.
@group(1) @binding(5) var near_out: texture_storage_2d<rgba16float, write>;
/// Reflected light, and how much it is to be trusted. For glass everything there is to see in it. Or
/// NO_RAY.
@group(1) @binding(6) var mirror_out: texture_storage_2d<rgba16float, write>;
/// Visible share of the sun, visible share of the lamps, roughness of the reflection, and how far
/// away the reflected thing is.
@group(1) @binding(7) var shadow_out: texture_storage_2d<rgba16float, write>;
/// How far everything has moved since the last frame.
@group(1) @binding(8) var motion: texture_2d<f32>;
/// Distance, normal and age of the blocks in the last frame, see `raster/past.wesl`.
@group(1) @binding(9) var guide_before: texture_2d<f32>;
/// How many blocks are catching up, one in 64 counted, in this frame and in the last.
@group(1) @binding(10) var<storage, read_write> fresh: atomic<u32>;
@group(1) @binding(11) var<storage, read> fresh_before: u32;

/// Reflections rougher than this come from the baked room alone. Rays that fly off in all directions
/// add nothing to it but noise.
const ROUGHEST = 0.46;
/// A ray brings home at most this much light, relative to white in the picture. Without a limit one
/// lucky ray in a thousand leaves a spark. Rough surfaces, which mix many rays, get less than mirrors.
/// `raster/half.wesl` reckons with the first and the last of these.
const BRIGHTEST_NEAR = 4.0;
const BRIGHTEST_MIRROR = 24.0;
const BRIGHTEST_SHEEN = 8.0;
/// The floor that a car has just left has no past to average with, but the shade of the car on it. For so many
/// frames it catches up on rays into its surroundings, with so many of them at first, and does not wait its turn.
const CATCHING_UP = 8.0;
const FIRST_LOOKS = 5.0;
/// This share of the picture may do so at a time. If it is more, everybody gets less: a picture that moves so much
/// hides its noise, but not that it takes twice as long.
const MAY_CATCH_UP = 0.1;
/// Stands where a pixel had to do without a ray this time. The filter asks its neighbours.
const NO_RAY = vec4<f32>(0.0, 0.0, 0.0, -1.0);
/// Rays through thin plastic and cloth start this far behind the surface.
const BEHIND = 0.25;
/// Index of refraction of panes, as in `room_solari::scene::brdf`.
const GLASS_INDEX = 1.5;
const NO_LAMP = 0xffffffffu;
/// Size and number of the noise pictures.
const NOISE_SIZE = 128u;
const NOISE_FRAMES = 32u;

/// Random numbers that are spread evenly over neighbouring pixels and frames.
fn noise(at: vec2<u32>, decision: u32) -> vec2<f32> {
    return noise_by_turns(at, decision, false);
}

/// The same for rays that only every second block sends, if `by_turns`. Those blocks lie like the black fields
/// of a chessboard; turned by 45 degrees they fill a square of the noise picture without gaps, and neighbours
/// stay neighbours. A block takes the next picture each time it has its turn.
fn noise_by_turns(at: vec2<u32>, decision: u32, by_turns: bool) -> vec2<f32> {
    let time = select(room.frame, room.frame >> 1u, by_turns);
    let field = select(at, vec2(at.x + at.y, at.x - at.y + 0x10000u) >> vec2(1u), by_turns);
    let colour = select(0u, (room.frame & 1u) * 104729u, by_turns);
    let shift = hash(decision * 7919u + colour + time / NOISE_FRAMES);
    let place = (field + vec2(shift & 0xffffu, shift >> 16u)) % NOISE_SIZE;
    return textureLoad(blue_noise, place, time % NOISE_FRAMES, 0).xy * (255.0 / 256.0);
}

fn limited(light: vec3<f32>, brightest: f32) -> vec3<f32> {
    let most = brightest / view.exposure;
    return light * min(1.0, most / max(brightness(light), 1e-6));
}

/// The first thing a ray meets. It sees no glass: panes are closed slabs, and a ray that starts
/// behind the front of one would stop at its back.
fn first_hit(origin: vec3<f32>, towards: vec3<f32>, far: f32) -> RayIntersection {
    let ray = RayDesc(RAY_FLAG_NONE, RAY_MASK_VISIBLE, 0.0, far, origin, towards);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, ray);
    rayQueryProceed(&rq);
    return rayQueryGetCommittedIntersection(&rq);
}

/// Where a ray towards a light starts, on the front or behind thin things.
fn leave(position: vec3<f32>, normal: vec3<f32>, offset: f32, behind: bool) -> vec3<f32> {
    return position + normal * select(offset, -max(offset, BEHIND), behind);
}

/// 1 if a point of the sun can be seen. In a room with windows it only comes in through those.
fn sees_sun(origin: vec3<f32>, random: vec2<f32>) -> f32 {
    let sun = lights.suns[0];
    let ring = tan(sun.angular_radius) * sqrt(random.x);
    let turn = PI_2 * random.y;
    let towards = normalize(orthonormalize(sun.direction) * vec3(ring * cos(turn), ring * sin(turn), 1.0));
    var far = RAY_T_MAX;
    if lights.portal_count > 0u {
        far = find_portal(origin, towards).distance;
        if far >= RAY_T_MAX { return 0.0; }
    }
    return trace_shadow_ray(origin, towards, far);
}

/// Light of all lamps together, relative to white, whose shadow nobody can see.
const UNSEEN = 0.003;

/// One lamp out of several, picked by how much of its light would arrive.
struct Pick {
    lamp: u32,
    /// What this lamp brings, and all that were looked at.
    chosen: f32,
    total: f32,
    /// Random number for the next decision.
    roll: f32,
}

/// Puts one more lamp into the draw.
fn consider(pick: ptr<function, Pick>, i: u32, position: vec3<f32>, normal: vec3<f32>, see_through: f32) {
    if lights.list[i].kind != LIGHT_LAMP { return; }
    let lux = light_reach(lights.list[i], position, 0.0);
    if lux <= 0.0 { return; }
    let facing = dot(normalize(lights.list[i].position - position), normal);
    let weight = lux * max(facing + 0.05, -facing * see_through);
    if weight <= 0.0 { return; }
    (*pick).total += weight;
    let chance = weight / (*pick).total;
    if (*pick).roll < chance {
        (*pick).lamp = i;
        (*pick).chosen = weight;
        (*pick).roll /= chance;
    } else {
        (*pick).roll = ((*pick).roll - chance) / max(1.0 - chance, 1e-6);
    }
}

/// Side of a tile in half pixels, and the pixels in it.
const TILE = 8u;
const TILE_PIXELS = 64u;
/// Lamps beyond these are not looked at, 32 for every word.
const LAMP_WORDS = 32u;

/// Lamps that reach something in this tile, a bit for each. There are hundreds in the room, but most
/// light a few centimetres around them. To ask all of them for every pixel took more time than all rays
/// together.
var<workgroup> reaching: array<atomic<u32>, LAMP_WORDS>;
/// The largest and, with all bits turned around, the smallest depth in the tile. The bits of positive
/// numbers are in the same order as the numbers.
var<workgroup> nearest: atomic<u32>;
var<workgroup> farthest: atomic<u32>;

/// Fills `reaching`. All pixels of a tile have to come here together.
fn collect_lamps(at: vec2<u32>, tile: vec2<u32>, index: u32) {
    let last = vec2<u32>(room.internal) - 1u;
    if all(at * 2u <= last) {
        // All four pixels of a block, whichever of them send out rays.
        var near = 0.0;
        var far = 1e30;
        for (var i = 0u; i < 4u; i++) {
            let depth = textureLoad(depth_picture, min(at * 2u + vec2(i & 1u, i >> 1u), last), 0);
            if depth <= 0.0 { continue; }
            near = max(near, depth);
            far = min(far, depth);
        }
        if near > 0.0 {
            atomicMax(&nearest, bitcast<u32>(near));
            atomicMax(&farthest, ~bitcast<u32>(far));
        }
    }
    workgroupBarrier();
    let near = bitcast<f32>(atomicLoad(&nearest));
    if near > 0.0 {
        // A ball around the part of the room that the tile shows.
        let far = bitcast<f32>(~atomicLoad(&farthest));
        let first = min(tile * TILE * 2u, last);
        let end = min(first + TILE * 2u, last);
        let a = reconstruct_world_position(first, near, room.internal, view.world_from_clip);
        let b = reconstruct_world_position(end, near, room.internal, view.world_from_clip);
        let c = reconstruct_world_position(first, far, room.internal, view.world_from_clip);
        let d = reconstruct_world_position(end, far, room.internal, view.world_from_clip);
        let middle = 0.25 * (a + b + c + d);
        let around = 1.1 * max(max(distance(a, middle), distance(b, middle)), max(distance(c, middle), distance(d, middle)));
        for (var i = index; i < min(lights.light_count, 32u * LAMP_WORDS); i += TILE_PIXELS) {
            if lights.list[i].kind == LIGHT_LAMP && light_reach(lights.list[i], middle, around) > 0.0 {
                atomicOr(&reaching[i >> 5u], 1u << (i & 31u));
            }
        }
    }
    workgroupBarrier();
}

/// One of the lamps that reach this tile.
fn pick_lamp(position: vec3<f32>, normal: vec3<f32>, see_through: f32, dice: f32) -> Pick {
    var pick = Pick(NO_LAMP, 0.0, 0.0, dice);
    let words = min((lights.light_count + 31u) >> 5u, LAMP_WORDS);
    for (var word = 0u; word < words; word++) {
        var bits = atomicLoad(&reaching[word]);
        while bits != 0u {
            consider(&pick, (word << 5u) + firstTrailingBit(bits), position, normal, see_through);
            bits &= bits - 1u;
        }
    }
    return pick;
}

/// Where a ray hits something, only this many lamps are looked at. Each stands for others.
const LAMPS_AT_HITS = 32u;

/// Light that arrives on a surface somewhere in the room, divided by pi.
fn around(position: vec3<f32>, normal: vec3<f32>, flat_normal: vec3<f32>) -> vec3<f32> {
    if room.ready <= 0.0 { return vec3(room.ambient); }
    return room_ambient(position, normal, flat_normal);
}

/// Sun and one lamp on a surface a ray has hit, with their shadows.
fn direct(s: ptr<function, Shaded>, offset: f32, rng: ptr<function, u32>) -> Light {
    var sum = Light(vec3(0.0), vec3(0.0));
    let origin = (*s).position + (*s).flat_normal * offset;
    if lights.sun_count > 0u {
        let sun = lights.suns[0];
        if dot((*s).normal, sun.direction) > 0.0 && sees_sun(origin, random_2(rng)) > 0.0 {
            add_light(s, &sum, sun.direction, sun.illuminance, sun.angular_radius);
        }
    }
    let random = random_3(rng);
    let every = 1u + lights.light_count / LAMPS_AT_HITS;
    var picked = Pick(NO_LAMP, 0.0, 0.0, random.z);
    for (var i = u32(random_1(rng) * f32(every)) % every; i < lights.light_count; i += every) {
        consider(&picked, i, (*s).position, (*s).normal, 0.0);
    }
    if picked.lamp != NO_LAMP {
        let share = picked.total * f32(every) / picked.chosen;
        let incoming = sample_light(lights.list[picked.lamp], origin, random);
        if dot((*s).normal, incoming.direction) > 0.0
            && trace_shadow_ray(origin, incoming.direction, incoming.distance) > 0.0 {
            add_light(s, &sum, incoming.direction, incoming.illuminance * share, incoming.spread);
        }
    }
    return sum;
}

fn glow(hit: RayHit) -> vec3<f32> {
    // The glass of a lamp only shows where the light sits; its light comes from the lamp.
    if !hit.front || (hit.flags & INSTANCE_LAMP_LENS) != 0u { return vec3(0.0); }
    return hit.surface.emissive;
}

fn shaded(hit: RayHit, towards: vec3<f32>) -> Shaded {
    return shade_setup(hit.surface, hit.world_position, -towards, hit.geometric_normal);
}

/// Light a rough look at a hit brings home: everything counts as if it were matt.
fn matt(hit: RayHit, towards: vec3<f32>, offset: f32, rng: ptr<function, u32>) -> vec3<f32> {
    var s = shaded(hit, towards);
    let arrives = direct(&s, offset, rng).diffuse + around(s.position, s.normal, s.flat_normal);
    // Metal has no colour of its own but throws its reflections about.
    return glow(hit) + arrives * mix(s.diffuse_color, s.f0, 0.7 * hit.surface.metallic);
}

/// Light a hit sends back to somebody who looks at it in a mirror.
fn picture(hit: RayHit, towards: vec3<f32>, offset: f32, rng: ptr<function, u32>) -> vec3<f32> {
    var s = shaded(hit, towards);
    let light = direct(&s, offset, rng);
    let next = reflect(towards, s.normal);
    var shine = room_reflection(s.position, s.flat_normal, next, hit.surface.perceptual_roughness)
        * s.reflected * (1.0 - s.coat_reflected);
    if s.coat_reflected > 0.0 {
        shine += room_reflection(s.position, s.flat_normal, next, s.coat_roughness) * s.coat_reflected;
    }
    let arrives = light.diffuse + around(s.position, s.normal, s.flat_normal) * (1.0 - s.coat_reflected);
    return glow(hit) + arrives * s.diffuse_color + light.specular + shine;
}

/// How far a surface is from a mirror: 0 shows a sharp picture, 1 only a sheen. The same in
/// `raster/half.wesl`.
fn blurs(roughness: f32) -> f32 {
    return smoothstep(0.03, 0.3, roughness);
}

/// What there is to see along a sharp ray, and how far away it is. `by_eye`: somebody looks along it,
/// through a pane or in a looking glass, and wants to see the picture that stands behind the window. A
/// highlight needs the real sky, see `view_outside` in `room_solari`. `blurry` as in `blurs`.
fn mirrored(origin: vec3<f32>, towards: vec3<f32>, spread: f32, width: f32, by_eye: bool, blurry: f32, rng: ptr<function, u32>) -> vec4<f32> {
    let ray = first_hit(origin, towards, RAY_T_MAX);
    let found = ray.kind != RAY_QUERY_INTERSECTION_NONE;
    let window = find_portal(origin, towards);
    let through_window = window.distance < select(RAY_T_MAX, ray.t, found);
    if !found {
        if through_window { return vec4(portal_sky(window.portal, towards), window.distance); }
        return vec4(room_reflection(origin, towards, towards, 0.0), 300.0);
    }
    let hit = resolve_ray_hit(ray, towards, width + ray.t * spread);
    if through_window {
        let backdrop = hit.surface.emissive;
        return vec4(select(portal_sky(window.portal, towards), backdrop, by_eye && brightness(backdrop) > 0.0), ray.t);
    }
    let offset = ray_offset(distance(view.world_position, hit.world_position));
    let brightest = mix(BRIGHTEST_MIRROR, BRIGHTEST_SHEEN, blurry);
    return vec4(limited(picture(hit, towards, offset, rng), brightest), ray.t);
}

/// The way on through a pane. A thin one does not bend light, but a milky one scatters it, by the
/// same facets that scatter what it mirrors.
fn through_pane(s: ptr<function, Shaded>, random: vec2<f32>) -> vec3<f32> {
    let facet = normalize(rough_ray((*s).normal, (*s).view, (*s).coat_roughness, random) + (*s).view);
    let tilt = facet - (*s).normal * dot(facet, (*s).normal);
    return normalize(tilt * (GLASS_INDEX - 1.0) - (*s).view);
}

/// For how many frames the surface in a block has been in the picture, or `CATCHING_UP` if it needs no more rays
/// than others.
fn age(at: vec2<u32>, far: f32, normal: vec3<f32>) -> f32 {
    if room.history == 0.0 { return CATCHING_UP; }
    let uv = (vec2<f32>(at) + 0.5) / floor((room.internal + 1.0) * 0.5);
    let moved = textureLoad(motion, vec2<i32>(uv * room.internal), 0).xy;
    let size = floor((room.previous_internal + 1.0) * 0.5);
    let place = (uv - moved) * size - 0.5;
    let base = vec2<i32>(floor(place));
    var oldest = 0.0;
    for (var i = 0; i < PLACES; i++) {
        let there = base + neighbour(i);
        if any(there < vec2(0)) || any(there >= vec2<i32>(size)) { continue; }
        let old = textureLoad(guide_before, there, 0);
        if same_surface(old, far, normal) { oldest = max(oldest, select(old.w, CATCHING_UP, old.w < 0.0)); }
        if oldest >= CATCHING_UP { break; }
    }
    if oldest > 0.0 { return oldest; }
    let there = vec2<i32>(round(place));
    if any(there < vec2(0)) || any(there >= vec2<i32>(size)) { return CATCHING_UP; }
    return select(CATCHING_UP, 0.0, came_out(textureLoad(guide_before, there, 0).x, far));
}

/// How many rays into its surroundings a block sends to catch up. 0 if it has seen enough.
fn looks_to_catch_up(at: vec2<u32>, far: f32, normal: vec3<f32>) -> u32 {
    let seen = age(at, far, normal);
    if seen >= CATCHING_UP { return 0u; }
    if all((at & vec2(7u)) == vec2(3u)) { atomicAdd(&fresh, 1u); }
    let size = floor((room.internal + 1.0) * 0.5);
    let share = min(1.0, MAY_CATCH_UP * size.x * size.y / (64.0 * max(f32(fresh_before), 1.0)));
    return u32(ceil(FIRST_LOOKS * (1.0 - seen / CATCHING_UP) * share));
}

/// A direction into the surroundings of a surface.
fn outwards(normal: vec3<f32>, spin: vec2<f32>) -> vec3<f32> {
    let ring = sqrt(spin.x);
    return orthonormalize(normal) * vec3(ring * cos(PI_2 * spin.y), ring * sin(PI_2 * spin.y), sqrt(1.0 - spin.x));
}

/// How much of the room is free along a short ray. The end of its range hands over to the baked light instead
/// of stopping.
fn free(short: RayIntersection) -> f32 {
    return select(smoothstep(0.5 * NEAR_RANGE, NEAR_RANGE, short.t), 1.0, short.kind == RAY_QUERY_INTERSECTION_NONE);
}

/// Light and shade from things near by, as one ray finds them.
fn look_around(origin: vec3<f32>, towards: vec3<f32>, offset: f32, rng: ptr<function, u32>) -> vec4<f32> {
    let short = first_hit(origin, towards, NEAR_RANGE);
    let open = free(short);
    if open >= 1.0 { return vec4(0.0, 0.0, 0.0, 1.0); }
    let hit = resolve_ray_hit(short, towards, short.t * 0.5);
    return vec4(limited(matt(hit, towards, offset, rng), BRIGHTEST_NEAR) * (1.0 - open), open);
}

/// What the rays of one pixel found.
struct Found {
    /// Distance, normal as an octahedron, 1. Zero without a surface.
    guide: vec4<f32>,
    near: vec4<f32>,
    mirror: vec4<f32>,
    shadow: vec4<f32>,
}

/// `turn`: this pixel may send the expensive rays, those that light up what they hit.
fn look(at: vec2<u32>, pixel: vec2<u32>, ray: u32, turn: bool, rng: ptr<function, u32>) -> Found {
    var found = Found(vec4(0.0), vec4(0.0, 0.0, 0.0, 1.0), vec4(0.0), vec4(1.0));
    let depth = textureLoad(depth_picture, pixel, 0);
    if depth <= 0.0 { return found; }
    // Every decision takes its own numbers.
    let decision = ray * 8u;
    let surface = unpack_surface(textureLoad(gbuffer, pixel, 0));
    let position = reconstruct_world_position(pixel, depth, room.internal, view.world_from_clip);
    let to_eye = view.world_position - position;
    let far = length(to_eye);
    var s = shade_setup(surface, position, to_eye / far, surface.normal);
    let normal = s.normal;
    let offset = ray_offset(far);
    let origin = position + normal * offset;
    // Bumps matter for what a pixel mirrors and sees around it, not for whether light gets to this place.
    let faces = block_normal(gbuffer, depth_picture, at, depth, room.internal);
    found.guide = vec4(view.clip_from_view[3][2] / depth, octahedral_encode(faces) * 2.0 - 1.0, 1.0);

    var shares = vec2(0.0);
    if lights.sun_count > 0u {
        let facing = dot(faces, lights.suns[0].direction);
        if facing > -0.25 || s.see_through > 0.0 {
            shares.x = sees_sun(leave(position, faces, offset, facing < 0.0), noise(at, decision));
        }
    }
    let dice = noise(at, decision + 1u);
    let picked = pick_lamp(position, faces, s.see_through, dice.x);
    if picked.total * view.exposure <= UNSEEN {
        shares.y = 1.0;
    } else {
        let lamp = lights.list[picked.lamp];
        let behind = dot(faces, lamp.position - position) < 0.0;
        let start = leave(position, faces, offset, behind);
        let incoming = sample_light(lamp, start, vec3(noise(at, decision + 2u), dice.y));
        shares.y = trace_shadow_ray(start, incoming.direction, incoming.distance);
    }

    var extra = 0u;
    if ray == 0u { extra = looks_to_catch_up(at, found.guide.x, faces); }
    let taking_turns = room.rays == 0u && extra == 0u;
    found.near = NO_RAY;
    if turn || extra > 0u {
        let spin = noise_by_turns(at, decision + 3u, taking_turns);
        found.near = look_around(origin, outwards(normal, spin), offset, rng);
        // It is the shade that comes out blotchy, so only the first ray brings light. With all of them in one loop
        // the pass took 1.3 ms longer at 7680x2160, even where no block sent more than one.
        for (var i = 1u; i < extra; i++) {
            found.near.a += free(first_hit(origin, outwards(normal, noise(at, decision + 3u + 64u * i)), NEAR_RANGE));
        }
        found.near.a /= f32(max(extra, 1u));
    }

    // The coat mirrors, if there is one, else the surface itself.
    let trust = 1.0 - smoothstep(0.75 * ROUGHEST, ROUGHEST, s.coat_roughness);
    let blurry = blurs(s.coat_roughness);
    // Neighbours share a sheen. A picture in a mirror needs every pixel.
    let only_sheen = blurry >= 1.0 && s.kind != CLASS_GLASS;
    if !turn && extra == 0u && only_sheen {
        found.mirror = select(vec4(0.0), NO_RAY, trust > 0.0);
        found.shadow = vec4(shares, s.coat_roughness, 300.0);
        return found;
    }
    let pixel_angle = 2.0 / (view.clip_from_view[1][1] * room.internal.y);
    let spread = pixel_angle + s.coat_roughness * s.coat_roughness * 0.5;
    var mirror = vec4(0.0, 0.0, 0.0, 300.0);
    if trust > 0.0 {
        let facet = noise_by_turns(at, decision + 4u, taking_turns && only_sheen);
        let towards = rough_ray(normal, s.view, s.coat_roughness, facet);
        if dot(towards, normal) > 0.0 {
            let reflectance = select(s.reflected, vec3(s.coat_reflected), s.coat > 0.0);
            mirror = mirrored(origin, towards, spread, far * pixel_angle, is_looking_glass(s.coat_roughness, reflectance), blurry, rng);
        }
    }
    if s.kind == CLASS_GLASS {
        // A pane shows two pictures at once, so they are weighted here: what it mirrors and what is
        // behind it. The distance is that of the one that is easier to see.
        let onward = through_pane(&s, noise(at, decision + 5u));
        let through = mirrored(position - s.view * offset, onward, spread, far * pixel_angle, true, blurry, rng);
        let behind = through.rgb * s.passes;
        let in_front = mirror.rgb * s.reflected * trust;
        mirror = vec4(in_front + behind, select(mirror.a, through.a, brightness(behind) > brightness(in_front)));
    }
    found.mirror = vec4(mirror.rgb, trust);
    found.shadow = vec4(shares, s.coat_roughness, min(mirror.a, 60000.0));
    return found;
}

@compute @workgroup_size(8, 8, 1)
fn trace(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let at = id.xy;
    collect_lamps(at, tile.xy, index);
    let half_size = vec2<u32>((room.internal + 1.0) * 0.5);
    if any(at >= half_size) { return; }
    var rng = hash(at.x + at.y * 65536u) ^ hash(room.frame);
    let last = vec2<u32>(room.internal) - 1u;
    // In a picture with very many pixels the blocks take turns with the expensive rays, like the fields
    // of a chessboard. Over two frames every block then looks from the same one of its four pixels.
    let taking_turns = room.rays == 0u;
    let turn = !taking_turns || ((at.x + at.y + room.frame) & 1u) == 0u;
    let from_corner = select(room.frame, room.frame >> 1u, taking_turns);
    // A different one of the four pixels every time, and more of them at a higher ray resolution.
    let first = look(at, min(at * 2u + corner(from_corner), last), 0u, turn, &rng);
    var sum = first;
    var total = 1.0;
    if first.guide.x > 0.0 {
        for (var ray = 1u; ray < room.rays; ray++) {
            let other = look(at, min(at * 2u + corner(room.frame + ray), last), ray, true, &rng);
            // Only pixels of the same surface may share.
            let nearby = abs(other.guide.x - first.guide.x) < 0.03 * first.guide.x;
            if !nearby || distance(other.guide.yz, first.guide.yz) > 0.3 { continue; }
            sum.near += other.near;
            sum.mirror += other.mirror;
            sum.shadow += other.shadow;
            total += 1.0;
        }
    }
    textureStore(guide_out, at, first.guide);
    textureStore(near_out, at, sum.near / total);
    textureStore(mirror_out, at, sum.mirror / total);
    textureStore(shadow_out, at, vec4(sum.shadow.rgb / total, first.shadow.a));
}

/// The four pixels of a block, one after the other.
fn corner(turn: u32) -> vec2<u32> {
    return vec2(turn & 1u, ((turn >> 1u) ^ turn) & 1u);
}
