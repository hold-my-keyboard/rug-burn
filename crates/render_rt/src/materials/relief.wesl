//! Fine structure: what a surface feels like under a fingertip. Each kind of structure returns a slope
//! and what it does to colour and gloss. Structure smaller than a pixel turns into roughness.

import package::materials::noise::{noise2, noise3, pebbles, random2, turned, visible};
import package::materials::spot::{Spot, slope_uv, threads_seen, to_world};

// Same numbers as `Structure` in `recipe.rs`.
const PLAIN: u32 = 0u;
const GRAIN: u32 = 1u;
const PEEL: u32 = 2u;
const BRUSHED: u32 = 3u;
const WEAVE: u32 = 4u;
const TWILL: u32 = 5u;
const CAST: u32 = 6u;
const FIBRE: u32 = 7u;
const STIPPLE: u32 = 8u;
const PORES: u32 = 9u;
const HIDE: u32 = 10u;
const LOOPS: u32 = 11u;
const STACK: u32 = 12u;
const FLUFF: u32 = 13u;
const FIBRES: u32 = 14u;
const STROKES: u32 = 15u;
const SILVER: u32 = 16u;

struct Structure {
    slope: vec3<f32>,
    /// Multiplies the colour.
    shade: f32,
    /// Added to the roughness.
    rough: f32,
    /// Slope that is too fine to draw.
    lost: f32,
}

fn nothing() -> Structure {
    return Structure(vec3(0.0), 1.0, 0.0, 0.0);
}

/// `micro`: cell size, slope, stretch along the grain.
fn structure(s: Spot, instance: u32, kind: u32, micro: vec4<f32>) -> Structure {
    var out = nothing();
    let cell = micro.x;
    let steep = micro.y;
    if kind == PLAIN || steep <= 0.0 {
        return out;
    }
    if kind == WEAVE || kind == TWILL {
        return woven(s, cell, steep, select(2, 4, kind == TWILL));
    }
    let seen = visible(cell, s.pixel);
    out.lost = steep * (1.0 - seen) * 0.7;
    if seen <= 0.0 && kind != BRUSHED && kind != STROKES {
        return out;
    }
    let k = steep * seen;
    switch kind {
        case GRAIN: {
            // Spark-eroded mould: fine, even, slightly pebbly.
            let a = noise3(s.local / cell);
            let b = noise3(s.local / (cell * 0.43) + 9.1);
            out.slope = to_world(instance, a.yzw + b.yzw * 0.6) * k * 0.5;
            out.shade = 1.0 + 0.05 * a.x * seen;
            out.rough = 0.05 * b.x * seen;
        }
        case PEEL: {
            let a = noise3(s.local / cell);
            out.slope = to_world(instance, a.yzw) * k;
        }
        case BRUSHED: {
            let lines = brushed(s.uv.yx, s.pixel, cell, steep, micro.z);
            out.slope = slope_uv(s, vec2(0.0, lines.across));
            out.shade = lines.shade;
            out.rough = lines.rough;
            out.lost = lines.lost;
        }
        case STROKES: {
            let lines = brushed(s.uv, s.pixel, cell, steep, micro.z);
            out.slope = slope_uv(s, vec2(lines.across, 0.0));
            out.shade = lines.shade;
            out.rough = lines.rough;
            out.lost = lines.lost;
        }
        case CAST: {
            let a = noise3(s.local / cell);
            let b = noise3(s.local / (cell * 2.7) + 3.7);
            let pit = smoothstep(0.45, 0.75, b.x);
            out.slope = to_world(instance, a.yzw * 0.6 - b.yzw * pit * 1.5) * k;
            out.shade = 1.0 - 0.35 * pit * seen;
            out.rough = (0.12 * a.x + 0.2 * pit) * seen;
        }
        case FIBRE: {
            // Paper and card: short fibres lying in all directions.
            let stretch = vec2(1.0, 1.0 / max(micro.z, 1.0)) / cell;
            let pa = turned(s.uv, 0.5);
            let pb = turned(s.uv, 2.1);
            let a = noise2(pa * stretch, 3);
            let b = noise2(pb * stretch, 4);
            let da = turned(a.yz * vec2(1.0, stretch.y / stretch.x), -0.5);
            let db = turned(b.yz * vec2(1.0, stretch.y / stretch.x), -2.1);
            out.slope = slope_uv(s, da + db) * k * 0.5;
            out.shade = 1.0 + 0.06 * (a.x + b.x) * seen;
        }
        case STIPPLE: {
            // Roller marks in wall paint and plaster.
            let a = noise3(s.field / cell);
            let b = noise3(s.field / (cell * 0.41) + 4.4);
            let crest = max(a.x, 0.0);
            out.slope = (a.yzw * (0.4 + crest) + b.yzw * 0.35) * k;
            out.rough = -0.08 * crest * seen;
        }
        case PORES: {
            return pores(s, cell, k, micro.z, seen);
        }
        case HIDE: {
            let p = pebbles(s.uv / cell, 5);
            let crease = 1.0 - smoothstep(0.0, 0.22, p.y);
            out.slope = slope_uv(s, -p.zw * (0.5 + 2.0 * crease)) * k;
            out.shade = 1.0 - 0.35 * crease * seen;
            out.rough = 0.2 * crease * seen;
        }
        case LOOPS: {
            let p = pebbles(s.uv / cell, 6);
            let deep = smoothstep(0.25, 0.62, p.x);
            out.slope = slope_uv(s, -p.zw * 2.2) * k;
            out.shade = 1.0 - 0.45 * deep * seen;
        }
        case STACK: {
            // Page edges: single sheets, and bundles that stand out a little.
            let a = noise2(vec2(s.uv.x / (cell * 60.0), s.uv.y / cell), 7);
            let b = noise2(vec2(s.uv.x / (cell * 200.0), s.uv.y / (cell * 9.0)), 8);
            out.slope = slope_uv(s, vec2(0.0, a.z + b.z * 0.5)) * k * 0.5;
            out.shade = 1.0 - (0.16 * max(-a.x, 0.0) + 0.12 * max(-b.x, 0.0)) * seen;
        }
        case FLUFF: {
            let a = noise3(s.local / cell);
            let b = noise3(s.local / (cell * 0.37) + 2.2);
            out.slope = to_world(instance, a.yzw + b.yzw) * k;
            out.shade = 1.0 + (0.22 * a.x + 0.18 * b.x) * seen;
        }
        case FIBRES: {
            // The fibres of the wood itself, finer than any texture of a whole board.
            let a = noise2(vec2(s.uv.x / cell, s.uv.y / (cell * micro.z)), 41);
            out.slope = slope_uv(s, vec2(a.y, 0.0)) * k * 0.5;
            out.shade = 1.0 + 0.07 * a.x * seen;
        }
        default: {}
    }
    return out;
}

struct Lines {
    /// Slope across the lines.
    across: f32,
    shade: f32,
    rough: f32,
    lost: f32,
}

/// Fine parallel lines along y. The lines keep a width of a few pixels at any distance, so the
/// stretched highlight stays while the lines get coarser.
fn brushed(at: vec2<f32>, pixel: f32, cell: f32, steep: f32, stretch: f32) -> Lines {
    // Far away the lines would only shimmer; the gloss they take away stays.
    let near_enough = 1.0 - smoothstep(0.03, 0.2, pixel);
    if near_enough <= 0.0 {
        return Lines(0.0, 1.0, 0.0, steep * 0.7);
    }
    let widest = max(cell, pixel * 2.5);
    let level = max(log2(widest / cell), 0.0);
    let near = cell * exp2(floor(level));
    let part = fract(level);
    let a = noise2(vec2(at.x / near, at.y / (near * stretch)), 11);
    let b = noise2(vec2(at.x / (near * 2.0), at.y / (near * 2.0 * stretch)), 12);
    let across = mix(a.y, b.y, part);
    let tone = mix(a.x, b.x, part);
    return Lines(
        across * steep * 0.5 * near_enough,
        1.0 + 0.07 * tone * near_enough,
        0.05 * tone * near_enough,
        steep * (1.0 - near_enough) * 0.7,
    );
}

/// Threads over and under each other. `float_over` = how many threads one passes: 2 is a plain weave,
/// 4 a twill with its diagonal ribs.
fn woven(s: Spot, cell: f32, steep: f32, float_over: i32) -> Structure {
    var out = nothing();
    // A thread crosses the others, so the pattern is only right where both directions can be drawn.
    let drawn = threads_seen(s, cell);
    let seen = min(drawn.x, drawn.y);
    out.lost = steep * (1.0 - seen) * 0.7;
    if seen <= 0.0 {
        return out;
    }
    let p = s.uv / cell;
    let id = vec2<i32>(floor(p));
    let f = fract(p) - 0.5;
    let warp = (((id.x + id.y) % float_over + float_over) % float_over) != 0;
    let over = select(f.yx, f.xy, warp);
    // x: across the upper thread, y: along it, where it dives under its neighbour.
    let bend = vec2(-3.4 * over.x, select(-1.6, -0.5, float_over == 4 && warp) * over.y);
    let d = select(bend.yx, bend.xy, warp);
    let thread = random2(select(vec2(0, id.y), vec2(id.x, 0), warp), select(21, 22, warp)).x;
    let gap = smoothstep(0.32, 0.5, abs(over.x));
    out.slope = slope_uv(s, d) * steep * seen;
    out.shade = 1.0 - seen * (0.4 * gap + 0.14 * (thread - 0.5) + select(0.0, 0.2, !warp && float_over == 4));
    return out;
}

/// Open pores of wood: short dark grooves along V. A plane rounded the edges off, across the pores.
fn pores(s: Spot, cell: f32, steep: f32, stretch: f32, seen_here: f32) -> Structure {
    var out = nothing();
    let flat_part = 1.0 - smoothstep(0.2, 1.2, abs(s.bend));
    let k = steep * flat_part;
    let seen = seen_here * flat_part;
    for (var layer = 0; layer < 2; layer++) {
        let size = cell * (1.0 + f32(layer) * 0.8);
        var p = vec2(s.uv.x / size, s.uv.y / (size * stretch) + f32(layer) * 0.5);
        p.y += random2(vec2(i32(floor(p.x)), layer), 31).x;
        let id = vec2<i32>(floor(p));
        let r = random2(id, 32 + layer);
        if r.x > 0.45 {
            continue;
        }
        let f = fract(p) - 0.5;
        let half_length = 0.2 + 0.28 * r.y;
        let across = (f.x - (r.z - 0.5) * 0.5) / 0.16;
        let ends = 1.0 - smoothstep(half_length * 0.7, half_length, abs(f.y));
        let groove = (1.0 - smoothstep(0.4, 1.0, abs(across))) * ends;
        out.slope += slope_uv(s, vec2(clamp(across, -1.0, 1.0) * ends * (1.0 - smoothstep(0.8, 1.2, abs(across))), 0.0)) * k * 2.0;
        out.shade *= 1.0 - 0.4 * groove * seen;
        out.rough += 0.15 * groove * seen;
    }
    return out;
}
