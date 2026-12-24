// Lights the G-buffer without a full ray tracer: sun and lamps with shadow maps (raster mode) or
// traced shadows (hybrid mode), the baked light of the room, and reflections.
//
// Everything is in nits until the last line, which multiplies by the exposure like the ray traced
// mode does. Runs at internal resolution.

import bevy_pbr::{
    render::{
        clustered_forward::{get_clusterable_object_id, unpack_clusterable_object_index_ranges, view_fragment_cluster_index},
        mesh_view_bindings::{
            blue_noise_texture, clustered_lights, deferred_prepass_texture, depth_prepass_texture, lights,
            motion_vector_prepass_texture, view,
        },
        mesh_view_types::{
            DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
        },
    },
};
import room_solari::realtime::surface::{CLASS_COATED, reconstruct_world_position, unpack_surface};
import package::raster::{
    lamp_shadow::{lamp_shadow, spot_forward},
    past::octahedral_normal,
    room::{brightness, room, room_ambient, room_reflection, smooth_sampler, through_window},
    screen::{flat_normal_at, march},
    shading::{
        add_light, CLASS_GLASS, colored_occlusion, DARK_PANE, Light, rough_ray, shade_setup, Shaded, specular_occlusion,
    },
    sun_shadow::sun_shadow,
};

/// The lit picture of the last frame, internal resolution in the top left part.
@group(2) @binding(5) var previous_picture: texture_2d<f32>;
/// Everything from here on is at half resolution, one value for a block of four pixels, see `half.wesl`.
/// Distance, and the normal as an octahedron.
@group(2) @binding(6) var guide: texture_2d<f32>;
/// Light and shade from things near by: light in rgb, share of the room that is still seen in a.
@group(2) @binding(7) var near_light: texture_2d<f32>;
@if(TRACED_SHADOWS) {
/// Traced reflections, a is how much they are to be trusted.
@group(2) @binding(8) var traced_reflections: texture_2d<f32>;
/// Visible share of the sun, and of all lamps together.
@group(2) @binding(9) var traced_shadows: texture_2d<f32>;
}

/// Surfaces rougher than this reflect only the room, not what is on the screen.
const ROUGHEST_ON_SCREEN = 0.5;
/// Longest reflection on the screen in units, and how thick things are taken to be.
const REFLECTION_LENGTH = 90.0;
const REFLECTION_THICKNESS = 1.2;
/// Brightest light the last picture gives back, relative to white.
const BRIGHTEST_ON_SCREEN = 12.0;
/// Between these two, relative to white, a reflected light is more and more taken for a thin glowing
/// line, and this many pixels around it are asked: more than the lines of a shield are wide.
const GLARE_FROM = 0.5;
const GLARE_FULL = 2.0;
const LOOK_AROUND = 3.0;
/// Small shadows on the screen: length and thickness in units, and the distance at which a pixel
/// gets too large for them.
const CONTACT_LENGTH = 1.6;
const CONTACT_THICKNESS = 0.35;
const CONTACT_NEAR = 45.0;
const CONTACT_FAR = 90.0;

struct Vertex {
    @builtin(position) position: vec4<f32>,
}

/// One triangle over the picture, at the depth that marks deferred pixels.
@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Vertex {
    let uv = vec2<f32>(f32(index >> 1u), f32(index & 1u)) * 2.0;
    return Vertex(vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 1.0 / 255.0, 1.0));
}

/// What a pixel takes from the blocks around it, in the order of the textures.
struct Raised {
    near: vec4<f32>,
    mirrored: vec4<f32>,
    visible: vec2<f32>,
}

/// Brings light from half resolution to a pixel, out of those blocks around it that lie on its own surface.
///
/// In the first frames the filter may still be compiling. Blocks that had no ray of their own then say so with
/// an a of -1, which must not get into the picture.
fn raise(pixel: vec2<i32>, depth: f32, normal: vec3<f32>) -> Raised {
    let far = view.clip_from_view[3][2] / depth;
    // The stand-in for a mode without such light has a single pixel.
    let last = min(vec2<i32>((room.internal + 1.0) * 0.5), vec2<i32>(textureDimensions(guide))) - 1;
    let place = (vec2<f32>(pixel) + 0.5) * 0.5 - 0.5;
    let base = floor(place);
    let part = place - base;
    var sum = Raised(vec4(0.0), vec4(0.0), vec2(1.0));
    @if(TRACED_SHADOWS) sum.visible = vec2(0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2(i & 1, i >> 1u);
        let there = clamp(vec2<i32>(base) + corner, vec2(0), last);
        let g = textureLoad(guide, there, 0);
        let blend = mix(1.0 - part, part, vec2<f32>(corner));
        let facing = saturate(dot(octahedral_normal(g.yz), normal));
        let deeper = abs(g.x - far) / (far * 0.015 + 0.03);
        let same = pow(facing, 8.0) * exp(-deeper * deeper) + 1e-4;
        let weight = (blend.x * blend.y + 0.01) * select(same, 1e-6, g.x <= 0.0);
        sum.near += max(textureLoad(near_light, there, 0), vec4(0.0)) * weight;
        @if(TRACED_SHADOWS) sum.mirrored += max(textureLoad(traced_reflections, there, 0), vec4(0.0)) * weight;
        @if(TRACED_SHADOWS) sum.visible += textureLoad(traced_shadows, there, 0).rg * weight;
        total += weight;
    }
    sum.near /= total;
    @if(TRACED_SHADOWS) sum.mirrored /= total;
    @if(TRACED_SHADOWS) sum.visible /= total;
    return sum;
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let depth = textureLoad(depth_prepass_texture, pixel, 0);
    if depth <= 0.0 { discard; }
    let gbuffer = textureLoad(deferred_prepass_texture, pixel, 0);
    let surface = unpack_surface(gbuffer);
    // Unlit materials keep their colour where others keep their glow.
    if ((gbuffer.a >> 24u) & 1u) != 0u { return vec4(surface.emissive, 1.0); }

    let position = reconstruct_world_position(vec2<u32>(pixel), depth, view.main_pass_viewport.zw, view.world_from_clip);
    let to_camera = normalize(view.world_position - position);
    var s = shade_setup(surface, position, to_camera, flat_normal_at(pixel, position, surface.normal));
    let view_z = dot(vec4(
        view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z,
    ), vec4(position, 1.0));
    let noise = noise_at(pixel);
    let raised = raise(pixel, depth, surface.normal);

    var direct = Light(vec3(0.0), vec3(0.0));
    add_sun(&s, &direct, view_z, noise, raised.visible.x);
    add_lamps(&s, &direct, in.position.xy, view_z, noise, raised.visible.y);

    // Light from the room, less in corners, plus what bounces off things next to the pixel.
    let near = raised.near;
    var around = vec3(room.ambient);
    if room.ready > 0.0 {
        around = room_ambient(position, s.normal, s.flat_normal);
        if s.see_through > 0.0 {
            around += room_ambient(position, -s.normal, -s.flat_normal) * s.see_through;
        }
    }
    var diffuse = direct.diffuse + (around * colored_occlusion(near.a, surface.base_color) + near.rgb) * (1.0 - s.coat_reflected);

    var specular = direct.specular;
    let base_mirrored = rough_mirror(&s, surface.perceptual_roughness);
    let base_occlusion = specular_occlusion(s.n_dot_v, near.a, s.alpha);
    if surface.kind == CLASS_COATED {
        // The coat mirrors sharply, the flakes below it only blur the room.
        let sharp = reflect(-to_camera, s.normal);
        specular += reflected_light(&s, sharp, s.coat_roughness, raised.mirrored, noise) * s.coat_reflected
            * specular_occlusion(s.n_dot_v, near.a, s.coat_roughness * s.coat_roughness);
        specular += room_reflection(position, s.flat_normal, base_mirrored, surface.perceptual_roughness)
            * s.reflected * (1.0 - s.coat_reflected) * base_occlusion;
    } else {
        specular += reflected_light(&s, base_mirrored, surface.perceptual_roughness, raised.mirrored, noise)
            * s.reflected * base_occlusion;
    }

    @if(TRACED_SHADOWS) {
        // The rays bring both pictures of a pane, already weighted: what it mirrors and what is behind it.
        if surface.kind == CLASS_GLASS {
            let seen = raised.mirrored;
            let blurred = room_reflection(position, s.flat_normal, base_mirrored, surface.perceptual_roughness);
            specular = direct.specular + seen.rgb + blurred * s.reflected * base_occlusion * (1.0 - seen.a);
        }
    } @else {
        // Without rays glass is a dark pane.
        s.diffuse_color += s.passes * DARK_PANE;
    }

    let light = diffuse * s.diffuse_color + specular + surface.emissive;
    return vec4(light * view.exposure, 1.0);
}

/// Two even random numbers that look like fine grain on the picture and differ from frame to
/// frame, so the upscaler averages them out quickly.
fn noise_at(pixel: vec2<i32>) -> vec2<f32> {
    let size = vec2<i32>(textureDimensions(blue_noise_texture));
    let layers = textureNumLayers(blue_noise_texture);
    return textureLoad(blue_noise_texture, pixel % size, i32(room.frame % layers), 0).xy;
}

/// Rough surfaces mirror closer to their normal than smooth ones.
fn rough_mirror(s: ptr<function, Shaded>, perceptual_roughness: f32) -> vec3<f32> {
    let mirrored = reflect(-(*s).view, (*s).normal);
    let alpha = perceptual_roughness * perceptual_roughness;
    return normalize(mix(mirrored, (*s).normal, alpha * alpha));
}

/// `traced`: the share of the sun that rays found visible.
fn add_sun(s: ptr<function, Shaded>, sum: ptr<function, Light>, view_z: f32, noise: vec2<f32>, traced: f32) {
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let light = &lights.directional_lights[i];
        let to_sun = (*light).direction_to_light.xyz;
        var facing = dot((*s).normal, to_sun);
        var flat_normal = (*s).flat_normal;
        if facing <= 0.0 {
            if (*s).see_through <= 0.0 && facing < -0.25 { continue; }
            // Light from behind: ask for the shadow on the lit side.
            flat_normal = -flat_normal;
        }
        var visible = traced;
        @if(!TRACED_SHADOWS) {
            if !through_window((*s).position, to_sun) { continue; }
            if ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                visible = sun_shadow(i, (*s).position, flat_normal, view_z, noise);
            }
            if visible > 0.0 && facing > 0.0 { visible *= contact_shadow(s, to_sun, view_z, noise.x); }
        }
        if visible > 0.0 { add_light(s, sum, to_sun, (*light).color.rgb * visible, 0.0046); }
    }
}

/// `traced`: the share of all lamps together that rays found visible.
fn add_lamps(s: ptr<function, Shaded>, sum: ptr<function, Light>, place: vec2<f32>, view_z: f32, noise: vec2<f32>, traced: f32) {
    if traced <= 0.0 { return; }
    let ranges = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(place, view_z, false));
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_rect_light_index_offset; i++) {
        let id = get_clusterable_object_id(i);
        let light = &clustered_lights.data[id];
        let is_spot = i >= ranges.first_spot_light_index_offset;
        let to_lamp = (*light).position_radius.xyz - (*s).position;
        let distance_squared = max(dot(to_lamp, to_lamp), 0.0001);
        let far = sqrt(distance_squared);
        let direction = to_lamp / far;
        // The same falloff as Bevy, so see-through things match.
        let part = distance_squared * (*light).color_inverse_square_range.w;
        let window = saturate(1.0 - part * part);
        var strength = window * window / distance_squared;
        if is_spot {
            let cone = saturate(dot(spot_forward(id), -direction) * (*light).light_custom_data.z + (*light).light_custom_data.w);
            strength *= cone * cone;
        }
        if strength <= 0.0 { continue; }
        let facing = dot((*s).normal, direction);
        if facing <= 0.0 && (*s).see_through <= 0.0 && facing < -0.25 { continue; }

        var visible = traced;
        @if(!TRACED_SHADOWS) {
            if ((*light).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                let flat_normal = select((*s).flat_normal, -(*s).flat_normal, facing <= 0.0);
                visible = lamp_shadow(id, is_spot, (*s).position, flat_normal, noise);
                if visible > 0.0 && facing > 0.0 { visible *= contact_shadow(s, direction, view_z, noise.x); }
            }
        }
        if visible > 0.0 {
            add_light(s, sum, direction, (*light).color_inverse_square_range.rgb * strength * visible,
                (*light).position_radius.w / far);
        }
    }
}

/// Shadows too small for a shadow map: under a tyre, behind a mirror.
fn contact_shadow(s: ptr<function, Shaded>, to_light: vec3<f32>, view_z: f32, noise: f32) -> f32 {
    let strength = room.contact_shadows * (1.0 - smoothstep(CONTACT_NEAR, CONTACT_FAR, -view_z));
    if strength <= 0.0 { return 1.0; }
    let start = (*s).position + (*s).flat_normal * 0.02 + to_light * 0.02;
    let hit = march(start, start + to_light * CONTACT_LENGTH, 8u, noise, CONTACT_THICKNESS, false);
    return select(1.0, 1.0 - strength, hit.hit);
}

/// What a surface reflects: traced rays if there are any, then the screen, then the baked room.
fn reflected_light(s: ptr<function, Shaded>, ray: vec3<f32>, perceptual_roughness: f32, traced: vec4<f32>, noise: vec2<f32>) -> vec3<f32> {
    let from_room = room_reflection((*s).position, (*s).flat_normal, ray, perceptual_roughness);
    @if(TRACED_SHADOWS) {
        return mix(from_room, traced.rgb, traced.a);
    } @else {
        if room.reflections_on_screen == 0u || room.history == 0.0 || perceptual_roughness > ROUGHEST_ON_SCREEN {
            return from_room;
        }
        let towards = rough_ray((*s).normal, (*s).view, perceptual_roughness, noise);
        // The screen only shows the sides of things that face the camera, so a ray that comes back
        // finds nothing that belongs there. Nor does one that starts into the surface.
        let trust = (1.0 - smoothstep(0.6 * ROUGHEST_ON_SCREEN, ROUGHEST_ON_SCREEN, perceptual_roughness))
            * smoothstep(-0.25, 0.1, dot(towards, -(*s).view));
        if trust <= 0.0 || dot(towards, (*s).flat_normal) <= 0.0 { return from_room; }
        let start = (*s).position + (*s).flat_normal * 0.03;
        let hit = march(start, start + towards * REFLECTION_LENGTH, 26u, noise.x, REFLECTION_THICKNESS, true);
        if !hit.hit { return from_room; }
        let there = vec2<i32>(hit.uv * room.internal);
        if dot(unpack_surface(textureLoad(deferred_prepass_texture, there, 0)).normal, towards) > 0.1 { return from_room; }
        let before = hit.uv - textureLoad(motion_vector_prepass_texture, there, 0).xy;
        let edge = min(min(before.x, before.y), min(1.0 - before.x, 1.0 - before.y));
        if edge <= 0.0 { return from_room; }
        return mix(from_room, last_picture(before * room.previous_internal), trust * smoothstep(0.0, 0.08, edge));
    }
}

/// What the last picture showed at a pixel, in nits. Only some of the rays find a thin line that
/// shines a lot brighter than everything around it, like those of a shield, and each that does would
/// leave a white speck on paint and floor. So something bright is looked at together with what is
/// around it, and the brighter one of the five looks is, the less it counts. Large bright things, a
/// window or a lamp shade, fill all five and stay as they are.
fn last_picture(pixel: vec2<f32>) -> vec3<f32> {
    // Back to nits; the picture is stored with the exposure in it.
    let nits = 1.0 / view.exposure;
    let middle = one_look(pixel);
    let light = middle.rgb / middle.a;
    let glare = smoothstep(GLARE_FROM, GLARE_FULL, brightness(light));
    if glare <= 0.0 { return light * nits; }
    var sum = middle;
    sum += one_look(pixel + vec2(LOOK_AROUND, 0.0));
    sum += one_look(pixel - vec2(LOOK_AROUND, 0.0));
    sum += one_look(pixel + vec2(0.0, LOOK_AROUND));
    sum += one_look(pixel - vec2(0.0, LOOK_AROUND));
    return mix(light, sum.rgb / sum.a, glare) * nits;
}

/// Colour times weight, and the weight.
fn one_look(pixel: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(previous_picture));
    let place = clamp(pixel, vec2(0.5), room.previous_internal - 0.5) / size;
    let light = min(textureSampleLevel(previous_picture, smooth_sampler, place, 0.0).rgb, vec3(BRIGHTEST_ON_SCREEN));
    return vec4(light, 1.0) / (1.0 + brightness(light));
}
