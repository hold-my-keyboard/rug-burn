//! Sparks, tracers, flashes, rings: shapes that only add light. Drawn at the output resolution.

import bevy_render::view::View;
import package::lens::shaders::base::ExposureState;
import package::particles::types::{
    Particle, Frame, age_of, fly, time_of_landing, chance, quad_corner, steadied,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> frame: Frame;
@group(0) @binding(2) var<storage, read> particles: array<Particle>;
@group(0) @binding(3) var<storage, read> order: array<u32>;
@group(0) @binding(4) var scene_depth: texture_depth_2d;
@group(0) @binding(5) var<storage, read> opening: ExposureState;

const STREAK: u32 = 0u;
const GLOW: u32 = 1u;
const FLASH: u32 = 2u;
const RING: u32 = 3u;
const BEAM: u32 = 4u;
const GLINT: u32 = 5u;
const JET: u32 = 6u;

/// Lines never get thinner than this many output pixels; they get dimmer instead.
const THINNEST: f32 = 1.1;
/// Seconds a streak is ahead of its time, so that there is something to see of it right at birth. It
/// never reaches back behind the place where it was born.
const FIRST_LOOK: f32 = 0.004;
/// Most bounces that are worth calculating.
const BOUNCES: i32 = 3;
/// Close to the lens a streak is a needle and no rod: its length and its half width are at most these
/// shares of the distance.
const STREAK_LENGTH: f32 = 0.35;
const STREAK_WIDTH: f32 = 0.003;
/// The same for the radius of a glint: a sparkle, not a star across the picture.
const GLINT_SIZE: f32 = 0.011;
/// How quickly glows and flashes give way when they fill more of the picture. One with a radius of a
/// fifth of its distance keeps not quite half of its light, one across the room all of it.
const CROWDING: f32 = 30.0;

struct HotVertex {
    @builtin(position) clip: vec4<f32>,
    /// -1 to 1 across the shape.
    @location(0) at: vec2<f32>,
    /// Nits times exposure.
    @location(1) @interpolate(flat) light: vec3<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) seed: u32,
    /// Position in the picture the depth buffer was drawn with (it is shifted by the jitter).
    @location(4) jittered: vec3<f32>,
    /// Lines: length divided by width. Rings: thickness divided by radius.
    @location(5) @interpolate(flat) shape: f32,
}

fn nowhere() -> HotVertex {
    var out: HotVertex;
    out.clip = vec4(0.0, 0.0, -1.0, 1.0);
    return out;
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> HotVertex {
    let p = particles[order[instance]];
    let age = age_of(p, frame.now);
    let share = clamp(age / p.life, 0.0, 1.0);
    let corner = quad_corner(index);

    // Fly, and bounce off the floor a few times.
    var position = p.position;
    var velocity = p.velocity;
    if any(p.velocity != vec3(0.0)) || p.lift != 0.0 {
        var left = age;
        var flight = fly(position, velocity, p.lift, p.drag, left);
        for (var i = 0; i < BOUNCES; i++) {
            if flight.position.y >= p.ground || p.position.y < p.ground {
                break;
            }
            let landing = time_of_landing(position, velocity, p.lift, p.drag, left, p.ground);
            let touch = fly(position, velocity, p.lift, p.drag, landing);
            if p.params.y <= 0.0 {
                return nowhere();
            }
            position = vec3(touch.position.x, p.ground + 0.01, touch.position.z);
            velocity = touch.velocity * vec3(0.75, -p.params.y, 0.75);
            left -= landing;
            flight = fly(position, velocity, p.lift, p.drag, left);
        }
        position = vec3(flight.position.x, max(flight.position.y, p.ground + 0.01), flight.position.z);
        velocity = flight.velocity;
    }

    var size = mix(p.size.x, p.size.y, select(share, 1.0 - (1.0 - share) * (1.0 - share), p.kind == RING));
    let to_eye = view.world_position - position;
    let distance = max(length(to_eye), 0.01);
    let toward = to_eye / distance;
    // World units one output pixel covers at this distance.
    let pixel = 2.0 * distance / (view.clip_from_view[1][1] * view.viewport.w);

    var world: vec3<f32>;
    var dim = 1.0;
    var shape = 1.0;
    if p.kind == STREAK || p.kind == BEAM || p.kind == JET {
        var tail = position;
        var head = position;
        if p.kind != STREAK {
            head = position + p.axis;
        } else {
            head = position + velocity * FIRST_LOOK;
            let closest = min(distance, length(view.world_position - head));
            let most = STREAK_LENGTH * closest / max(length(velocity), 1e-3);
            tail = head - velocity * min(min(p.params.x, age + FIRST_LOOK), most);
            size = min(size, STREAK_WIDTH * closest);
        }
        let along = head - tail;
        let span = max(length(along), 1e-4);
        let direction = along / span;
        // The strip turns around its line to face the eye.
        let middle_to_eye = view.world_position - 0.5 * (head + tail);
        var side = cross(direction, middle_to_eye);
        side = side / max(length(side), 1e-4);
        let half_width = max(size, THINNEST * pixel);
        dim = size / half_width;
        // The quad reaches half a width beyond both ends: room for the round ends of a beam.
        world = mix(tail - direction * half_width, head + direction * half_width, corner.y * 0.5 + 0.5)
            + side * corner.x * half_width;
        shape = 0.5 * span / half_width + 1.0;
    } else if p.kind == RING {
        let normal = normalize(p.axis);
        let u = normalize(cross(normal, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(normal.y) > 0.9)));
        let v = cross(normal, u);
        world = position + (u * corner.x + v * corner.y) * size * 1.15;
        shape = max(p.params.x, THINNEST * pixel / max(size, 1e-3));
        dim = p.params.x / shape;
    } else {
        if p.kind == GLINT {
            size = min(size, GLINT_SIZE * distance);
        }
        let half_size = max(size, THINNEST * pixel);
        dim = (size * size) / (half_size * half_size);
        if p.kind != GLINT {
            let filled = size / distance;
            dim /= 1.0 + CROWDING * filled * filled;
        }
        let right = view.world_from_view[0].xyz;
        let up = view.world_from_view[1].xyz;
        let turn = (chance(p.seed, 1u) + select(0.0, share * 0.12, p.kind == GLINT)) * 6.2832;
        let c = cos(turn);
        let s = sin(turn);
        world = position
            + (right * (corner.x * c - corner.y * s) + up * (corner.x * s + corner.y * c)) * half_size;
    }

    let fading = pow(max(1.0 - share, 0.0), p.params.z);
    // Things right at the lens would fill the screen.
    let near = smoothstep(0.8, 3.0, distance);

    var out: HotVertex;
    out.clip = view.unjittered_clip_from_world * vec4(world, 1.0);
    let jittered = view.clip_from_world * vec4(world, 1.0);
    out.jittered = vec3(jittered.xy, jittered.w);
    out.at = corner;
    out.light = p.color.rgb * fading * dim * near * view.exposure * steadied(opening);
    out.kind = p.kind;
    out.seed = p.seed;
    out.shape = shape;
    if age < 0.0 || age >= p.life {
        return nowhere();
    }
    return out;
}

/// 1 where nothing solid is in front of the shape.
fn in_sight(jittered: vec3<f32>) -> f32 {
    let uv = jittered.xy / jittered.z * vec2(0.5, -0.5) + 0.5;
    let size = view.main_pass_viewport.zw;
    let pixel = clamp(vec2<i32>(uv * size), vec2(0), vec2<i32>(size) - 1);
    let depth = textureLoad(scene_depth, pixel, 0);
    if depth <= 0.0 {
        return 1.0;
    }
    // Infinite reversed projection: distance = near / depth.
    let solid = view.clip_from_view[3][2] / depth;
    return smoothstep(-0.02, 0.10, solid - jittered.z);
}

@fragment
fn fragment(in: HotVertex) -> @location(0) vec4<f32> {
    let r = length(in.at);
    // One pixel, in half widths of the shape.
    let one_pixel = fwidth(in.at.x);
    var glow = 0.0;
    var core = 0.0;
    switch in.kind {
        case STREAK: {
            // A needle: a sharp nose, then thinner and darker towards the tail.
            let along = in.at.y * 0.5 + 0.5;
            let behind_nose = (1.0 - along) * 2.0 * in.shape;
            let nose = sqrt(saturate(behind_nose / min(6.0, in.shape)));
            let body = max(mix(0.2, 1.0, along) * nose, 1e-3);
            // Never thinner than a pixel, only dimmer: a dotted line would be the alternative.
            let width = max(body, min(one_pixel, 1.0));
            let d = abs(in.at.x) / width;
            let bright = along * along * body / width;
            glow = pow(saturate(1.0 - d), 1.6) * bright;
            core = pow(saturate(1.0 - d * 1.8), 1.5) * bright;
        }
        case BEAM: {
            // Distance to the line in half widths, with round ends.
            let beyond = max(abs(in.at.y) * in.shape - (in.shape - 1.0), 0.0);
            let d = length(vec2(in.at.x, beyond));
            glow = pow(saturate(1.0 - d), 1.6);
            core = pow(saturate(1.0 - d * 1.8), 1.5);
        }
        case JET: {
            // A flame out of a pipe: opens quickly, then runs out into a point. Rings of pressure
            // make it brighter here and there.
            let along = in.at.y * 0.5 + 0.5;
            let phase = chance(in.seed, 5u) * 6.2832;
            let ragged = 1.0 + 0.22 * sin(along * 17.0 + phase) * along;
            let width = max(sqrt(saturate(along * 7.0)) * pow(1.0 - along, 0.75) * ragged, 0.02);
            let d = abs(in.at.x) / width;
            let bright = pow(1.0 - along, 0.7) * (0.8 + 0.2 * cos(along * 26.0));
            glow = pow(saturate(1.0 - d), 1.5) * bright;
            core = pow(saturate(1.0 - d * 2.2), 1.5) * bright * saturate(1.0 - along * 1.5);
        }
        case FLASH: {
            // Thin uneven spikes around a hot middle.
            let angle = atan2(in.at.y, in.at.x) / 6.2832 + 0.5;
            let cell = angle * 11.0;
            let left = chance(in.seed, 60u + u32(floor(cell)) % 11u);
            let right = chance(in.seed, 60u + (u32(floor(cell)) + 1u) % 11u);
            let between = fract(cell);
            let spike = max(left * left * pow(1.0 - between, 5.0), right * right * pow(between, 5.0));
            let reach = 0.16 + 0.84 * spike;
            glow = pow(saturate(1.0 - r / reach), 1.4) * 0.6 + pow(saturate(1.0 - r * 1.6), 4.0);
            core = pow(saturate(1.0 - r * 4.0), 2.0) * 2.0;
        }
        case RING: {
            // A front of pressure: sharp outside, fading out behind.
            let edge = (r - 0.87) / (in.shape * select(1.0, 0.4, r > 0.87));
            let wobble = 0.75 + 0.25 * sin(atan2(in.at.y, in.at.x) * 7.0 + chance(in.seed, 3u) * 6.0);
            glow = exp(-edge * edge * 2.0) * wobble + 0.02 * smoothstep(0.3, 0.87, r) * step(r, 0.87);
            // A ring can run through the lens, and must not fill the picture then.
            glow *= smoothstep(2.0, 14.0, in.jittered.z);
        }
        case GLINT: {
            let cross_shape = 1.0 / (1.0 + 90.0 * abs(in.at.x * in.at.y)) ;
            glow = cross_shape * pow(saturate(1.0 - r), 2.5);
            core = pow(saturate(1.0 - r * 5.0), 2.0) * 2.0;
        }
        default: {
            // Falls off like light in haze, and is truly dark at the rim: bright glows must not
            // show the disc they are drawn on.
            let rim = saturate(1.0 - r * r);
            glow = rim * rim * rim * 0.05 / (0.05 + r * r);
            core = pow(saturate(1.0 - r * 4.0), 2.0);
        }
    }
    if glow + core <= 0.0005 {
        discard;
    }
    // The middle of a bright line looks white because it overexposes, not because it is white. A
    // flame keeps more of its colour: the blue at the mouth of a pipe has to stay blue.
    let strongest = max(in.light.r, max(in.light.g, in.light.b));
    let whitening = select(0.45, 0.12, in.kind == JET);
    let light = in.light * glow + mix(in.light, vec3(strongest), whitening) * core * 1.5;
    return vec4(light * in_sight(in.jittered), 0.0);
}
