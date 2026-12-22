//! What a particle is and how it flies. Shared by both layers.
//! The structs mirror `ring.rs` and `frame.rs`.

import package::lens::shaders::base::ExposureState;

struct Particle {
    position: vec3<f32>,
    birth: f32,
    velocity: vec3<f32>,
    life: f32,
    axis: vec3<f32>,
    ground: f32,
    size: vec2<f32>,
    drag: f32,
    lift: f32,
    color: vec4<f32>,
    params: vec4<f32>,
    kind: u32,
    seed: u32,
    light: u32,
    pad: u32,
}

struct Lamp {
    position: vec3<f32>,
    radius: f32,
    color: vec3<f32>,
    outer: f32,
    direction: vec3<f32>,
    inner: f32,
}

struct Frame {
    sun_direction: vec3<f32>,
    now: f32,
    sun: vec3<f32>,
    lamp_count: u32,
    above: vec3<f32>,
    below: vec3<f32>,
    lamps: array<Lamp, 48>,
}

/// Share of the automatic exposure that things which shine by themselves do not go along with. A
/// flame under the bed, where the lens is wide open, keeps its shape instead of flooding the
/// picture, and a shot in the sun, where it is nearly closed, can still be seen.
const STEADY: f32 = 0.7;

/// Factor for the brightness of fire and sparks. The lens will add `ev` stops to this picture. The part
/// of it that is a reflex to a sudden glare counts in full: it is there to dim the very fire that dazzles.
fn steadied(opening: ExposureState) -> f32 {
    return exp2(-STEADY * (opening.ev - opening.reflex));
}

/// The particle clock starts over after this many seconds (`CLOCK_WRAP` in ring.rs).
const CLOCK_WRAP: f32 = 4096.0;

fn age_of(p: Particle, now: f32) -> f32 {
    var age = now - p.birth;
    if age < -0.5 * CLOCK_WRAP {
        age += CLOCK_WRAP;
    } else if age > 0.5 * CLOCK_WRAP {
        age -= CLOCK_WRAP;
    }
    return age;
}

struct Flight {
    position: vec3<f32>,
    velocity: vec3<f32>,
}

/// Free flight with air drag. The same formula as `fly` in ring.rs.
fn fly(position: vec3<f32>, velocity: vec3<f32>, lift: f32, drag: f32, age: f32) -> Flight {
    let k = max(drag, 1e-3);
    let decay = exp(-k * age);
    let slowed = (1.0 - decay) / k;
    var fall = 0.5 * age * age;
    var fall_speed = age;
    if k * age >= 0.05 {
        fall = (age - slowed) / k;
        fall_speed = slowed;
    }
    var out: Flight;
    out.position = position + velocity * slowed + vec3(0.0, lift * fall, 0.0);
    out.velocity = velocity * decay + vec3(0.0, lift * fall_speed, 0.0);
    return out;
}

/// The moment within `age` at which a flight goes through the ground, found by halving.
fn time_of_landing(position: vec3<f32>, velocity: vec3<f32>, lift: f32, drag: f32, age: f32, ground: f32) -> f32 {
    var before = 0.0;
    var after = age;
    for (var i = 0; i < 9; i++) {
        let middle = 0.5 * (before + after);
        if fly(position, velocity, lift, drag, middle).position.y < ground {
            after = middle;
        } else {
            before = middle;
        }
    }
    return before;
}

/// A cheap, smooth, swirling displacement field. Neighbours in space and time move together, which
/// is what makes wisps instead of noise.
fn swirl_field(p: vec3<f32>, t: f32) -> vec3<f32> {
    let a = p * 0.31 + vec3(0.0, -t * 0.9, t * 0.35);
    let b = p * 0.83 + vec3(t * 0.7, -t * 1.3, 0.0);
    return vec3(
        sin(a.y + 1.7) + cos(a.z * 1.3) + 0.5 * sin(b.z + b.y),
        0.6 * (sin(a.x * 1.1 + 4.0) + cos(a.z + 0.7)) + 0.3 * sin(b.x),
        sin(a.x + 2.9) + cos(a.y * 1.2 + 1.1) + 0.5 * cos(b.y - b.x),
    ) * 0.4;
}

/// Pseudo-random number in 0..1 that belongs to a particle: same seed and slot, same number.
fn chance(seed: u32, slot: u32) -> f32 {
    var x = seed ^ (slot * 0x9E3779B9u);
    x = (x ^ (x >> 16u)) * 0x7FEB352Du;
    x = (x ^ (x >> 15u)) * 0x846CA68Bu;
    x = x ^ (x >> 16u);
    return f32(x >> 8u) / 16777216.0;
}

/// Colour of a glowing body, normalised to a brightness of about one, from 0.8 to 12 thousand kelvin.
fn hot_color(kilokelvin: f32) -> vec3<f32> {
    let t = clamp(kilokelvin, 0.8, 12.0);
    // Fit in linear Rec. 709, clipped at zero: deep red, orange, yellow, white, blue.
    let r = 1.0;
    let g = clamp(0.39 * log(t) * 1.0 + 0.02 * t - 0.02, 0.0, 1.0);
    let b = clamp(0.30 * log(max(t - 1.2, 0.01)) + 0.03 * t - 0.12, 0.0, 1.6);
    return vec3(r, g * g * 1.6, b * b * 1.2);
}

fn rotate(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    return v * c + cross(axis, v) * sin(angle) + axis * dot(axis, v) * (1.0 - c);
}

/// Corner of a quad made of two triangles, -1 to 1.
fn quad_corner(vertex: u32) -> vec2<f32> {
    let x = select(-1.0, 1.0, vertex == 1u || vertex == 2u || vertex == 4u);
    let y = select(-1.0, 1.0, vertex == 2u || vertex == 4u || vertex == 5u);
    return vec2(x, y);
}
