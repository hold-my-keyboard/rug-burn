// Local exposure: burning in, as in a darkroom. A window, a white door in the sun or the bright
// room seen from under the bed are many times brighter than the rest of the picture, more than
// the tone curve can show. Such an area as a whole gives up some stops, and everything within it
// gives up the same, so its shapes and colours stay. What is dark next to it and small bright
// things (glints, sparks, lamps far away) stay as they are.
//
// All levels are log2 of the luminance. `tests` in `lens/uniform.rs` checks the numbers here.

/// How much of its lead over white (1.0 after exposure) a very bright area gives up, and over how
/// many stops that sets in.
const PULL: f32 = 0.8;
const SETS_IN: f32 = 0.5;
/// Stops that a pixel gives up at most beyond what an area as bright as itself would: shapes
/// darker than their bright surroundings lose only this much against them.
const DETAIL: f32 = 0.45;
/// Below this level after exposure a pixel gives up nothing.
const UNTOUCHED: f32 = -2.0;
/// An area counts for a pixel when their levels are alike, within about this many stops. The
/// small share that all others have keeps a lone glint from being an area of its own.
const ALIKE: f32 = 1.2;
const OTHERS: f32 = 0.03;

/// Stops that an area of this level gives up.
fn pulled(level: f32) -> f32 {
    let over = max(level, 0.0);
    return PULL * over * over / (over + SETS_IN);
}

/// Shares of four fields in a row for a point at `f` (0 to 1) between the middle two: a cubic
/// B-spline, whose slope has no kinks, so the fields never show.
fn spline(f: f32) -> vec4<f32> {
    let g = 1.0 - f;
    return vec4<f32>(
        g * g * g,
        3.0 * f * f * f - 6.0 * f * f + 4.0,
        3.0 * g * g * g - 6.0 * g * g + 4.0,
        f * f * f,
    ) / 6.0;
}

/// Level of the area that a pixel of this level belongs to, from the fields of `areas.wesl`.
fn area_around(areas: texture_2d<f32>, uv: vec2<f32>, level: f32) -> f32 {
    let fields = vec2<i32>(textureDimensions(areas));
    let at = uv * vec2<f32>(fields) - 0.5;
    let corner = vec2<i32>(floor(at));
    var across = spline(fract(at.x));
    var down = spline(fract(at.y));
    var sum = 0.0;
    var weights = 0.0;
    for (var y = 0; y < 4; y += 1) {
        for (var x = 0; x < 4; x += 1) {
            let field = clamp(corner + vec2<i32>(x - 1, y - 1), vec2<i32>(0), fields - 1);
            let halves = textureLoad(areas, field, 0);
            let away = (halves.xz - level) / ALIKE;
            let w = halves.yw * (exp(-0.5 * away * away) + OTHERS) * (across[x] * down[y]);
            sum += dot(w, halves.xz);
            weights += w.x + w.y;
        }
    }
    return sum / max(weights, 1.0e-6);
}

/// Stops that a pixel of this level (before exposure) gives up when the exposure adds `ev`.
fn burnt_in(areas: texture_2d<f32>, uv: vec2<f32>, level: f32, ev: f32) -> f32 {
    let own = level + ev;
    if own <= UNTOUCHED {
        return 0.0;
    }
    let most = pulled(own) + DETAIL * smoothstep(UNTOUCHED, 0.0, own);
    return min(pulled(area_around(areas, uv, level) + ev), most);
}
