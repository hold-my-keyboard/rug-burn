// Light and shade from things next to a pixel, found in the depth buffer, at half resolution.
//
// Around every pixel a few lines are walked outwards. Everything met on the way covers a part of
// the half circle above the surface (a mask of 32 sectors, Therrien et al. 2023), and sends the
// light it had in the last picture from there. What stays free sees the baked room instead.

import bevy_render::maths::PI;
import bevy_render::view::View;
import room_solari::realtime::surface::unpack_surface;
import package::raster::{past::block_normal, room::Room};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> room: Room;
@group(0) @binding(2) var depth_picture: texture_depth_2d;
@group(0) @binding(3) var gbuffer: texture_2d<u32>;
@group(0) @binding(4) var motion: texture_2d<f32>;
@group(0) @binding(5) var previous_picture: texture_2d<f32>;
@group(0) @binding(6) var smooth_sampler: sampler;
/// Distance, normal as an octahedron, 1.
@group(0) @binding(7) var guide_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var near_out: texture_storage_2d<rgba16float, write>;

/// How far to look, in units: what the grid of baked light (8 units) is too coarse to see. Never
/// farther than this share of the picture height.
const RADIUS = 9.0;
const LARGEST_RADIUS = 0.22;
/// Things are taken to be this thick, so light passes behind a chair leg.
const THICKNESS = 2.2;
const LINES = 2u;
const STEPS = 6u;

fn distance_at(pixel: vec2<i32>) -> f32 {
    return view.clip_from_view[3][2] / max(textureLoad(depth_picture, pixel, 0), 1e-7);
}

/// Position relative to the camera, looking along -z.
fn position_at(pixel: vec2<i32>) -> vec3<f32> {
    let ndc = ((vec2<f32>(pixel) + 0.5) / room.internal - 0.5) * vec2(2.0, -2.0);
    let far = distance_at(pixel);
    let clip_offset = vec2(view.clip_from_view[2][0], view.clip_from_view[2][1]);
    let across = (ndc + clip_offset) / vec2(view.clip_from_view[0][0], view.clip_from_view[1][1]);
    return vec3(across * far, -far);
}

fn octahedral(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let folded = (1.0 - abs(p.yx)) * select(vec2(-1.0), vec2(1.0), p >= vec2(0.0));
    return select(p, folded, n.z < 0.0);
}

fn noise(pixel: vec2<u32>, shift: f32) -> f32 {
    let p = vec2<f32>(pixel) + 5.588238 * f32(room.frame) + shift;
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

/// The sectors between two places on the half circle (0 to 1).
fn sectors(from_place: f32, to_place: f32) -> u32 {
    let first = u32(clamp(from_place, 0.0, 1.0) * 32.0);
    let count = u32(ceil(max(to_place - from_place, 0.0) * 32.0));
    if count == 0u || first >= 32u { return 0u; }
    let run = select((1u << count) - 1u, 0xffffffffu, count >= 32u);
    return run << first;
}

@compute @workgroup_size(8, 8, 1)
fn near_light(@builtin(global_invocation_id) id: vec3<u32>) {
    let half_size = vec2<u32>((room.internal + 1.0) * 0.5);
    if any(id.xy >= half_size) { return; }
    // A different one of the four pixels every frame.
    let turn = vec2(room.frame & 1u, ((room.frame >> 1u) ^ room.frame) & 1u);
    let pixel = vec2<i32>(min(id.xy * 2u + turn, vec2<u32>(room.internal) - 1u));
    let depth = textureLoad(depth_picture, pixel, 0);
    if depth <= 0.0 {
        textureStore(guide_out, id.xy, vec4(0.0));
        textureStore(near_out, id.xy, vec4(0.0, 0.0, 0.0, 1.0));
        return;
    }
    let world_normal = unpack_surface(textureLoad(gbuffer, pixel, 0)).normal;
    let normal = (view.view_from_world * vec4(world_normal, 0.0)).xyz;
    let position = position_at(pixel);
    let to_camera = normalize(-position);
    let faces = block_normal(gbuffer, depth_picture, id.xy, depth, room.internal);
    textureStore(guide_out, id.xy, vec4(-position.z, octahedral(faces), 1.0));

    let pixels_per_unit = 0.5 * room.internal.y * view.clip_from_view[1][1] / -position.z;
    let radius = min(RADIUS * pixels_per_unit, LARGEST_RADIUS * room.internal.y);
    let reach = radius / pixels_per_unit;
    var free = 0.0;
    var light = vec3(0.0);
    let start_angle = noise(id.xy, 0.0);
    let start_step = noise(id.xy, 47.0);
    for (var line = 0u; line < LINES; line++) {
        let angle = (f32(line) + start_angle) * PI / f32(LINES);
        let along = vec2(cos(angle), sin(angle));
        // The plane through the line and the camera; angles in it start at the camera direction.
        let side_axis = normalize(vec3(along, 0.0) - to_camera * dot(vec3(along, 0.0), to_camera));
        let plane = cross(side_axis, to_camera);
        let in_plane = normal - plane * dot(normal, plane);
        let lean = atan2(dot(in_plane, side_axis), dot(in_plane, to_camera));
        let weight = length(in_plane);
        var covered = 0u;
        for (var side = -1.0; side < 2.0; side += 2.0) {
            for (var i = 0u; i < STEPS; i++) {
                let t = (f32(i) + start_step) / f32(STEPS);
                let offset = along * vec2(1.0, -1.0) * side * (1.0 + t * t * radius);
                let there = vec2<i32>(floor(vec2<f32>(pixel) + 0.5 + offset));
                if any(there < vec2(0)) || any(there >= vec2<i32>(room.internal)) { break; }
                let to_there = position_at(there) - position;
                let gap = length(to_there);
                if gap > reach * 1.5 || gap < 1e-4 { continue; }
                let front = acos(clamp(dot(to_there / gap, to_camera), -1.0, 1.0));
                let behind = normalize(to_there - to_camera * THICKNESS);
                let back = acos(clamp(dot(behind, to_camera), -1.0, 1.0));
                // Places on the half circle around the normal, denser where light counts more.
                let a = 0.5 + 0.5 * sin(clamp(side * front - lean, -0.5 * PI, 0.5 * PI));
                let b = 0.5 + 0.5 * sin(clamp(side * back - lean, -0.5 * PI, 0.5 * PI));
                // Fades out at the end of the reach instead of stopping.
                if t > 0.7 && noise(vec2<u32>(there), f32(i)) < (t - 0.7) / 0.3 { continue; }
                let new_sectors = sectors(min(a, b), max(a, b)) & ~covered;
                if new_sectors == 0u { continue; }
                covered |= new_sectors;
                if room.history > 0.0 {
                    let facing = unpack_surface(textureLoad(gbuffer, there, 0)).normal;
                    let towards = (view.world_from_view * vec4(to_there / gap, 0.0)).xyz;
                    if dot(facing, towards) < 0.0 {
                        let before = (vec2<f32>(there) + 0.5) / room.internal - textureLoad(motion, there, 0).xy;
                        let place = before * room.previous_internal / vec2<f32>(textureDimensions(previous_picture));
                        let seen = min(textureSampleLevel(previous_picture, smooth_sampler, place, 0.0).rgb, vec3(6.0));
                        light += seen * weight * f32(countOneBits(new_sectors)) / 32.0;
                    }
                }
            }
        }
        free += weight * (1.0 - f32(countOneBits(covered)) / 32.0) + (1.0 - weight);
    }
    let result = vec4(light / view.exposure, free) / f32(LINES);
    textureStore(near_out, id.xy, result);
}
