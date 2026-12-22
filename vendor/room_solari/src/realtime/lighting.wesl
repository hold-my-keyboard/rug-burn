// The light of every pixel: rays aimed at the sun and at one of the lights that matter here, and
// one or two rays that look for light that bounced around. Small pictures take two of each.

import bevy_core_pipeline::tonemapping::tonemapping_luminance as luminance;
import bevy_render::maths::PI;
import package::realtime::bindings::{constants, depth_buffer, gbuffer, view};
import package::realtime::bounce::reflected_light;
import package::realtime::light_grid::receive_one_light;
import package::realtime::outputs::{HIT_DISTANCE_SKY, store_light, store_no_surface};
import package::realtime::random::{blue_noise, seed};
import package::realtime::surface::{CLASS_COATED, CLASS_GLASS, MIN_ROUGHNESS, reconstruct_world_position, unpack_surface};
import package::realtime::world_cache_query::{query_world_cache, WORLD_CACHE_CELL_LIFETIME};
import package::scene::bindings::{RAY_MASK_VISIBLE, ray_offset, RAY_T_MAX, resolve_ray_hit, trace_masked_ray};
import package::scene::brdf::{
    dark_pane, join, LOBE_BASE, LOBE_COAT, lobe_chances, look_through_pane, pick_lobe, sample_lobe, Shading, shading_of, SHARP_ROUGHNESS, Split
};
import package::scene::lights::{find_portal, glow_of, is_looking_glass, leave, mask_for, open_sky, receive_suns, view_outside};
import package::scene::random::{random_1, random_2, random_3};

enable wgpu_ray_query;

/// Reflections at least this smooth and this strong get a ray of their own in every pixel, next to
/// the one for everything else. Weaker ones share.
const OWN_RAY_ROUGHNESS = 0.25;
const OWN_RAY_REFLECTANCE = 0.03;
/// A reflection inside a reflection is followed when it is at least this strong.
const FOLLOW_REFLECTANCE = 0.2;
/// A lobe that reflects a smaller share than this of what the surface reflects gets no ray.
const LEAST_CHANCE = 0.02;

/// Brightest light a ray of a diffuse lobe may bring home, relative to white in the picture. Cuts off
/// the rare ray that hits the spot right next to a lamp. Rays of sharp lobes see such a spot in many
/// frames in a row, so their limit is higher.
const DIFFUSE_LIMIT = 8.0;

/// Which decision takes which blue noise.
const NOISE_SUN = 0u;
const NOISE_BOUNCE = 1u;
const NOISE_REFLECTION = 2u;
const NOISE_GLASS = 3u;
const NOISE_LIGHTS = 4u;
/// From the second ray for bounced light on. Far above the lights, however many samples those take.
const NOISE_MORE_BOUNCES = 64u;

/// Shadow rays towards lamps at the place that a surface smoother than this mirrors. The dots of a single
/// one stay visible there: what a clear mirror shows may not be blurred.
const CLEAR_MIRROR = 0.06;
const MIRRORED_LIGHTS = 2u;

/// What a ray found.
struct Seen {
    light: vec3<f32>,
    distance: f32,
}

/// Opening of the cone of directions a ray stands for, for texture detail.
fn cone_of(roughness: f32) -> f32 {
    return constants.pixel_angle + min(roughness * roughness, 0.5);
}

/// Follows a ray of a lobe with `lobe_roughness` until it finds enough light. `width` is the size of the
/// area it starts from, `first_mask` what the ray can see at first. `eye` says that somebody looks along
/// this ray, straight on or in a looking glass, see `view_outside`.
fn look(
    start: vec3<f32>,
    toward: vec3<f32>,
    lobe_roughness: f32,
    width: f32,
    first_mask: u32,
    eye: bool,
    rng: ptr<function, u32>,
) -> Seen {
    var seen = Seen(vec3(0.0), HIT_DISTANCE_SKY);
    var origin = start;
    var direction = toward;
    // Of the last lobe, and of the blurriest so far.
    var roughness = lobe_roughness;
    var path_roughness = lobe_roughness;
    var cone_width = width;
    var throughput = vec3(1.0);
    var mask = first_mask;
    var by_eye = eye;
    for (var bounce = 0u; bounce < constants.max_bounces; bounce++) {
        let ray = trace_masked_ray(origin, direction, mask);
        let found = ray.kind != RAY_QUERY_INTERSECTION_NONE;
        let window = find_portal(origin, direction);
        if window.distance < select(RAY_T_MAX, ray.t, found) {
            let backdrop_width = cone_width + ray.t * cone_of(path_roughness);
            seen.light += throughput * view_outside(window, ray, direction, backdrop_width, roughness, by_eye);
            break;
        }
        if !found {
            seen.light += throughput * open_sky(direction);
            break;
        }

        if bounce == 0u { seen.distance = ray.t; }
        cone_width += ray.t * cone_of(path_roughness);
        let hit = resolve_ray_hit(ray, direction, cone_width);
        seen.light += throughput * glow_of(hit, roughness);
        if path_roughness > SHARP_ROUGHNESS {
            seen.light += throughput * reflected_light(hit, direction, path_roughness, WORLD_CACHE_CELL_LIFETIME, rng);
            break;
        }

        let shading = shading_of(dark_pane(hit.surface), -direction);
        let offset = ray_offset(distance(view.world_position, hit.world_position));
        var light = receive_suns(shading, hit.world_position, offset, random_2(rng));
        let lamps = select(1u, MIRRORED_LIGHTS, bounce == 0u && path_roughness < CLEAR_MIRROR);
        for (var i = 0u; i < lamps; i++) {
            let pick = (f32(i) + random_1(rng)) / f32(lamps);
            let lamp = receive_one_light(shading, hit.world_position, offset, pick, random_3(rng), rng);
            light.diffuse += lamp.diffuse / f32(lamps);
            light.specular += lamp.specular / f32(lamps);
        }

        // Everything that was reflected before comes from the cache, only mirrors look further.
        let cached = query_world_cache(hit.world_position, hit.geometric_normal, WORLD_CACHE_CELL_LIFETIME, rng);
        light.diffuse += cached.indirect / PI;
        let albedos = shading.lobes.albedos;
        let follow = bounce + 1u < constants.max_bounces
            && albedos.specular_roughness < OWN_RAY_ROUGHNESS
            && luminance(albedos.specular) > FOLLOW_REFLECTANCE;
        if !follow { light.specular += cached.indirect / PI; }
        seen.light += throughput * join(shading, light);
        if !follow { break; }

        let lobe = select(LOBE_BASE, LOBE_COAT, hit.surface.kind == CLASS_COATED);
        let next = sample_lobe(shading, lobe, random_3(rng));
        throughput *= next.response.specular * albedos.specular;
        if all(throughput <= vec3(0.0)) { break; }
        origin = hit.world_position + hit.geometric_normal * offset;
        direction = next.direction;
        roughness = next.roughness;
        path_roughness = max(path_roughness, next.roughness);
        mask = mask_for(path_roughness);
        by_eye = by_eye && is_looking_glass(next.roughness, albedos.specular);
    }

    let blur = max(lobe_roughness, MIN_ROUGHNESS);
    let limit = DIFFUSE_LIMIT / (view.exposure * blur * blur);
    seen.light *= min(1.0, limit / max(luminance(seen.light), 1e-6));
    return seen;
}

/// Collects light for one pixel.
struct Gathered {
    light: Split,
    diffuse_distance: f32,
    specular_distance: f32,
}

/// Sends a ray out along one lobe and adds what it finds. `chance` is how likely this lobe was picked.
fn gather(
    gathered: ptr<function, Gathered>,
    shading: Shading,
    position: vec3<f32>,
    offset: f32,
    width: f32,
    lobe: u32,
    chance: f32,
    noise: vec3<f32>,
    rng: ptr<function, u32>,
) {
    let bounce = sample_lobe(shading, lobe, noise);
    if all(bounce.response.diffuse + bounce.response.specular <= vec3(0.0)) { return; }
    let origin = leave(shading, position, offset, bounce.through);
    let eye = is_looking_glass(bounce.roughness, shading.lobes.albedos.specular);
    let seen = look(origin, bounce.direction, bounce.roughness, width, mask_for(bounce.roughness), eye, rng);
    (*gathered).light.diffuse += bounce.response.diffuse * seen.light / chance;
    (*gathered).light.specular += bounce.response.specular * seen.light / chance;
    if any(bounce.response.diffuse > vec3(0.0)) {
        (*gathered).diffuse_distance = seen.distance;
    } else {
        (*gathered).specular_distance = seen.distance;
    }
}

/// Adds what is behind a pane of glass.
fn gather_through(gathered: ptr<function, Gathered>, shading: Shading, position: vec3<f32>, width: f32, noise: vec2<f32>, rng: ptr<function, u32>) {
    let through = look_through_pane(shading, noise);
    // Panes are closed slabs. The ray sees no glass at all, so it passes the back of the slab too.
    // Roughness 0 like the eye: no shadow ray helps to find the lamps behind a pane.
    let seen = look(position, through.direction, 0.0, width, RAY_MASK_VISIBLE, true, rng);
    let light = seen.light * through.tint;
    // The distance belongs to whatever is easier to see: this, or the reflection.
    if luminance(light) > luminance((*gathered).light.specular) { (*gathered).specular_distance = seen.distance; }
    (*gathered).light.specular += light;
}

@compute @workgroup_size(8, 8, 1)
fn light_pixels(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let pixel = global_id.xy;
    if any(pixel >= vec2<u32>(view.main_pass_viewport.zw)) { return; }
    let depth = textureLoad(depth_buffer, pixel, 0);
    let drawn = textureLoad(gbuffer, pixel, 0);
    // The sky, or something that is drawn without the G-buffer and lights itself.
    if depth == 0.0 || all(drawn == vec4(0u)) {
        store_no_surface(pixel);
        return;
    }

    var rng = seed(pixel.x + pixel.y * 65536u);
    let surface = unpack_surface(drawn);
    let position = reconstruct_world_position(pixel, depth, view.main_pass_viewport.zw, view.world_from_clip);
    let to_eye = view.world_position - position;
    let camera_distance = length(to_eye);
    let shading = shading_of(surface, to_eye / max(camera_distance, 1e-6));
    let offset = ray_offset(camera_distance);
    let width = camera_distance * constants.pixel_angle;

    var gathered: Gathered;
    gathered.light = receive_suns(shading, position, offset, blue_noise(pixel, NOISE_SUN, &rng).xy);
    let samples = max(constants.light_samples, 1u);
    for (var i = 0u; i < samples; i++) {
        let noise = blue_noise(pixel, NOISE_LIGHTS + i, &rng);
        let pick = (f32(i) + noise.z) / f32(samples);
        let light = receive_one_light(shading, position, offset, pick, vec3(noise.xy, random_1(&rng)), &rng);
        gathered.light.diffuse += light.diffuse / f32(samples);
        gathered.light.specular += light.specular / f32(samples);
    }

    var chances = lobe_chances(shading);
    let albedos = shading.lobes.albedos;
    if surface.kind == CLASS_GLASS {
        gather(&gathered, shading, position, offset, width, LOBE_BASE, 1.0, blue_noise(pixel, NOISE_REFLECTION, &rng), &rng);
        gather_through(&gathered, shading, position, width, blue_noise(pixel, NOISE_GLASS, &rng).xy, &rng);
        chances = vec3(chances.x, 0.0, 0.0);
    } else if albedos.specular_roughness < OWN_RAY_ROUGHNESS && luminance(albedos.specular) > OWN_RAY_REFLECTANCE {
        let mirror = select(LOBE_BASE, LOBE_COAT, surface.kind == CLASS_COATED);
        gather(&gathered, shading, position, offset, width, mirror, 1.0, blue_noise(pixel, NOISE_REFLECTION, &rng), &rng);
        chances[mirror] = 0.0;
    }
    let rest = chances.x + chances.y + chances.z;
    if rest > LEAST_CHANCE {
        chances /= rest;
        let bounces = max(constants.bounce_samples, 1u);
        for (var i = 0u; i < bounces; i++) {
            let lobe = pick_lobe(chances, random_1(&rng));
            let decision = select(NOISE_MORE_BOUNCES + i, NOISE_BOUNCE, i == 0u);
            // Each of them stands for its share of the light.
            let chance = chances[lobe] * f32(bounces);
            gather(&gathered, shading, position, offset, width, lobe, chance, blue_noise(pixel, decision, &rng), &rng);
        }
    }
    store_light(pixel, shading, gathered.light, gathered.diffuse_distance, gathered.specular_distance);
}
