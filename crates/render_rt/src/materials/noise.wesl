//! Random numbers and smooth noise. Every function with a gradient returns it exactly, so bumps cost
//! one evaluation instead of three. Still, it is a lot of work for a pixel: slow changes across whole walls
//! and floors come from `noise_at` in `bindings.wesl`.

fn scramble(v: vec3<u32>) -> vec3<u32> {
    var x = v * 1664525u + 1013904223u;
    x.x += x.y * x.z;
    x.y += x.z * x.x;
    x.z += x.x * x.y;
    x ^= x >> vec3(16u);
    x.x += x.y * x.z;
    x.y += x.z * x.x;
    x.z += x.x * x.y;
    return x;
}

/// Three numbers in 0..1 for a grid cell.
fn random3(cell: vec3<i32>) -> vec3<f32> {
    return vec3<f32>(scramble(bitcast<vec3<u32>>(cell)) >> vec3(8u)) / 16777216.0;
}

fn random2(cell: vec2<i32>, salt: i32) -> vec3<f32> {
    return random3(vec3(cell, salt));
}

/// Three numbers in 0..1 for an object.
fn random_of(seed: u32) -> vec3<f32> {
    return random3(vec3(i32(seed), 7, 13));
}

fn smooth_step5(f: vec3<f32>) -> vec3<f32> {
    return f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
}

fn smooth_slope5(f: vec3<f32>) -> vec3<f32> {
    return 30.0 * f * f * (f * (f - 2.0) + 1.0);
}

/// Spread the three directions of the noise grid over all bits. A corner of the grid is named by its
/// three products put together, and eight corners share six of them.
const SPREAD = vec3<u32>(0x9E3779B1u, 0x85EBCA77u, 0xC2B2AE3Du);

/// A random direction for a corner of the noise grid. Noise asks for eight of these at a time and was
/// half the price of the surfaces with [`scramble`]. This is as random, only in 255 steps.
fn lean(corner: u32) -> vec3<f32> {
    var x = (corner ^ (corner >> 15u)) * 0x2C1B3C6Du;
    x = (x ^ (x >> 12u)) * 0x297A2D39u;
    return unpack4x8snorm(x).yzw;
}

/// Smooth noise, about -1..1 (x), and its gradient (yzw), cell size 1. Random slopes at the grid
/// corners instead of random heights, so no squares show through.
fn noise3(p: vec3<f32>) -> vec4<f32> {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = smooth_step5(f);
    let du = smooth_slope5(f);
    let low = bitcast<vec3<u32>>(i) * SPREAD;
    let high = low + SPREAD;
    let ga = lean(low.x ^ low.y ^ low.z);
    let gb = lean(high.x ^ low.y ^ low.z);
    let gc = lean(low.x ^ high.y ^ low.z);
    let gd = lean(high.x ^ high.y ^ low.z);
    let ge = lean(low.x ^ low.y ^ high.z);
    let gf = lean(high.x ^ low.y ^ high.z);
    let gg = lean(low.x ^ high.y ^ high.z);
    let gh = lean(high.x ^ high.y ^ high.z);
    let a = dot(ga, f);
    let b = dot(gb, f - vec3(1.0, 0.0, 0.0));
    let c = dot(gc, f - vec3(0.0, 1.0, 0.0));
    let d = dot(gd, f - vec3(1.0, 1.0, 0.0));
    let e = dot(ge, f - vec3(0.0, 0.0, 1.0));
    let g = dot(gf, f - vec3(1.0, 0.0, 1.0));
    let h = dot(gg, f - vec3(0.0, 1.0, 1.0));
    let k = dot(gh, f - vec3(1.0, 1.0, 1.0));
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + d;
    let k5 = a - c - e + h;
    let k6 = a - b - e + g;
    let k7 = -a + b + c - d + e - g - h + k;
    let value = a + k1 * u.x + k2 * u.y + k3 * u.z + k4 * u.x * u.y + k5 * u.y * u.z
        + k6 * u.z * u.x + k7 * u.x * u.y * u.z;
    let blend = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.z * (ge - ga)
        + u.x * u.y * (ga - gb - gc + gd) + u.y * u.z * (ga - gc - ge + gg)
        + u.z * u.x * (ga - gb - ge + gf)
        + u.x * u.y * u.z * (-ga + gb + gc - gd + ge - gf - gg + gh);
    let slope = blend + du * vec3(
        k1 + k4 * u.y + k6 * u.z + k7 * u.y * u.z,
        k2 + k5 * u.z + k4 * u.x + k7 * u.z * u.x,
        k3 + k6 * u.x + k5 * u.y + k7 * u.x * u.y,
    );
    return vec4(value, slope) * NOISE_GAIN;
}

/// Brings the noise to about -1..1.
const NOISE_GAIN: f32 = 1.6;

/// Smooth noise, about -1..1 (x), and its gradient (yz), cell size 1.
fn noise2(p: vec2<f32>, salt: i32) -> vec3<f32> {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = smooth_step5(vec3(f, 0.0)).xy;
    let du = smooth_slope5(vec3(f, 0.0)).xy;
    let low = bitcast<vec3<u32>>(vec3(i, salt)) * SPREAD;
    let high = low + SPREAD;
    let ga = lean(low.x ^ low.y ^ low.z).xy;
    let gb = lean(high.x ^ low.y ^ low.z).xy;
    let gc = lean(low.x ^ high.y ^ low.z).xy;
    let gd = lean(high.x ^ high.y ^ low.z).xy;
    let a = dot(ga, f);
    let b = dot(gb, f - vec2(1.0, 0.0));
    let c = dot(gc, f - vec2(0.0, 1.0));
    let d = dot(gd, f - vec2(1.0, 1.0));
    let k = a - b - c + d;
    let value = a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y;
    let blend = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd);
    return vec3(value, blend + du * (vec2(b - a, c - a) + k * u.yx)) * NOISE_GAIN;
}

/// Three octaves of [`noise3`], about -1..1, with gradient.
fn fbm3(p: vec3<f32>) -> vec4<f32> {
    let a = noise3(p);
    let b = noise3(p * 2.03 + 17.3);
    let c = noise3(p * 4.11 + 5.9);
    return vec4(
        a.x * 0.57 + b.x * 0.28 + c.x * 0.15,
        a.yzw * 0.57 + b.yzw * 0.57 + c.yzw * 0.62,
    );
}

/// Round pebbles: x = distance to the nearest centre, y = how close the border to the next pebble is
/// (0 on the border), zw = from the centre to here. Cell size 1.
fn pebbles(p: vec2<f32>, salt: i32) -> vec4<f32> {
    let cell = floor(p);
    var nearest = 9.0;
    var second = 9.0;
    var from_centre = vec2(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = vec2<i32>(cell) + vec2(x, y);
            let away = p - (vec2<f32>(at) + 0.15 + 0.7 * random2(at, salt).xy);
            let d = dot(away, away);
            if d < nearest {
                second = nearest;
                nearest = d;
                from_centre = away;
            } else {
                second = min(second, d);
            }
        }
    }
    return vec4(sqrt(nearest), sqrt(second) - sqrt(nearest), from_centre);
}

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2(p.x * c - p.y * s, p.x * s + p.y * c);
}

/// 1 where detail of this size can be drawn, 0 where a pixel swallows it.
fn visible(size: f32, pixel: f32) -> f32 {
    return smoothstep(0.7, 2.4, size / pixel);
}
