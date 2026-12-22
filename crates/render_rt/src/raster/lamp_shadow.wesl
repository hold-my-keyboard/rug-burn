// Shadows of lamps and headlights from their shadow maps, with the soft edge that the size of the
// lamp gives: sharp under a tyre, wide under a table.

import bevy_pbr::render::{
    mesh_view_bindings::{
        clustered_lights, directional_shadow_textures, directional_shadow_textures_comparison_sampler, lights,
        point_shadow_textures, point_shadow_textures_comparison_sampler,
    },
    mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE,
};
import bevy_render::maths::{orthonormalize, PI};
import package::raster::room::smooth_sampler;

const SEARCH_STEPS = 6u;
const FILTER_STEPS = 10u;
/// The search looks for things that are at least this share of the way from the lamp.
const NEAREST_BLOCKER = 0.3;

struct Lamp {
    id: u32,
    is_spot: bool,
    /// Distance of the near side of the shadow map.
    near: f32,
    /// Turns world directions into the view of a spot light.
    to_view: mat3x3<f32>,
    tangent: f32,
}

/// Direction a spot light points in.
fn spot_forward(id: u32) -> vec3<f32> {
    let light = &clustered_lights.data[id];
    let xz = (*light).light_custom_data.xy;
    let y = sqrt(max(0.0, 1.0 - dot(xz, xz)));
    return vec3(xz.x, select(y, -y, ((*light).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u), xz.y);
}

/// Depth along the axis of the shadow map that covers the direction `from_lamp`.
fn depth_axis(lamp: Lamp, from_lamp: vec3<f32>) -> f32 {
    if lamp.is_spot { return -(from_lamp * lamp.to_view).z; }
    let a = abs(from_lamp);
    return max(a.x, max(a.y, a.z));
}

fn spot_uv(lamp: Lamp, from_lamp: vec3<f32>) -> vec2<f32> {
    let v = from_lamp * lamp.to_view;
    return v.xy / max(lamp.tangent * -v.z, 1e-4) * vec2(0.5, -0.5) + 0.5;
}

/// Distance along that axis of the first thing the lamp sees in a direction.
fn first_thing(lamp: Lamp, from_lamp: vec3<f32>) -> f32 {
    var depth: f32;
    if lamp.is_spot {
        depth = textureSampleLevel(directional_shadow_textures, smooth_sampler,
            spot_uv(lamp, from_lamp), i32(lamp.id) + lights.spot_light_shadowmap_offset, 0i);
    } else {
        depth = textureSampleLevel(point_shadow_textures, smooth_sampler,
            from_lamp * vec3(1.0, 1.0, -1.0), i32(lamp.id), 0i);
    }
    return lamp.near / max(depth, 1e-6);
}

fn reached(lamp: Lamp, from_lamp: vec3<f32>, axis: f32) -> f32 {
    let depth = lamp.near / axis;
    if lamp.is_spot {
        return textureSampleCompareLevel(directional_shadow_textures, directional_shadow_textures_comparison_sampler,
            spot_uv(lamp, from_lamp), i32(lamp.id) + lights.spot_light_shadowmap_offset, depth);
    }
    return textureSampleCompareLevel(point_shadow_textures, point_shadow_textures_comparison_sampler,
        from_lamp * vec3(1.0, 1.0, -1.0), i32(lamp.id), depth);
}

fn spiral(i: u32, count: u32, noise: vec2<f32>) -> vec2<f32> {
    let radius = sqrt((f32(i) + noise.y) / f32(count));
    let theta = f32(i) * 2.399963 + noise.x * 2.0 * PI;
    return vec2(cos(theta), sin(theta)) * radius;
}

/// Share of a lamp that reaches a point.
fn lamp_shadow(id: u32, is_spot: bool, position: vec3<f32>, flat_normal: vec3<f32>, noise: vec2<f32>) -> f32 {
    let light = &clustered_lights.data[id];
    var lamp: Lamp;
    lamp.id = id;
    lamp.is_spot = is_spot;
    lamp.near = (*light).shadow_map_near_z;
    if is_spot {
        lamp.to_view = orthonormalize(-spot_forward(id));
        lamp.tangent = (*light).spot_light_tan_angle;
    }
    let straight = position - (*light).position_radius.xyz;
    let far = length(straight);
    // One texel of the shadow map at this distance.
    let texel = (*light).shadow_normal_bias * far;
    let from_lamp = straight + flat_normal * texel;
    let axis = depth_axis(lamp, from_lamp);
    if axis <= lamp.near { return 1.0; }
    let sides = orthonormalize(from_lamp / far);
    let size = max((*light).position_radius.w, 0.02);
    let slope = dot(from_lamp, flat_normal);

    let search = max(size * (1.0 / NEAREST_BLOCKER - 1.0), 2.0 * texel);
    var blockers = 0.0;
    var ratio = 0.0;
    for (var i = 0u; i < SEARCH_STEPS; i++) {
        let offset = spiral(i, SEARCH_STEPS, noise) * search;
        let towards = on_surface(from_lamp + sides[0] * offset.x + sides[1] * offset.y, flat_normal, slope);
        let here = depth_axis(lamp, towards);
        let seen = first_thing(lamp, towards);
        if seen < here - texel - 0.005 * here {
            blockers += 1.0;
            ratio += seen / here;
        }
    }
    if blockers == 0.0 { return 1.0; }
    ratio = max(ratio / blockers, NEAREST_BLOCKER);
    let soft = clamp(size * (1.0 / ratio - 1.0), texel, search);
    var light_left = 0.0;
    for (var i = 0u; i < FILTER_STEPS; i++) {
        let offset = spiral(i, FILTER_STEPS, noise.yx) * soft;
        let towards = on_surface(from_lamp + sides[0] * offset.x + sides[1] * offset.y, flat_normal, slope);
        light_left += reached(lamp, towards, depth_axis(lamp, towards) - 0.5 * texel);
    }
    return light_left / f32(FILTER_STEPS);
}

/// Where a direction from the lamp meets the surface that is lit, so a slanted surface does not
/// shadow itself. Falls back to the direction itself at grazing angles.
fn on_surface(from_lamp: vec3<f32>, flat_normal: vec3<f32>, slope: f32) -> vec3<f32> {
    let along = dot(from_lamp, flat_normal);
    let stretch = slope / select(along, -1e-4, abs(along) < 1e-4);
    return from_lamp * clamp(stretch, 0.6, 1.6);
}
