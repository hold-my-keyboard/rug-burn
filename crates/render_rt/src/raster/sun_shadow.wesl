// Shadow of the sun from the cascades, sharp where it touches and soft far from what casts it.

import bevy_pbr::render::mesh_view_bindings::{
    directional_shadow_textures, directional_shadow_textures_comparison_sampler, lights,
};
import bevy_pbr::render::shadows::get_cascade_index;
import bevy_render::maths::PI;
import package::raster::room::room;

/// Width of the sun in the sky in radians.
const SUN_WIDTH = 0.0093;
/// Way of the sunlight through the room until the size of the room is known.
const LONGEST_WAY = 420.0;
/// Softest edge in texels of the shadow map, so the samples do not get too thin.
const WIDEST = 40.0;
const SEARCH_STEPS = 12u;
const FILTER_STEPS = 16u;

/// Point `i` of `count` on a disk, turned and shifted outwards by two random numbers.
fn disk(i: u32, count: u32, noise: vec2<f32>) -> vec2<f32> {
    let radius = sqrt((f32(i) + noise.y) / f32(count));
    let theta = f32(i) * 2.399963 + noise.x * 2.0 * PI;
    return vec2(cos(theta), sin(theta)) * radius;
}

/// How far a ray towards the sun goes until it leaves the room: where the blinds hang.
fn way_through_room(position: vec3<f32>, to_sun: vec3<f32>) -> f32 {
    if room.ready == 0.0 { return LONGEST_WAY; }
    let ray = select(to_sun, vec3(1e-4), abs(to_sun) < vec3(1e-4));
    let far_corner = room.min + room.cell * room.size;
    let exits = (select(room.min, far_corner, ray > vec3(0.0)) - position) / ray;
    return clamp(min(exits.x, min(exits.y, exits.z)), 1.0, LONGEST_WAY);
}

/// Share of the sun that reaches a point. `noise` (0 to 1) should change every frame.
fn sun_shadow(light_id: u32, position: vec3<f32>, flat_normal: vec3<f32>, view_z: f32, noise: vec2<f32>) -> f32 {
    let light = &lights.directional_lights[light_id];
    var index = get_cascade_index(light_id, view_z);
    // Farther away than anything in the room: the sun only comes in through the window.
    if index >= (*light).num_cascades { return 0.0; }
    // Mix two cascades by chance near the border instead of reading both.
    let border = (*light).cascades[index].far_bound;
    let into_border = (-view_z / border - (1.0 - (*light).cascades_overlap_proportion)) / (*light).cascades_overlap_proportion;
    if into_border > noise.y && index + 1u < (*light).num_cascades { index += 1u; }

    let cascade = &(*light).cascades[index];
    let texel = (*cascade).texel_size;
    let to_sun = (*light).direction_to_light.xyz;
    let slope = max(dot(flat_normal, to_sun), 0.05);
    let origin = position + flat_normal * texel * 0.8 + to_sun * texel * 0.3;
    let clip = (*cascade).clip_from_world * vec4(origin, 1.0);
    let ndc = clip.xyz / clip.w;
    if any(abs(ndc.xy) > vec2(1.0)) || ndc.z > 1.0 || ndc.z < 0.0 { return 1.0; }
    let center = ndc.xy * vec2(0.5, -0.5) + 0.5;

    // The rows of the matrix are the axes of the shadow map, scaled from units to its range.
    let row_x = vec3((*cascade).clip_from_world[0].x, (*cascade).clip_from_world[1].x, (*cascade).clip_from_world[2].x);
    let row_y = vec3((*cascade).clip_from_world[0].y, (*cascade).clip_from_world[1].y, (*cascade).clip_from_world[2].y);
    let row_z = vec3((*cascade).clip_from_world[0].z, (*cascade).clip_from_world[1].z, (*cascade).clip_from_world[2].z);
    let scale = vec3(length(row_x), length(row_y), length(row_z));
    let axis_x = row_x / scale.x;
    let axis_y = row_y / scale.y;
    // How much deeper the surface gets per unit sideways: every sample is compared with its own
    // depth, so a slanted floor does not shadow itself.
    let tilt = -vec2(dot(flat_normal, axis_x), dot(flat_normal, axis_y)) / slope;
    let layer = i32((*light).depth_texture_base_index + index);
    let map_size = vec2<f32>(textureDimensions(directional_shadow_textures));

    let way = way_through_room(position, to_sun);
    let search = clamp(SUN_WIDTH * 0.5 * way, 2.0 * texel, WIDEST * texel);
    var blockers = 0.0;
    var blocker_height = 0.0;
    for (var i = 0u; i < SEARCH_STEPS; i++) {
        let offset = disk(i, SEARCH_STEPS, noise) * search;
        let uv = center + offset * scale.xy * vec2(0.5, -0.5);
        let pixel = vec2<i32>(clamp(uv * map_size, vec2(0.0), map_size - 1.0));
        // Units towards the sun from the surface to what the shadow map saw there.
        let seen = textureLoad(directional_shadow_textures, pixel, layer, 0);
        var height = (seen - ndc.z) / scale.z - dot(tilt, offset);
        // Things between the cascade and the sun are squeezed onto its near side. The window is
        // the most likely one.
        if seen >= 0.9999 { height = max(height, way); }
        if height > texel * 1.5 {
            blockers += 1.0;
            blocker_height += height;
        }
    }
    if blockers == 0.0 { return 1.0; }

    let softness = clamp(blocker_height / blockers * SUN_WIDTH * 0.5, 0.7 * texel, search);
    var light_left = 0.0;
    for (var i = 0u; i < FILTER_STEPS; i++) {
        let offset = disk(i, FILTER_STEPS, noise.yx) * softness;
        let uv = center + offset * scale.xy * vec2(0.5, -0.5);
        let depth = ndc.z + (dot(tilt, offset) + texel * 0.6 / slope * 0.5) * scale.z;
        light_left += textureSampleCompareLevel(
            directional_shadow_textures, directional_shadow_textures_comparison_sampler, uv, layer, depth);
    }
    return light_left / f32(FILTER_STEPS);
}
