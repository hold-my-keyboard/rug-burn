//! Stickers: a die-cut outline with a pale border, printed artwork, and the race number.

import package::materials::bindings::sticker_at;
import package::materials::spot::Spot;

/// Layout of the sticker sheet: `asset_gen::textures::decals`.
const CELLS: f32 = 5.0;
const FIRST_DIGIT: f32 = 12.0;
/// How far the distance field reaches past an outline, in half sticker sizes.
const SPREAD: f32 = 0.25;
/// Width of the pale border, in half sticker sizes.
const BORDER: f32 = 0.09;
const ROUNDEL: f32 = 1.0;

struct Sticker {
    /// Part of the pixel the sticker covers.
    cover: f32,
    /// Printed in the sticker's colour (1) or left pale (0).
    ink: f32,
    /// Black print: the race number.
    dark: f32,
    slope: vec3<f32>,
}

/// Where a spot is on a sticker: xy in half sticker sizes, z = 0 when it is on another face.
fn on_sticker(s: Spot, head: vec4<f32>, look: vec4<f32>, size: vec3<f32>) -> vec4<f32> {
    let n = s.normal_local;
    let p = s.local;
    var at = vec2(0.0);
    // Sizes count from the length of the car on its flanks and from its width everywhere else. Every
    // paint job in the game is laid out with this, see `Decal::side_spot`.
    var width = size.z;
    var faces = false;
    var turn = look.y;
    switch u32(head.y) {
        case 0u: {
            // Same place on both flanks, readable on both.
            let side = select(-1.0, 1.0, p.x > 0.0);
            at = vec2(-side * (p.z - (0.5 - head.z) * size.z), p.y - head.w * size.y);
            turn *= side;
            faces = n.x * side > 0.4;
        }
        case 1u: {
            width = size.x;
            at = vec2(p.x - (head.z - 0.5) * size.x, -(p.z - (0.5 - head.w) * size.z));
            faces = n.y > 0.45;
        }
        case 2u: {
            width = size.x;
            at = vec2(-(p.x - (0.5 - head.z) * size.x), p.y - head.w * size.y);
            faces = n.z < -0.4;
        }
        default: {
            width = size.x;
            at = vec2(p.x - (head.z - 0.5) * size.x, p.y - head.w * size.y);
            faces = n.z > 0.4;
        }
    }
    let reach = max(look.x * width * 0.25, 0.01);
    let c = cos(turn);
    let d = sin(turn);
    at = vec2(at.x * c + at.y * d, -at.x * d + at.y * c) / reach;
    return vec4(at, select(0.0, 1.0, faces), reach);
}

fn sheet(slot: u32, cell: f32, at: vec2<f32>, pixel: f32) -> f32 {
    let corner = vec2(cell % CELLS, floor(cell / CELLS));
    let inner = clamp(vec2(at.x, -at.y) * 0.5 + 0.5, vec2(0.02), vec2(0.98));
    let lod = clamp(log2(pixel * 64.0), 0.0, 3.0);
    return (sticker_at(slot, (corner + inner) / CELLS, lod) - 0.5) * SPREAD;
}

fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = b - a;
    return length(p - a - d * saturate(dot(p - a, d) / dot(d, d)));
}

/// A plain slanted digit, positive inside. Used until the sticker sheet is loaded.
fn digit(value: u32, p_in: vec2<f32>) -> f32 {
    let p = vec2(p_in.x - p_in.y * 0.12, p_in.y);
    // Bits: top, upper right, lower right, bottom, lower left, upper left, middle.
    var table = array<u32, 10>(0x3fu, 0x06u, 0x5bu, 0x4fu, 0x66u, 0x6du, 0x7du, 0x07u, 0x7fu, 0x6fu);
    let on = table[value % 10u];
    let w = 0.36;
    let h = 0.62;
    var d = 9.0;
    if (on & 1u) != 0u { d = min(d, segment(p, vec2(-w, h), vec2(w, h))); }
    if (on & 2u) != 0u { d = min(d, segment(p, vec2(w, h), vec2(w, 0.0))); }
    if (on & 4u) != 0u { d = min(d, segment(p, vec2(w, 0.0), vec2(w, -h))); }
    if (on & 8u) != 0u { d = min(d, segment(p, vec2(-w, -h), vec2(w, -h))); }
    if (on & 16u) != 0u { d = min(d, segment(p, vec2(-w, 0.0), vec2(-w, -h))); }
    if (on & 32u) != 0u { d = min(d, segment(p, vec2(-w, h), vec2(-w, 0.0))); }
    if (on & 64u) != 0u { d = min(d, segment(p, vec2(-w, 0.0), vec2(w, 0.0))); }
    return 0.17 - d;
}

/// The race number, positive inside. `half_digit`: half the width of a printed digit.
fn number_shape(slot: u32, value: u32, half_digit: f32, at: vec2<f32>, pixel: f32, printed: bool) -> f32 {
    let two = value >= 10u;
    var zoom = select(0.62, 0.50, two);
    var shift = select(0.0, 0.40, two);
    if printed {
        zoom = select(0.95, 0.78, two);
        shift = select(0.0, half_digit * zoom, two);
    }
    var best = -1.0;
    for (var i = 0u; i < 2u; i++) {
        if i == 1u && !two {
            break;
        }
        let figure = select(value % 10u, value / 10u, two && i == 0u);
        let x = select(0.0, select(shift, -shift, i == 0u), two);
        let p = (at - vec2(x, 0.0)) / zoom;
        if abs(p.x) > 1.0 || abs(p.y) > 1.0 {
            continue;
        }
        var d = 0.0;
        if printed {
            d = sheet(slot, FIRST_DIGIT + f32(figure), p, pixel / zoom);
        } else {
            d = digit(figure, p);
        }
        best = max(best, d * zoom);
    }
    return best;
}

/// Distance to the outline of the artwork without the sheet, positive inside.
fn plain_art(art: f32, at: vec2<f32>) -> f32 {
    if art == ROUNDEL {
        return 0.86 - length(at);
    }
    // A five-pointed star stands in for everything else.
    let angle = atan2(at.x, at.y);
    let sector = 6.28318 / 5.0;
    let a = abs(fract(angle / sector + 0.5) - 0.5) * sector;
    let q = vec2(cos(a), sin(a)) * length(at);
    let normal = normalize(vec2(0.62, 0.78));
    return dot(vec2(0.86, 0.0) - q, normal) * 0.9;
}

fn sticker_shape(s: Spot, head: vec4<f32>, look: vec4<f32>, size: vec3<f32>, number: vec2<f32>, printed: bool) -> Sticker {
    var out = Sticker(0.0, 0.0, 0.0, vec3(0.0));
    let place = on_sticker(s, head, look, size);
    if place.z == 0.0 || max(abs(place.x), abs(place.y)) > 1.0 {
        return out;
    }
    let at = place.xy;
    let pixel = s.pixel / place.w;
    let soft = max(pixel * 0.7, 0.004);
    var d = 0.0;
    if printed && head.x != ROUNDEL {
        d = sheet(s.slot, head.x, at, pixel);
    } else {
        d = plain_art(head.x, at);
    }
    let cut = d + BORDER;
    out.cover = smoothstep(-soft, soft, cut);
    out.ink = smoothstep(-soft, soft, d);
    if head.x == ROUNDEL {
        // Pale disc, a ring in the sticker's colour, black number.
        out.ink = max(out.ink * (1.0 - smoothstep(0.12 - soft, 0.12 + soft, d)), 0.0);
        out.dark = smoothstep(-soft, soft, number_shape(s.slot, u32(number.x), number.y, at / 0.80, pixel / 0.80, printed));
    }
    // The foil is a hair thick: a lit line around the outline.
    let lip = exp2(-abs(cut) / max(0.02, pixel) * 2.0);
    let outward = normalize(vec2(at.x, at.y) + 1e-4);
    out.slope = to_flat(s, head.y, outward) * lip * 0.35;
    return out;
}

/// A direction on the sticker as a direction in the world, good enough for the lip.
fn to_flat(s: Spot, face: f32, d: vec2<f32>) -> vec3<f32> {
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), s.normal) + vec3(1e-4, 0.0, 0.0));
    let up = normalize(cross(s.normal, right));
    return right * d.x + up * d.y;
}
