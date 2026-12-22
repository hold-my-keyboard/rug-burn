import bevy_core_pipeline::tonemapping::tonemapping_luminance as luminance;
import bevy_render::maths::PI;
import package::realtime::bindings::{constants, view, world_cache};
import package::realtime::bounce::reflected_light;
import package::realtime::light_grid::receive_one_light;
import package::realtime::random::{seed};
import package::realtime::surface::{CLASS_STANDARD, Surface};
import package::scene::bindings::{ray_offset, resolve_ray_hit, trace_ray};
import package::scene::brdf::{LOBE_DIFFUSE, sample_lobe, Shading, shading_of};
import package::scene::lights::{find_portal, glow_of, open_sky, receive_suns};
import package::scene::random::{random_1, random_2, random_3};

enable wgpu_ray_query;

/// A new cell looks around with this many rays at once, and that counts for so many samples. A single ray
/// would be a coloured spot on everything that reads the cell in its first frames.
const FIRST_RAYS = 8u;
const FIRST_SAMPLES = 4.0;

/// A plain white surface: what it reflects tells how much light arrives.
fn white_paper(normal: vec3<f32>) -> Shading {
    return shading_of(Surface(normal, vec3(1.0), vec3(0.0), 1.0, 0.0, 0.0, CLASS_STANDARD, 0.0, 0.0, 0.0, 0.0), normal);
}

/// Adds one sample of the light at every cell in use.
@compute @workgroup_size(64, 1, 1)
fn update_world_cache(@builtin(global_invocation_id) active_cell_id: vec3<u32>) {
    if active_cell_id.x >= world_cache.active_cells_count { return; }

    let cell_index = world_cache.active_cell_indices[active_cell_id.x];
    let geometry_data = world_cache.geometry_data[cell_index];
    var rng = seed(cell_index);
    let old = world_cache.light[cell_index];
    let old_indirect = world_cache.indirect[cell_index];

    // Too many cells: update some of them, new ones always.
    let chance = f32(constants.world_cache_cell_updates_soft_target) / f32(world_cache.active_cells_count);
    let is_new = old.a <= 0.0;
    if !is_new && random_1(&rng) >= chance { return; }

    let position = geometry_data.world_position;
    let paper = white_paper(geometry_data.world_normal);
    let offset = ray_offset(distance(view.world_position, position));

    var direct = receive_suns(paper, position, offset, random_2(&rng)).diffuse;
    let samples = max(constants.world_cache_light_samples, 1u);
    for (var i = 0u; i < samples; i++) {
        let pick = (f32(i) + random_1(&rng)) / f32(samples);
        direct += receive_one_light(paper, position, offset, pick, random_3(&rng), &rng).diffuse / f32(samples);
    }
    direct *= PI;

    var indirect = vec3(0.0);
    let origin = position + geometry_data.world_normal * offset;
    let cell_life = atomicLoad(&world_cache.life[cell_index]);
    let rays = select(1u, FIRST_RAYS, is_new);
    for (var i = 0u; i < rays; i++) {
        let bounce = sample_lobe(paper, LOBE_DIFFUSE, random_3(&rng));
        let ray = trace_ray(origin, bounce.direction, 0.0, constants.world_cache_max_gi_ray_distance, RAY_FLAG_NONE);
        let window = find_portal(origin, bounce.direction);
        if ray.kind == RAY_QUERY_INTERSECTION_NONE {
            indirect += open_sky(bounce.direction);
        } else if ray.t < window.distance {
            let hit = resolve_ray_hit(ray, bounce.direction, ray.t * 0.5);
            indirect += reflected_light(hit, bounce.direction, 1.0, cell_life, &rng) + glow_of(hit, 1.0);
        }
    }
    indirect *= PI / f32(rays);

    // https://bsky.app/profile/gboisse.bsky.social/post/3m5blga3ftk2a
    let light = direct + indirect;
    let sample_count = min(old.a + select(1.0, FIRST_SAMPLES, is_new), constants.world_cache_max_temporal_samples);
    let change = abs(old_indirect.a) / max(luminance(old.rgb), 0.001);
    let max_sample_count = mix(constants.world_cache_max_temporal_samples, 1.0, pow(saturate(change), 1.0 / 8.0));
    var blend_amount = 1.0 / min(sample_count, max_sample_count);
    if is_new || constants.reset != 0u { blend_amount = 1.0; }

    let blended = mix(old.rgb, light, blend_amount);
    var delta = mix(old_indirect.a, luminance(blended) - luminance(old.rgb), 1.0 / 8.0);
    if constants.reset != 0u { delta = 0.0; }
    world_cache.light[cell_index] = vec4(blended, sample_count);
    world_cache.indirect[cell_index] = vec4(mix(old_indirect.rgb, indirect, blend_amount), delta);
}
