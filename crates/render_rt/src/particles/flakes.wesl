//! Thin little things that tumble through the air: fluff, feathers, paper, splinters, chips.
//! Their outlines are drawn with maths instead of pictures, so they are sharp at any size.

import package::particles::types::{chance, rotate};

const FIBRE: u32 = 8u;
const FEATHER: u32 = 9u;
const PAPER: u32 = 10u;
const SPLINTER: u32 = 11u;
const SHARD: u32 = 12u;
const GLASS: u32 = 13u;
const MOTE: u32 = 14u;

/// A thread and its curls fit into a strip this high for a length of 1.
const FIBRE_HEIGHT: f32 = 0.45;
/// Half the thickness of a thread for a length of 1.
const THREAD: f32 = 0.07;
/// A thread is a wisp of lint: even its middle lets the ground show through.
const WISP: f32 = 0.7;

/// Half width and half height for size 1.
fn flake_shape(kind: u32, seed: u32) -> vec2<f32> {
    let r = chance(seed, 11u);
    switch kind {
        case FIBRE: { return vec2(1.0, FIBRE_HEIGHT); }
        case MOTE: { return vec2(1.0, 1.0); }
        case FEATHER: { return vec2(0.42, 1.0); }
        case PAPER: { return vec2(mix(0.55, 0.9, r), 1.0); }
        case SPLINTER: { return vec2(mix(0.10, 0.22, r), 1.0); }
        default: { return vec2(mix(0.6, 1.0, r), 1.0); }
    }
}

/// Right, up and normal of a flake that tumbles, and lies flat once it rests.
fn flake_axes(kind: u32, seed: u32, age: f32, spin: f32, resting: f32) -> mat3x3<f32> {
    let yaw = chance(seed, 12u) * 6.2832;
    let tilt = vec3(chance(seed, 13u), chance(seed, 14u), chance(seed, 15u)) * 2.0 - 1.0;
    let axis = normalize(tilt + vec3(0.01, 0.02, 0.03));
    var angle = chance(seed, 16u) * 6.2832 + spin * age;
    if kind == FEATHER || kind == PAPER {
        // Rocks to and fro while it sails down.
        angle = (chance(seed, 16u) - 0.5) * 1.2 + sin(age * spin + yaw) * 0.9;
    }
    let flat_x = vec3(cos(yaw), 0.0, sin(yaw));
    let flat_y = vec3(-sin(yaw), 0.0, cos(yaw));
    var x = rotate(flat_x, axis, angle);
    var y = rotate(flat_y, axis, angle);
    x = normalize(mix(x, flat_x, resting));
    y = mix(y, flat_y, resting);
    y = normalize(y - x * dot(x, y));
    return mat3x3(x, y, cross(x, y));
}

fn cover(distance: f32) -> f32 {
    let w = max(fwidth(distance), 1e-4);
    return saturate(0.5 - distance / w);
}

/// Shade (rgb) and coverage (a) at a point of the flake, -1 to 1.
fn flake_shape_at(at: vec2<f32>, kind: u32, seed: u32) -> vec4<f32> {
    let r = chance(seed, 17u);
    switch kind {
        case FIBRE: {
            // One short thread, bent and a little curled, that frays out at both ends.
            let bend = (r - 0.5) * 0.56;
            let phase = chance(seed, 20u) * 6.2832;
            let curl = 0.12 * sin(at.x * 3.6 + phase);
            let slope = 2.0 * bend * at.x + 0.432 * cos(at.x * 3.6 + phase);
            let beside = (at.y * FIBRE_HEIGHT - bend * (at.x * at.x - 0.35) - curl) / sqrt(1.0 + slope * slope);
            // Thinner than a pixel it gets fainter instead of falling apart into dots.
            let thick = max(THREAD, 0.7 * fwidth(beside));
            let frayed = smoothstep(1.0, 0.5, abs(at.x));
            let body = smoothstep(thick, thick * 0.3, abs(beside)) * THREAD / thick;
            return vec4(vec3(0.88 + 0.12 * beside / thick), body * frayed * WISP);
        }
        case FEATHER: {
            // A curved shaft with barbs that split here and there.
            let y = at.y;
            let x = at.x - 0.22 * (y * y - 0.4);
            let width = 0.80 * pow(saturate(1.0 - y * y * 0.98), 0.7) * smoothstep(-1.0, -0.45, y);
            let barb = sin((y * 1.4 - abs(x) * 0.9) * 42.0);
            let split = step(0.93, fract(sin(floor((y - abs(x) * 0.6) * 9.0 + r * 17.0) * 12.9898) * 43758.547));
            let vane = cover(abs(x) - width) * mix(0.92, 0.15, split * step(0.25, abs(x)));
            let shaft = cover(max(abs(x) - 0.035, abs(y) - 0.97));
            let shade = 0.90 + 0.10 * barb;
            return vec4(vec3(mix(shade, 0.75, shaft)), max(vane, shaft));
        }
        case SPLINTER: {
            let taper = mix(1.0, 0.25, abs(at.y + r * 0.6 - 0.3));
            let ragged = 0.12 * sin(at.y * 23.0 + r * 50.0) + 0.08 * sin(at.y * 57.0);
            let grain = 0.86 + 0.14 * sin(at.x * 9.0 + sin(at.y * 4.0) * 1.5);
            return vec4(vec3(grain), cover(max(abs(at.x) - taper * (0.85 + ragged), abs(at.y) - 0.95) * 0.5));
        }
        case PAPER: {
            let edge = 0.06 * sin(at.y * 11.0 + r * 40.0) + 0.05 * sin(at.x * 17.0 + r * 90.0);
            // A crease shades one half.
            let crease = select(1.0, 0.78, dot(at, vec2(cos(r * 6.3), sin(r * 6.3))) > 0.1);
            return vec4(vec3(crease), cover(max(abs(at.x), abs(at.y)) - 0.88 - edge));
        }
        default: {
            // Three to five straight cuts make a chip.
            var inside = -1e3;
            let corners = 3u + u32(r * 2.99);
            for (var i = 0u; i < corners; i++) {
                let a = (f32(i) + chance(seed, 40u + i) * 0.55) / f32(corners) * 6.2832;
                inside = max(inside, dot(at, vec2(cos(a), sin(a))) - mix(0.35, 0.62, chance(seed, 50u + i)));
            }
            let bevel = smoothstep(-0.12, -0.05, inside);
            return vec4(vec3(1.0 - 0.25 * bevel + 0.4 * bevel * r), cover(inside));
        }
    }
}
