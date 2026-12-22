//! Smoke, fire and flakes: see-through sprites lit by the room. Drawn at the internal resolution,
//! far to near, with premultiplied alpha.
//!
//! A cloud is a film of a simulated one (`tools/blender/vfx/flipbooks.py`) that was photographed under
//! light from six sides. Light from any direction is a mix of those six.

import bevy_render::maths::PI;
import bevy_render::view::View;
import package::lens::shaders::base::ExposureState;
import package::particles::flakes::{flake_shape, flake_shape_at, flake_axes};
import package::particles::types::{
    Particle, Frame, Lamp, age_of, fly, time_of_landing, swirl_field, chance, hot_color, steadied,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> frame: Frame;
@group(0) @binding(2) var<storage, read> particles: array<Particle>;
@group(0) @binding(3) var<storage, read> order: array<u32>;
@group(0) @binding(4) var scene_depth: texture_depth_2d;
/// Layers: smoke, blast, flame. Lit from right, top, back; coverage. Square roots of the values.
@group(0) @binding(5) var film_a: texture_2d_array<f32>;
/// Lit from left, bottom, front; fire.
@group(0) @binding(6) var film_b: texture_2d_array<f32>;
@group(0) @binding(7) var film_sampler: sampler;
@group(0) @binding(8) var<storage, read> opening: ExposureState;

const SMOKE: u32 = 0u;
const FLAME: u32 = 2u;
const FIRST_FLAKE: u32 = 8u;
const FIBRE: u32 = 8u;
const FEATHER: u32 = 9u;
const GLASS: u32 = 13u;
const MOTE: u32 = 14u;
/// The film has 8 by 8 frames.
const GRID: f32 = 8.0;
const FRAMES: f32 = 64.0;
/// Frames of the flame per second: it runs in a loop.
const FLAME_RATE: f32 = 42.0;
/// Clouds nearer to the lens than the first distance are gone, from the second on they are all there.
/// The own car is 9 to 17 units away: smoke between it and the lens must not hide it.
const CLOUDS_CLEAR: vec2<f32> = vec2<f32>(3.0, 16.0);
/// The same for flakes, and for fire and motes, which would shine in front of everything.
const FLAKES_CLEAR: vec2<f32> = vec2<f32>(2.0, 11.0);
const LIGHTS_CLEAR: vec2<f32> = vec2<f32>(7.0, 18.0);
/// Lamps light smoke up to about this many lux, however close they are: a blast is a bright spot in
/// the smoke around it, and not a white wall. Goes along with the lens like fire does.
const ENOUGH_LUX: f32 = 5000.0;
/// How quickly fire gives way when it fills more of the picture: a ball of fire with a radius of a third
/// of its distance keeps half of its light.
const CROWDING: f32 = 9.0;

struct SoftVertex {
    @builtin(position) clip: vec4<f32>,
    /// -1 to 1 across the sprite.
    @location(0) at: vec2<f32>,
    /// Linear distance from the camera plane.
    @location(1) depth: f32,
    /// Light from the right, left, top, bottom, back and front of the sprite. In `w`: opacity, fire,
    /// position in the film, distance over which the sprite melts into solid things.
    @location(2) @interpolate(flat) right: vec4<f32>,
    @location(3) @interpolate(flat) left: vec4<f32>,
    @location(4) @interpolate(flat) top: vec4<f32>,
    @location(5) @interpolate(flat) bottom: vec4<f32>,
    @location(6) @interpolate(flat) back: vec3<f32>,
    @location(7) @interpolate(flat) front: vec3<f32>,
    @location(8) @interpolate(flat) kind: u32,
    @location(9) @interpolate(flat) seed: u32,
    /// Thin smoke has soft edges: 0 is a dense cloud, 1 a breath of nothing.
    @location(10) @interpolate(flat) thin: f32,
}

fn nowhere() -> SoftVertex {
    var out: SoftVertex;
    out.clip = vec4(0.0, 0.0, -1.0, 1.0);
    return out;
}

/// Illuminance times direction, from one lamp, in lux at `point`.
fn lamp_light(lamp: Lamp, point: vec3<f32>, thickness: f32) -> vec4<f32> {
    let to_lamp = lamp.position - point;
    // Smoke that contains the lamp is lit from inside: the light spreads over its own size.
    let distance2 = max(dot(to_lamp, to_lamp), 0.25 * thickness * thickness + lamp.radius * lamp.radius);
    let direction = to_lamp / sqrt(max(dot(to_lamp, to_lamp), 1e-4));
    var strength = 1.0 / distance2;
    if lamp.outer > -1.0 {
        let c = dot(-direction, lamp.direction);
        strength *= smoothstep(lamp.outer, max(lamp.inner, lamp.outer + 0.001), c);
    }
    return vec4(direction, strength);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> SoftVertex {
    let slot = order[instance];
    let p = particles[slot];
    let age = age_of(p, frame.now);
    if age < 0.0 || age >= p.life {
        return nowhere();
    }
    let share = clamp(age / p.life, 0.0, 1.0);
    let corner = vec2(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let is_flake = p.kind >= FIRST_FLAKE;

    // Where it is.
    var flight = fly(p.position, p.velocity, p.lift, p.drag, age);
    var resting = 0.0;
    var still_age = age;
    if is_flake && flight.position.y < p.ground {
        still_age = time_of_landing(p.position, p.velocity, p.lift, p.drag, age, p.ground);
        flight = fly(p.position, p.velocity, p.lift, p.drag, still_age);
        flight.position.y = p.ground + 0.03;
        resting = smoothstep(0.0, 0.12, age - still_age);
    }
    var position = flight.position;
    // Air takes smoke along: nothing at first, more and more later.
    let carried = p.params.x * share * (2.0 - share) * (1.0 - resting * 0.999);
    if p.params.x > 0.0 {
        let place = p.position * 0.5 + position * 0.5;
        position += swirl_field(place, f32(p.seed & 255u) * 0.003 + frame.now * 0.35) * carried;
        position.y = max(position.y, p.ground + 0.03);
    }

    // How big it is: clouds shoot out and then hardly grow any more.
    let growth = 1.0 - pow(1.0 - share, 2.6);
    let size = mix(p.size.x, p.size.y, growth);
    let to_eye = view.world_position - position;
    let eye_distance = max(length(to_eye), 0.01);

    // How it is turned: x and y span the sprite, z looks out of it.
    var x = view.world_from_view[0].xyz;
    var y = view.world_from_view[1].xyz;
    var z = view.world_from_view[2].xyz;
    var half_size = vec2(size);
    if is_flake && p.kind != MOTE {
        let axes = flake_axes(p.kind, p.seed, still_age, p.params.y, resting);
        x = axes[0];
        y = axes[1];
        z = axes[2];
        half_size = size * flake_shape(p.kind, p.seed);
        if dot(z, to_eye) < 0.0 {
            z = -z;
        }
    } else if p.kind == FLAME {
        // Stands on its base and leans where it is told to or the way it moves.
        let away = to_eye / eye_distance;
        var up = normalize(select(flight.velocity, p.axis, any(p.axis != vec3(0.0))) + vec3(0.0, 1e-3, 0.0));
        x = cross(up, away);
        x = x / max(length(x), 1e-3);
        y = normalize(cross(away, x));
        z = away;
        half_size = vec2(size, 2.0 * size * mix(0.45, 1.0, length(up - away * dot(up, away))));
        position += y * half_size.y * 0.86;
        if (p.seed & 1u) == 1u {
            x = -x;
        }
    } else {
        let turn = chance(p.seed, 1u) * 2.0 * PI + p.params.y * (age * (1.0 - 0.4 * share));
        let c = cos(turn);
        let s = sin(turn);
        let old_x = x;
        x = old_x * c + y * s;
        y = y * c - old_x * s;
        // Mirrored half of the time: twice as many clouds from one film.
        if (p.seed & 1u) == 1u {
            x = -x;
        }
    }

    let world = position + x * corner.x * half_size.x + y * corner.y * half_size.y;

    // Light, from six sides.
    let sun_share = f32(p.light & 0xffffu) / 65535.0;
    let room_share = f32(p.light >> 16u) / 65535.0;
    let above = frame.above * room_share;
    let below = frame.below * room_share;
    let sides = array(x, -x, y, -y, -z, z);
    var light: array<vec3<f32>, 6>;
    for (var i = 0; i < 6; i++) {
        let n = sides[i];
        light[i] = mix(below, above, n.y * 0.5 + 0.5);
        let toward_sun = max(dot(n, frame.sun_direction), 0.0);
        if is_flake {
            light[i] += frame.sun * sun_share * toward_sun;
        } else {
            light[i] += frame.sun * sun_share * toward_sun * toward_sun;
        }
    }
    var lamps: array<vec3<f32>, 6>;
    var brightest = 0.0;
    for (var l = 0u; l < frame.lamp_count; l++) {
        let lamp = frame.lamps[l];
        let beam = lamp_light(lamp, position, size);
        if beam.w * dot(lamp.color, vec3(1.0)) < 2.0 {
            continue;
        }
        for (var i = 0; i < 6; i++) {
            let c = max(dot(sides[i], beam.xyz), 0.0);
            lamps[i] += lamp.color * beam.w * select(c * c, c, is_flake);
            brightest = max(brightest, max(lamps[i].r, max(lamps[i].g, lamps[i].b)));
        }
    }
    let fire_like = steadied(opening);
    let levelled = 1.0 / (1.0 + brightest / (ENOUGH_LUX * fire_like));
    for (var i = 0; i < 6; i++) {
        light[i] += lamps[i] * levelled;
    }

    // Lux to nits for a white diffuse thing, and to the exposure of the picture.
    let to_light = p.color.rgb / PI * view.exposure;
    // Too close to the lens it would hide the game: the camera follows in the dust and in the
    // flames of its own car.
    var fade_in = select(CLOUDS_CLEAR, FLAKES_CLEAR, is_flake);
    var gap = eye_distance - size * 0.5;
    if p.kind == MOTE || p.kind == FLAME {
        fade_in = LIGHTS_CLEAR;
        gap = eye_distance;
    }
    var opacity = p.color.a * smoothstep(fade_in.x, fade_in.y, gap);
    // Thin smoke is already torn by the air: it starts in the middle of the film, and dissolves while a
    // dense cloud would still stand.
    let thin = select(0.0, saturate(1.0 - p.color.a * 1.7), p.kind == SMOKE);
    if is_flake {
        opacity *= smoothstep(1.0, 0.85, share);
        // What floats was there all along, so it must not pop up.
        opacity *= select(1.0, smoothstep(0.0, 0.15, share), p.lift > -1.0);
    } else if p.kind == FLAME {
        opacity *= smoothstep(0.0, 0.12, share) * smoothstep(1.0, 0.6, share);
    } else {
        opacity *= smoothstep(0.0, 0.04, share) * pow(1.0 - share, mix(0.8, 1.7, thin)) * mix(1.0, 1.4, share);
    }

    var out: SoftVertex;
    out.clip = view.clip_from_world * vec4(world, 1.0);
    out.at = corner;
    out.depth = out.clip.w;
    out.right = vec4(light[0] * to_light, opacity);
    let filled = size / eye_distance;
    let fire = p.params.z / (1.0 + CROWDING * filled * filled);
    out.left = vec4(light[1] * to_light, fire * view.exposure * fire_like);
    out.thin = thin;
    let first = thin * 0.62;
    var film = (first + (1.0 - first) * share) * (FRAMES - 1.0);
    if p.kind == FLAME {
        film = (chance(p.seed, 4u) * FRAMES + age * FLAME_RATE) % FRAMES;
    }
    out.top = vec4(light[2] * to_light, film);
    out.bottom = vec4(light[3] * to_light, max(size * 0.6, 0.05));
    out.back = light[4] * to_light;
    out.front = light[5] * to_light;
    out.kind = p.kind;
    out.seed = p.seed;
    return out;
}

/// Two neighbouring frames of the film, mixed.
struct Exposed {
    a: vec4<f32>,
    b: vec4<f32>,
}

fn film_frame(at: vec2<f32>, index: f32, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> Exposed {
    let i = index % FRAMES;
    let cell = vec2(i % GRID, floor(i / GRID));
    // Stay half a pixel of a middle mip level inside the cell.
    let inside = clamp(at, vec2(0.01), vec2(0.99));
    let uv = (cell + inside) / GRID;
    var out: Exposed;
    out.a = textureSampleGrad(film_a, film_sampler, uv, layer, dx, dy);
    out.b = textureSampleGrad(film_b, film_sampler, uv, layer, dx, dy);
    out.a *= out.a;
    out.b *= out.b;
    return out;
}

/// Colour and brightness of a flame from what the film stored: thin edges are deep orange, the middle
/// is yellow-white.
fn fire_light(heat: f32) -> vec3<f32> {
    let h = saturate(heat);
    return hot_color(mix(1.0, 3.1, pow(h, 0.65))) * (h * 0.35 + h * h * h * 1.65);
}

/// Nits of the brightest part of a flame with heat 1.
const FIRE_NITS: f32 = 4200.0;

@fragment
fn fragment(in: SoftVertex) -> @location(0) vec4<f32> {
    // Melt into whatever solid thing is behind, instead of being cut off by it.
    let solid_depth = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0);
    var melt = 1.0;
    if solid_depth > 0.0 {
        let solid = view.clip_from_view[3][2] / solid_depth;
        melt = saturate((solid - in.depth) / in.bottom.w);
    }

    if in.kind >= FIRST_FLAKE {
        if in.kind == MOTE {
            // A round speck scatters light from everywhere, most of it onwards.
            let speck = exp(-4.0 * dot(in.at, in.at)) * in.right.w;
            let light = in.front + in.back * 1.6 + in.top.rgb + in.bottom.rgb + in.left.rgb + in.right.rgb;
            return vec4(light * 0.5 * speck, speck * 0.5);
        }
        let shape = flake_shape_at(in.at, in.kind, in.seed);
        let alpha = shape.w * in.right.w;
        if alpha < 0.004 {
            discard;
        }
        if in.kind == FIBRE {
            // A thread has no front: light goes around it and through it, from every side.
            let around = in.front * 0.30 + in.back * 0.22
                + (in.top.rgb + in.bottom.rgb + in.left.rgb + in.right.rgb) * 0.12;
            return vec4(around * shape.rgb * alpha, alpha);
        }
        // Thin things glow through: a good part of the light on their back arrives in front.
        let through = select(0.35, 0.8, in.kind == FEATHER);
        var lit = (in.front + in.back * through) * shape.rgb;
        if in.kind == GLASS {
            lit = lit * 0.25 + (in.top.rgb + in.right.rgb) * pow(shape.r, 8.0) * 3.0;
            return vec4(lit * alpha, alpha * 0.35);
        }
        return vec4(lit * alpha, alpha);
    }

    let at = vec2(in.at.x, -in.at.y) * 0.5 + 0.5;
    let layer = min(in.kind, 2u);
    let dx = dpdx(at) / GRID;
    let dy = dpdy(at) / GRID;
    let first = floor(in.top.w);
    let one = film_frame(at, first, layer, dx, dy);
    let two = film_frame(at, select(min(first + 1.0, FRAMES - 1.0), first + 1.0, in.kind == FLAME), layer, dx, dy);
    let blend = in.top.w - first;
    let a = mix(one.a, two.a, blend);
    let b = mix(one.b, two.b, blend);

    let soft = smoothstep(1.0, 0.15, length(in.at)) * 1.7;
    let cover = in.right.w * melt * mix(1.0, soft, in.thin);
    var light = in.right.rgb * a.r + in.top.rgb * a.g + in.back * a.b
        + in.left.rgb * b.r + in.bottom.rgb * b.g + in.front * b.b;
    light *= cover;
    let fire = fire_light(b.a) * in.left.w * FIRE_NITS * min(cover, 1.0);
    var alpha = saturate(a.a * cover);
    if in.kind == FLAME {
        // Fire in front of a sunny wall is still orange: it hides what it outshines.
        alpha = saturate(max(alpha, smoothstep(0.02, 0.45, b.a) * 0.75 * min(cover * 1.6, 1.0)));
    }
    if alpha + b.a < 0.002 {
        discard;
    }
    return vec4(light + fire, alpha);
}
