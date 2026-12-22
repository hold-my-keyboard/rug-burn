// The sun map without ray tracing: read from the shadow maps of the sun. A point of the window
// keeps its place in a cascade all the way along a sun ray, so one look into each is enough.
import bevy_pbr::render::mesh_view_types::Lights;
import package::volumetrics::shaders::air::Air;

@group(1) @binding(0) var<uniform> air: Air;
@group(1) @binding(1) var sun_map: texture_storage_2d<r32float, write>;
@group(1) @binding(2) var<uniform> lights: Lights;
@group(1) @binding(3) var shadow_maps: texture_depth_2d_array;

@compute @workgroup_size(8, 8, 1)
fn read(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) / f32(air.counts.w) * 2.0 - 1.0;
    let start = air.portal_origin.xyz + uv.x * air.portal_right.xyz + uv.y * air.portal_up.xyz;
    let size = vec2<f32>(textureDimensions(shadow_maps));
    let sun = &lights.directional_lights[0];
    var way = 1.0e6;
    for (var i = 0u; i < (*sun).num_cascades; i += 1u) {
        let matrix = (*sun).cascades[i].clip_from_world;
        let clip = matrix * vec4<f32>(start, 1.0);
        let place = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
        if any(place < vec2<f32>(0.0)) || any(place >= vec2<f32>(1.0)) {
            continue;
        }
        let layer = (*sun).depth_texture_base_index + i;
        let depth = textureLoad(shadow_maps, vec2<i32>(place * size), layer, 0);
        let per_unit = (matrix * vec4<f32>(air.sun_direction.xyz, 0.0)).z;
        // Zero means that nothing is in the way as far as this cascade looks.
        if depth > 0.0 && abs(per_unit) > 1.0e-9 {
            let hit = (depth - clip.z) / per_unit;
            if hit > 0.0 {
                way = min(way, hit);
            }
        }
    }
    textureStore(sun_map, id.xy, vec4<f32>(way, 0.0, 0.0, 0.0));
}
