// What a blurry ray finds: the light on the surface it hit, mostly from the world cache.

import package::realtime::bindings::view;
import package::realtime::light_grid::receive_one_light;
import package::realtime::world_cache_query::{cell_diagonal, query_world_cache};
import package::scene::bindings::{ray_offset, RayHit};
import package::scene::brdf::{blur_caustics, join, reflect_evenly, shading_of, Split};
import package::scene::lights::receive_suns;
import package::scene::random::{random_1, random_2, random_3};

enable wgpu_ray_query;

/// Light that a surface sends back along a ray of a lobe with `roughness`. `cell_lifetime` says how long
/// the cache should remember the place.
fn reflected_light(hit: RayHit, direction: vec3<f32>, roughness: f32, cell_lifetime: u32, rng: ptr<function, u32>) -> vec3<f32> {
    let shading = shading_of(blur_caustics(hit.surface, roughness), -direction);
    let cached = query_world_cache(hit.world_position, hit.geometric_normal, cell_lifetime, rng);
    // Two surfaces that touch can share a cell of the cache. Short rays look closer, or light would
    // leak through corners and contact shadows would be missing. New cells know nothing yet.
    if cached.known && hit.distance > cell_diagonal(hit.world_position) {
        return reflect_evenly(shading, cached.light);
    }
    let offset = ray_offset(distance(view.world_position, hit.world_position));
    let sun = receive_suns(shading, hit.world_position, offset, random_2(rng));
    let lamp = receive_one_light(shading, hit.world_position, offset, random_1(rng), random_3(rng), rng);
    return join(shading, Split(sun.diffuse + lamp.diffuse, sun.specular + lamp.specular)) + reflect_evenly(shading, cached.indirect);
}
