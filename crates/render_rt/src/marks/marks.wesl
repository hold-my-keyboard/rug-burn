//! Marks on the solid world. The result is multiplied with the picture: 1 changes nothing.

import bevy_render::view::View;

/// Mirrors `GpuMark` in mod.rs.
struct Mark {
    start: vec3<f32>,
    birth: f32,
    end: vec3<f32>,
    life: f32,
    side_start: vec3<f32>,
    strength_start: f32,
    side_end: vec3<f32>,
    strength_end: f32,
    normal: vec3<f32>,
    reach: f32,
    tint: vec3<f32>,
    lift: f32,
    along: vec2<f32>,
    kind: u32,
    seed: u32,
}

@group(0) @binding(0) var<uniform> view: View;
/// x: seconds on the clock.
@group(0) @binding(1) var<uniform> clock: vec4<f32>;
@group(0) @binding(2) var<storage, read> marks: array<Mark>;
@group(0) @binding(3) var scene_depth: texture_depth_2d;

const CLOCK_WRAP: f32 = 4096.0;
/// A strip is bent in this many places, so that a tight drift is a curve and not a polygon.
/// `VERTICES` in draw.rs follows from it.
const BENDS: u32 = 6u;

const SKID: u32 = 0u;
const PRESS: u32 = 1u;
const CLEAT: u32 = 2u;
const WET: u32 = 3u;
const SCORCH: u32 = 4u;
const CHIP: u32 = 5u;
const SOOT: u32 = 6u;

struct MarkVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// Across, -1 to 1. Along: distance in units for strips, -1 to 1 for round marks.
    @location(1) at: vec2<f32>,
    @location(2) strength: f32,
    @location(3) @interpolate(flat) index: u32,
    /// Share of the life that has passed.
    @location(4) @interpolate(flat) share: f32,
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) index: u32) -> MarkVertex {
    var out: MarkVertex;
    let m = marks[index];
    var age = clock.x - m.birth;
    if age < -0.5 * CLOCK_WRAP {
        age += CLOCK_WRAP;
    }
    if age < 0.0 || age >= m.life {
        out.clip = vec4(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    let t = f32(corner >> 1u) / f32(BENDS);
    let across = f32(corner & 1u) * 2.0 - 1.0;
    let chord = m.end - m.start;
    var middle = m.start + chord * t;
    var side = m.side_start;
    if m.kind < SCORCH {
        // The curve that leaves the first line and arrives at the last one at right angles.
        let span = length(chord);
        let leave = normalize(cross(m.normal, m.side_start)) * span;
        let arrive = normalize(cross(m.normal, m.side_end)) * span;
        let t2 = t * t;
        let t3 = t2 * t;
        middle = m.start * (2.0 * t3 - 3.0 * t2 + 1.0) + leave * (t3 - 2.0 * t2 + t)
            + m.end * (3.0 * t2 - 2.0 * t3) + arrive * (t3 - t2);
        let way = (m.end - m.start) * (6.0 * t - 6.0 * t2) + leave * (3.0 * t2 - 4.0 * t + 1.0)
            + arrive * (3.0 * t2 - 2.0 * t);
        side = normalize(cross(way, m.normal)) * mix(length(m.side_start), length(m.side_end), t);
    }
    out.world = middle + side * across + m.normal * m.lift;
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    out.at = vec2(across, select(mix(m.along.x, m.along.y, t), t * 2.0 - 1.0, m.kind >= SCORCH));
    out.strength = mix(m.strength_start, m.strength_end, t);
    out.index = index;
    out.share = age / m.life;
    return out;
}

fn hash(p: vec2<i32>) -> f32 {
    var x = (u32(p.x) * 0x9E3779B1u) ^ (u32(p.y) * 0x85EBCA77u);
    x = (x ^ (x >> 15u)) * 0x2C1B3C6Du;
    x = (x ^ (x >> 12u)) * 0x297A2D39u;
    return f32((x ^ (x >> 15u)) >> 8u) / 16777216.0;
}

/// Smooth noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1, 0)), s.x),
        mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), s.x),
        s.y,
    );
}

fn rough(p: vec2<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03 + 17.0) * 0.3 + noise(p * 4.1 + 41.0) * 0.2;
}

/// Length of one block of a tread with the gap behind it, in units.
const BLOCK: f32 = 0.42;

/// What the tread of a tyre prints: five ribs with clean grooves between them, cut into blocks that
/// stand staggered. `smear`: 1 when a sliding tyre has drawn the blocks out into lines. `pixel`: size
/// of a pixel across and along; where the pattern gets finer than that, its mean is left.
fn tread(at: vec2<f32>, smear: f32, pixel: vec2<f32>) -> f32 {
    let across = at.x * 2.5 + 0.5;
    let rib = smoothstep(0.47, 0.36, abs(fract(across) - 0.5));
    let along = at.y / BLOCK + floor(across) * 0.37;
    let block = smoothstep(0.44, 0.32, abs(fract(along) - 0.5));
    let ribs = mix(rib, 0.83, saturate(pixel.x * 5.0 - 0.6));
    let blocks = mix(block, 0.76, saturate(pixel.y / BLOCK * 2.0 - 0.4));
    return ribs * mix(blocks, 1.0, smear);
}

@fragment
fn fragment(in: MarkVertex) -> @location(0) vec4<f32> {
    let m = marks[in.index];
    // Fine patterns turn to mush in the distance instead of flickering.
    let pixel = fwidth(in.at);
    let coarse = saturate(pixel.y * 1.2);
    // Where is the surface that is seen here, compared with the patch?
    let depth = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0);
    let uv = in.clip.xy / view.main_pass_viewport.zw;
    let ndc = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth, 1e-7), 1.0);
    let seen = view.world_from_clip * ndc;
    let gap = abs(dot(seen.xyz / seen.w - in.world, m.normal));
    let fits = 1.0 - smoothstep(m.reach * 0.6, m.reach, gap);
    if fits <= 0.0 || depth <= 0.0 {
        discard;
    }

    let u = in.at.x;
    let v = in.at.y;
    let shoulder = smoothstep(1.0, 0.84, abs(u));
    let seed = vec2(f32(m.seed & 1023u) * 1.37, f32(m.seed >> 10u) * 2.11);
    var tint = m.tint;
    var cover = 0.0;
    switch m.kind {
        case SKID: {
            let streaks = noise(vec2(u * 6.0 + 3.0, v * 0.16)) * 0.6 + noise(vec2(u * 17.0, v * 1.7)) * 0.4;
            // A light touch draws only the high spots of the tread. The harder the tyre slides, the more
            // its blocks run together into lines; the grooves stay clean.
            let broken = smoothstep(0.62 - in.strength * 0.9, 1.0 - in.strength * 0.6, streaks);
            let print = tread(in.at, smoothstep(0.25, 0.6, in.strength), pixel);
            cover = shoulder * print * broken * in.strength;
        }
        case PRESS, CLEAT: {
            let chevron = select(abs(u) * 1.7, 0.0, m.kind == CLEAT);
            let period = select(0.62, 0.78, m.kind == CLEAT);
            let bar = smoothstep(0.25, 0.75, 0.5 + 0.5 * sin((v + chevron) / period * 6.2832));
            let print = mix(bar, 0.5, coarse);
            // Pressed pile is darker; at the edge of every block it stands up and catches light.
            tint = mix(vec3(1.10), m.tint, print);
            cover = shoulder * in.strength * (0.7 + 0.5 * rough(vec2(u * 3.0, v * 1.5)));
        }
        case WET: {
            let ragged = abs(u) + (rough(vec2(u * 2.0, v * 1.1)) - 0.5) * 0.7;
            let dry = in.share * 1.35 - 0.2;
            let left = smoothstep(dry, dry + 0.18, rough(vec2(u * 1.7 + 9.0, v * 0.9)));
            // The tread prints the liquid, and what runs together fills half of its gaps again.
            let print = mix(tread(in.at, 0.0, pixel), 1.0, 0.45);
            cover = smoothstep(1.0, 0.86, ragged) * left * print * in.strength;
        }
        case SCORCH: {
            let r = length(in.at);
            let out = in.at / max(r, 1e-4);
            let rays = noise(out * 3.0 + seed) * 0.5 + noise(out * 9.0 + seed) * 0.5;
            let edge = 0.35 + 0.65 * rays;
            let speckle = smoothstep(0.62, 0.8, noise(in.at * 14.0 + seed)) * smoothstep(1.0, 0.5, r) * 0.6;
            cover = max(smoothstep(edge, edge * 0.25, r), speckle) * in.strength;
            // Brown at the rim, black inside.
            tint = mix(vec3(0.42, 0.30, 0.20), m.tint, smoothstep(0.75, 0.25, r));
        }
        case CHIP: {
            let r = length(in.at);
            let out = in.at / max(r, 1e-4);
            let ragged = r * (0.75 + 0.7 * noise(out * 2.6 + seed));
            let hole = smoothstep(0.46, 0.30, ragged);
            let rim = smoothstep(0.30, 0.46, ragged) * smoothstep(0.80, 0.55, ragged);
            tint = mix(vec3(1.0) + rim * 0.75, m.tint, hole);
            cover = max(hole, rim) * in.strength;
        }
        case SOOT: {
            let r = length(in.at);
            cover = pow(saturate(1.0 - r), 1.5) * (0.4 + 1.1 * rough(in.at * 2.5 + seed)) * in.strength;
        }
        default: {
            let r = length(in.at);
            let out = in.at / max(r, 1e-4);
            let body = 0.42 + 0.38 * noise(out * 2.4 + seed);
            let drops = smoothstep(0.66, 0.72, noise(in.at * 7.0 + seed)) * smoothstep(1.0, 0.75, r);
            cover = max(smoothstep(body, body - 0.06, r), drops) * in.strength;
        }
    }
    let fading = smoothstep(1.0, 0.72, in.share);
    let result = mix(vec3(1.0), tint, saturate(cover * fits * fading));
    return vec4(result, 1.0);
}
