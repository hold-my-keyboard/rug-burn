// The sun map, ray traced: how far the light gets through every point of the window. Everything
// in the scene cuts into it, from the slats of the blinds to a car in the sun.
import package::volumetrics::shaders::air::Air;
import room_solari::scene::bindings::{RAY_MASK_SHADOW, tlas};

enable wgpu_ray_query;

@group(1) @binding(0) var<uniform> air: Air;
@group(1) @binding(1) var sun_map: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8, 1)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) / f32(air.counts.w) * 2.0 - 1.0;
    let start = air.portal_origin.xyz + uv.x * air.portal_right.xyz + uv.y * air.portal_up.xyz;
    var query: ray_query;
    rayQueryInitialize(&query, tlas, RayDesc(
        RAY_FLAG_NONE, RAY_MASK_SHADOW, 0.01, 1.0e4, start, air.sun_direction.xyz,
    ));
    rayQueryProceed(&query);
    let hit = rayQueryGetCommittedIntersection(&query);
    let way = select(hit.t, 1.0e6, hit.kind == RAY_QUERY_INTERSECTION_NONE);
    textureStore(sun_map, id.xy, vec4<f32>(way, 0.0, 0.0, 0.0));
}
