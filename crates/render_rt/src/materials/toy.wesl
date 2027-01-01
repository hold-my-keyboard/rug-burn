//! Deferred pass of every surface: one pipeline per family, all of them ending in the same G-buffer.

import bevy_pbr::prepass::io::{Vertex, decompress_vertex};
import bevy_pbr::prepass::bindings::previous_view_uniforms;
import bevy_pbr::render::mesh_bindings::mesh;
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

import package::materials::bindings::{Toy, WORLD_SPACE, sharpen, slot_of, toy_at};
import package::materials::gbuffer::{Pixel, pack};
import package::materials::noise::random_of;
import package::materials::spot::{Spot, to_local};
@if(SOLID) import package::materials::solid::solid;
@if(PAINT) import package::materials::paint::painted;
@if(GLOW) import package::materials::glow::glowing;
@if(MARBLE) import package::materials::clear::marble;
@if(LIQUID) import package::materials::clear::liquid;
@if(SKY) import package::materials::clear::garden;
@if(PILE) import package::materials::pile::fur;

/// Bevy's default lighting pass.
const LIGHTING_PASS: u32 = 1u;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) world_tangent: vec4<f32>,
    @location(3) world_position: vec3<f32>,
    @location(4) previous_position: vec3<f32>,
    @location(5) local_position: vec3<f32>,
    @location(6) @interpolate(flat) instance: u32,
    @location(7) @interpolate(flat) centre: vec3<f32>,
    @location(8) @interpolate(flat) half_size: vec3<f32>,
}

@vertex
fn vertex(raw: Vertex) -> Varying {
    var out: Varying;
    let v = decompress_vertex(raw, raw.instance_index);
    let instance = raw.instance_index;
    let world_from_local = mesh_functions::get_world_from_local(instance);
    let before = mesh_functions::get_previous_world_from_local(instance);
    let metadata = mesh_functions::get_metadata(instance);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, instance);
    out.world_position = (world_from_local * vec4(v.position, 1.0)).xyz;
    out.previous_position = (before * vec4(v.position, 1.0)).xyz;
@if(PILE) {
    let lift = out.world_normal * toy_at(slot_of(instance)).optics.z;
    out.world_position += lift;
    out.previous_position += lift;
}
    out.position = position_world_to_clip(out.world_position);
    out.local_position = v.position;
    out.instance = instance;
    out.centre = metadata.aabb_center;
    out.half_size = metadata.aabb_half_extents;
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, v.tangent, instance);
@else
    out.world_tangent = vec4(1.0, 0.0, 0.0, 1.0);
    return out;
}

struct Targets {
    @if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
    @if(MOTION_VECTOR_PREPASS)
    @location(1) motion: vec2<f32>,
    @if(DEFERRED_PREPASS)
    @location(2) deferred: vec4<u32>,
    @if(DEFERRED_PREPASS)
    @location(3) lighting_pass: u32,
    @if(PILE)
    @builtin(frag_depth) depth: f32,
}

fn spot_of(in: Varying, front: bool, toy: Toy) -> Spot {
    var s: Spot;
    s.slot = slot_of(in.instance);
    s.tag = mesh[in.instance].tag;
    s.dice = random_of(s.tag & 127u);
    s.world = in.world_position;
    s.local = in.local_position;
    s.centre = in.centre;
    s.half_size = in.half_size;
    s.inside = (in.local_position - in.centre) / max(in.half_size, vec3(1e-4));
    s.to_eye = normalize(view.world_position - in.world_position);
    let across = dpdx(in.world_position);
    let upward = dpdy(in.world_position);
    var normal = normalize(in.world_normal);
    // One sees both sides of thin things.
    if !front {
        normal = -normal;
    }
    s.normal = normal;
    s.normal_local = to_local(in.instance, normal);
    let bend_x = dot(dpdx(normal), across) / max(dot(across, across), 1e-9);
    let bend_y = dot(dpdy(normal), upward) / max(dot(upward, upward), 1e-9);
    s.bend = bend_x + bend_y;
    let tangent = in.world_tangent.xyz - normal * dot(in.world_tangent.xyz, normal);
    s.tangent = tangent / max(length(tangent), 1e-5);
    s.bitangent = cross(normal, s.tangent) * select(-1.0, 1.0, in.world_tangent.w >= 0.0);
    s.uv = in.uv * toy.tint.w;
    s.uv_dx = dpdx(s.uv);
    s.uv_dy = dpdy(s.uv);
    // The short side of the pixel's footprint: at grazing angles detail across the view stays.
    s.pixel = max(min(length(across), length(upward)), 1e-4) * sharpen();
    s.pixel_long = max(max(length(across), length(upward)), 1e-4) * sharpen();
    if (toy.ids.z & WORLD_SPACE) != 0u {
        s.field = in.world_position;
        s.dice.x = 0.5;
    } else {
        s.field = in.local_position;
    }
    return s;
}

/// Roughness of a surface whose normal turns within the pixel, by so much squared. The highlight on a
/// bolt or a sharp edge is thinner than a pixel and would jump from one to the next with every movement
/// of the camera. Kaplanyan and Tokuyoshi 2019, "Stable geometric specular antialiasing with
/// projected-space NDF filtering".
fn calmed(roughness: f32, turned: f32) -> f32 {
    let r2 = roughness * roughness;
    return sqrt(sqrt(r2 * r2 + min(0.35 * turned, 0.15)));
}

fn on_screen(clip_from_world: mat4x4<f32>, p: vec3<f32>) -> vec2<f32> {
    let clip = clip_from_world * vec4(p, 1.0);
    return clip.xy / clip.w;
}

/// Pile writes its own depth. The card has to be told that it only ever goes deeper, or it would work out
/// all of the rug that lies under toys, cars and tracks. Metal has no words for that here.
@if(PILE && EARLY_DEPTH) @early_depth_test(less_equal) @fragment
fn fragment(in: Varying, @builtin(front_facing) front: bool) -> Targets {
    return drawn(in, front);
}

@else @fragment
fn fragment(in: Varying, @builtin(front_facing) front: bool) -> Targets {
    return drawn(in, front);
}

fn drawn(in: Varying, front: bool) -> Targets {
    var out: Targets;
    let toy = toy_at(slot_of(in.instance));
    let s = spot_of(in, front, toy);
    var world = in.world_position;
    var p: Pixel;
@if(SOLID)
    p = solid(s, in.instance, toy);
@if(PAINT)
    p = painted(s, in.instance, toy);
@if(GLOW)
    p = glowing(s, in.instance, toy);
@if(MARBLE)
    p = marble(s, in.instance, toy);
@if(LIQUID)
    p = liquid(s, in.instance, toy);
@if(SKY)
    p = garden(s, toy);
@if(PILE) {
    let f = fur(s, toy, in.position.xy);
    p = f.pixel;
    world = f.world;
    let clip = position_world_to_clip(world);
    out.depth = clip.z / clip.w;
}
    let turn_x = dpdx(p.normal);
    let turn_y = dpdy(p.normal);
    let turned = dot(turn_x, turn_x) + dot(turn_y, turn_y);
    p.roughness = calmed(p.roughness, turned);
    p.gloss = calmed(p.gloss, turned);
    // Bumps must not turn a surface away from the camera: reflections would go into it.
    let lean = dot(p.normal, s.to_eye);
    if lean < 0.02 {
        p.normal = normalize(p.normal + s.to_eye * (0.02 - lean));
    }

@if(NORMAL_PREPASS)
    out.normal = vec4(p.normal * 0.5 + 0.5, 1.0);
@if(MOTION_VECTOR_PREPASS) {
    let previous = in.previous_position + (world - in.world_position);
    out.motion = (on_screen(view.unjittered_clip_from_world, world)
        - on_screen(previous_view_uniforms.unjittered_clip_from_world, previous)) * vec2(0.5, -0.5);
}
@if(DEFERRED_PREPASS) {
    out.deferred = pack(p);
    out.lighting_pass = LIGHTING_PASS;
}
    return out;
}
