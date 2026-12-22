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
/// Light from things near by, and the share of the room that is free.
@group(1) @binding(5) var near_out: texture_storage_2d<rgba16float, write>;
/// Reflected light, and how much it is to be trusted. For glass everything there is to see in it.
@group(1) @binding(6) var mirror_out: texture_storage_2d<rgba16float, write>;
/// Visible share of the sun, visible share of the lamps, roughness of the reflection, and how far
/// away the reflected thing is.
@group(1) @binding(7) var shadow_out: texture_storage_2d<rgba16float, write>;

/// The short ray sees this far, in units: what the grid of baked light (8 units) is too coarse for.
const NEAR_RANGE = 18.0;
/// Reflections rougher than this come from the baked room alone.
const ROUGHEST = 0.55;
/// A ray brings home at most this much light, relative to white in the picture. Without a limit one
/// lucky ray in a thousand leaves a spark.
const BRIGHTEST_NEAR = 4.0;
const BRIGHTEST_MIRROR = 24.0;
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
    let shift = hash(decision * 7919u + room.frame / NOISE_FRAMES);
    let place = (at + vec2(shift & 0xffffu, shift >> 16u)) % NOISE_SIZE;
    return textureLoad(blue_noise, place, room.frame % NOISE_FRAMES, 0).xy * (255.0 / 256.0);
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

/// One lamp out of all, picked by how much of its light would arrive.
struct Picked {
    lamp: u32,
    /// All that arrives over what this lamp brings.
    share: f32,
}

/// Where a ray hits something, only this many lamps are looked at. Each stands for others.
const LAMPS_AT_HITS = 32u;

/// Looks at every lamp, or beginning with the one called `first` at one in `every`.
fn pick_lamp(position: vec3<f32>, normal: vec3<f32>, see_through: f32, dice: f32, first: u32, every: u32) -> Picked {
    var lamp = NO_LAMP;
    var chosen = 0.0;
    var total = 0.0;
    var roll = dice;
    for (var i = first; i < lights.light_count; i += every) {
        if lights.list[i].kind != LIGHT_LAMP { continue; }
        let lux = light_reach(lights.list[i], position, 0.0);
        if lux <= 0.0 { continue; }
        let facing = dot(normalize(lights.list[i].position - position), normal);
        let weight = lux * max(facing + 0.05, -facing * see_through);
        if weight <= 0.0 { continue; }
        total += weight;
        let chance = weight / total;
        if roll < chance {
            lamp = i;
            chosen = weight;
            roll /= chance;
        } else {
            roll = (roll - chance) / max(1.0 - chance, 1e-6);
        }
    }
    return Picked(lamp, total * f32(every) / max(chosen, 1e-9));
}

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
    let picked = pick_lamp((*s).position, (*s).normal, 0.0, random.z, u32(random_1(rng) * f32(every)) % every, every);
    if picked.lamp != NO_LAMP {
        let incoming = sample_light(lights.list[picked.lamp], origin, random);
        if dot((*s).normal, incoming.direction) > 0.0
            && trace_shadow_ray(origin, incoming.direction, incoming.distance) > 0.0 {
            add_light(s, &sum, incoming.direction, incoming.illuminance * picked.share, incoming.spread);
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

/// What there is to see along a sharp ray, and how far away it is. `by_eye`: somebody looks along it,
/// through a pane or in a looking glass, and wants to see the picture that stands behind the window. A
/// highlight needs the real sky, see `view_outside` in `room_solari`.
fn mirrored(origin: vec3<f32>, towards: vec3<f32>, spread: f32, width: f32, by_eye: bool, rng: ptr<function, u32>) -> vec4<f32> {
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
    return vec4(limited(picture(hit, towards, offset, rng), BRIGHTEST_MIRROR), ray.t);
}

/// The way on through a pane. A thin one does not bend light, but a milky one scatters it, by the
/// same facets that scatter what it mirrors.
fn through_pane(s: ptr<function, Shaded>, random: vec2<f32>) -> vec3<f32> {
    let facet = normalize(rough_ray((*s).normal, (*s).view, (*s).coat_roughness, random) + (*s).view);
    let tilt = facet - (*s).normal * dot(facet, (*s).normal);
    return normalize(tilt * (GLASS_INDEX - 1.0) - (*s).view);
}

/// What the rays of one pixel found.
struct Found {
    /// Distance, normal as an octahedron, 1. Zero without a surface.
    guide: vec4<f32>,
    near: vec4<f32>,
    mirror: vec4<f32>,
    shadow: vec4<f32>,
}

fn look(at: vec2<u32>, pixel: vec2<u32>, ray: u32, rng: ptr<function, u32>) -> Found {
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
    found.guide = vec4(view.clip_from_view[3][2] / depth, octahedral_encode(surface.normal) * 2.0 - 1.0, 1.0);

    var shares = vec2(0.0);
    if lights.sun_count > 0u {
        let facing = dot(normal, lights.suns[0].direction);
        if facing > -0.25 || s.see_through > 0.0 {
            shares.x = sees_sun(leave(position, normal, offset, facing < 0.0), noise(at, decision));
        }
    }
    let dice = noise(at, decision + 1u);
    let picked = pick_lamp(position, normal, s.see_through, dice.x, 0u, 1u);
    if picked.lamp != NO_LAMP {
        let lamp = lights.list[picked.lamp];
        let behind = dot(normal, lamp.position - position) < 0.0;
        let start = leave(position, normal, offset, behind);
        let incoming = sample_light(lamp, start, vec3(noise(at, decision + 2u), dice.y));
        shares.y = trace_shadow_ray(start, incoming.direction, incoming.distance);
    }

    // Light and shade from things near by.
    let spin = noise(at, decision + 3u);
    let ring = sqrt(spin.x);
    let outwards = orthonormalize(normal) * vec3(ring * cos(PI_2 * spin.y), ring * sin(PI_2 * spin.y), sqrt(1.0 - spin.x));
    let short = first_hit(origin, outwards, NEAR_RANGE);
    if short.kind != RAY_QUERY_INTERSECTION_NONE {
        // Hands over to the baked light instead of stopping.
        let counts = 1.0 - smoothstep(0.5 * NEAR_RANGE, NEAR_RANGE, short.t);
        let hit = resolve_ray_hit(short, outwards, short.t * 0.5);
        found.near = vec4(limited(matt(hit, outwards, offset, rng), BRIGHTEST_NEAR) * counts, 1.0 - counts);
    }

    // The coat mirrors, if there is one, else the surface itself.
    let trust = 1.0 - smoothstep(0.75 * ROUGHEST, ROUGHEST, s.coat_roughness);
    let pixel_angle = 2.0 / (view.clip_from_view[1][1] * room.internal.y);
    let spread = pixel_angle + s.coat_roughness * s.coat_roughness * 0.5;
    var mirror = vec4(0.0, 0.0, 0.0, 300.0);
    if trust > 0.0 {
        let towards = rough_ray(normal, s.view, s.coat_roughness, noise(at, decision + 4u));
        if dot(towards, normal) > 0.0 {
            let reflectance = select(s.reflected, vec3(s.coat_reflected), s.coat > 0.0);
            mirror = mirrored(origin, towards, spread, far * pixel_angle, is_looking_glass(s.coat_roughness, reflectance), rng);
        }
    }
    if s.kind == CLASS_GLASS {
        // A pane shows two pictures at once, so they are weighted here: what it mirrors and what is
        // behind it. The distance is that of the one that is easier to see.
        let onward = through_pane(&s, noise(at, decision + 5u));
        let through = mirrored(position - s.view * offset, onward, spread, far * pixel_angle, true, rng);
        let behind = through.rgb * s.passes;
        let in_front = mirror.rgb * s.reflected * trust;
        mirror = vec4(in_front + behind, select(mirror.a, through.a, brightness(behind) > brightness(in_front)));
    }
    found.mirror = vec4(mirror.rgb, trust);
    found.shadow = vec4(shares, s.coat_roughness, min(mirror.a, 60000.0));
    return found;
}

@compute @workgroup_size(8, 8, 1)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = id.xy;
    let half_size = vec2<u32>((room.internal + 1.0) * 0.5);
    if any(at >= half_size) { return; }
    var rng = hash(at.x + at.y * 65536u) ^ hash(room.frame);
    let last = vec2<u32>(room.internal) - 1u;
    // A different one of the four pixels every frame, and more of them at a higher ray resolution.
    let first = look(at, min(at * 2u + corner(room.frame), last), 0u, &rng);
    var sum = first;
    var total = 1.0;
    if first.guide.x > 0.0 {
        for (var ray = 1u; ray < room.rays; ray++) {
            let other = look(at, min(at * 2u + corner(room.frame + ray), last), ray, &rng);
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
