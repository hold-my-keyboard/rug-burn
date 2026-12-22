// Follows light paths from the eye through the scene, one per pixel and frame, and averages them.
//
// One simplification: light that a mirror throws onto a rough surface comes out blurred, see
// `blur_caustics`.

import bevy_core_pipeline::tonemapping::tonemapping_luminance as luminance;
import bevy_render::view::View;
import package::realtime::surface::CLASS_GLASS;
import package::scene::bindings::{
    lights, RAY_MASK_VISIBLE, RAY_MASK_WITH_GLASS, ray_offset, RAY_T_MAX, resolve_ray_hit, trace_masked_ray
};
import package::scene::brdf::{blur_caustics, dark_pane, join, lobe_chances, look_through_pane, pick_lobe, sample_lobe, Shading, shading_of, Split};
import package::scene::lights::{
    find_portal, glow_of, GLOW_THROUGH_DEPTH, is_looking_glass, light_importance, mask_for, open_sky, receive, receive_suns,
    sample_light, view_outside
};
import package::scene::random::{hash, random_1, random_2, random_3};

enable wgpu_ray_query;

@group(1) @binding(0) var accumulation_texture: texture_storage_2d<rgba32float, read_write>;
@group(1) @binding(1) var view_output: texture_storage_2d<rgba16float, write>;
@group(1) @binding(2) var<uniform> view: View;

const MAX_BOUNCES = 24u;

/// Light of everything but the sun at a surface: compares every light there is and aims at one.
fn receive_any_light(shading: Shading, position: vec3<f32>, offset: f32, rng: ptr<function, u32>) -> Split {
    var sum = 0.0;
    var chosen = 0u;
    var chosen_importance = 0.0;
    for (var i = 0u; i < lights.light_count; i++) {
        let importance = light_importance(lights.list[i], shading, position);
        sum += importance;
        if importance > 0.0 && random_1(rng) * sum < importance {
            chosen = i;
            chosen_importance = importance;
        }
    }
    if chosen_importance <= 0.0 { return Split(vec3(0.0), vec3(0.0)); }
    let light = receive(shading, position, offset, sample_light(lights.list[chosen], position, random_3(rng)));
    let factor = sum / chosen_importance;
    return Split(light.diffuse * factor, light.specular * factor);
}

fn follow_path(start: vec3<f32>, toward: vec3<f32>, pixel_angle: f32, rng: ptr<function, u32>) -> vec3<f32> {
    var light = vec3(0.0);
    var throughput = vec3(1.0);
    var origin = start;
    var direction = toward;
    // The eye sees lamps and the sky directly, like a mirror does. Of the last lobe, and of the
    // blurriest so far.
    var roughness = 0.0;
    var path_roughness = 0.0;
    var by_eye = true;
    var mask = RAY_MASK_WITH_GLASS;
    for (var bounce = 0u; bounce < MAX_BOUNCES; bounce++) {
        let ray = trace_masked_ray(origin, direction, mask);
        let found = ray.kind != RAY_QUERY_INTERSECTION_NONE;
        let cone_width = select(0.0, ray.t * pixel_angle, bounce == 0u);
        let window = find_portal(origin, direction);
        if window.distance < select(RAY_T_MAX, ray.t, found) {
            light += throughput * view_outside(window, ray, direction, cone_width, roughness, by_eye);
            break;
        }
        if !found {
            light += throughput * open_sky(direction);
            break;
        }
        let hit = resolve_ray_hit(ray, direction, cone_width);
        light += throughput * glow_of(hit, roughness);

        // Only the eye looks through glass.
        var surface = blur_caustics(hit.surface, path_roughness);
        let pane = bounce == 0u && surface.kind == CLASS_GLASS;
        if !pane { surface = dark_pane(surface); }
        let shading = shading_of(surface, -direction);
        let offset = ray_offset(distance(view.world_position, hit.world_position));
        let sun = receive_suns(shading, hit.world_position, offset, random_2(rng));
        let lamp = receive_any_light(shading, hit.world_position, offset, rng);
        light += throughput * join(shading, Split(sun.diffuse + lamp.diffuse, sun.specular + lamp.specular));

        if pane {
            let through = look_through_pane(shading, random_2(rng));
            let staying = luminance(shading.lobes.specular + shading.lobes.diffuse);
            let chance = clamp(staying / max(staying + luminance(through.tint), 1e-6), 0.1, 0.9);
            if random_1(rng) >= chance {
                throughput *= through.tint / (1.0 - chance);
                origin = hit.world_position;
                direction = through.direction;
                mask = RAY_MASK_VISIBLE;
                continue;
            }
            throughput /= chance;
        }

        let chances = lobe_chances(shading);
        let lobe = pick_lobe(chances, random_1(rng));
        let next = sample_lobe(shading, lobe, random_3(rng));
        throughput *= join(shading, next.response) / chances[lobe];
        let survival = min(luminance(throughput), 1.0);
        if survival <= 0.0 { break; }
        if bounce > 2u {
            if random_1(rng) >= survival { break; }
            throughput /= survival;
        }
        origin = hit.world_position + hit.geometric_normal * select(offset, -max(offset, GLOW_THROUGH_DEPTH), next.through);
        direction = next.direction;
        roughness = next.roughness;
        path_roughness = max(path_roughness, next.roughness);
        by_eye = by_eye && is_looking_glass(next.roughness, shading.lobes.albedos.specular);
        mask = mask_for(path_roughness);
    }
    return light;
}

@compute @workgroup_size(8, 8, 1)
fn pathtrace(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let size = view.main_pass_viewport.zw;
    if any(global_id.xy >= vec2u(size)) {
        return;
    }

    let old_color = textureLoad(accumulation_texture, global_id.xy);
    var rng = hash((global_id.x + global_id.y * 65536u) ^ hash(u32(old_color.a)));

    // Shoot the first ray from the camera
    let pixel_uv = (vec2<f32>(global_id.xy) + random_2(&rng)) / size;
    let pixel_ndc = (pixel_uv * 2.0) - 1.0;
    let clip = view.world_from_clip * vec4(pixel_ndc.x, -pixel_ndc.y, 1.0, 1.0);
    let direction = normalize((clip.xyz / clip.w) - view.world_position);
    let pixel_angle = 2.0 / (view.clip_from_view[1][1] * size.y);
    let light = follow_path(view.world_position, direction, pixel_angle, &rng) * view.exposure;

    // Accumulation over time via running average
    let new_color = mix(old_color.rgb, light, 1.0 / (old_color.a + 1.0));
    textureStore(accumulation_texture, global_id.xy, vec4(new_color, old_color.a + 1.0));
    textureStore(view_output, global_id.xy, vec4(new_color, 1.0));
}
