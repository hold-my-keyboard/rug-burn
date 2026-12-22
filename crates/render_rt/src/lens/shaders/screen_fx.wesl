// Effects for moments in the game, compiled in only while one of them is on. All of them are
// short and never flash faster than about 3 per second. They belong to the edges of the picture:
// whoever has just been hit must still see the road and the one who shoots.
import package::lens::shaders::bindings::{lens, linear_clamp};
import package::lens::shaders::base::{clamp_bright, hash12, luma};

/// Distance from the middle: 0 there, on a 16:9 screen 0.6 at the upper and lower edge, 1.1 at the
/// sides and 1.3 in the corners.
fn rim(uv: vec2<f32>) -> f32 {
    let aspect = lens.sizes.x / lens.sizes.y;
    return length((uv - 0.5) * vec2<f32>(min(aspect, 1.9), 1.0)) * 1.25;
}

/// How much of the disturbance of a dead radio is left in the middle of the picture, where the own
/// car and the enemy are: just enough to see that the power is out.
const EMP_IN_THE_MIDDLE: f32 = 0.10;

/// Strength of that disturbance here: nothing around the car, all of it at the left and right rim.
fn disturbed(uv: vec2<f32>) -> f32 {
    return lens.fx.x * smoothstep(0.55, 1.15, rim(uv));
}

/// Where a pixel looks: a dead radio tears some rows sideways, at the rim only.
fn displaced(uv: vec2<f32>) -> vec2<f32> {
    let emp = disturbed(uv);
    if emp <= 0.0 {
        return uv;
    }
    let beat = floor(lens.timing.w * 10.0);
    let row = floor(uv.y * 54.0);
    let torn = step(1.0 - 0.18 * lens.fx.x, hash12(vec2<f32>(row, beat)));
    let jump = (hash12(vec2<f32>(row + 7.0, beat + 3.0)) - 0.5) * 0.05 * emp * torn;
    let wave = sin(uv.y * 38.0 + lens.timing.w * 11.0) * 0.0016 * emp;
    return vec2<f32>(clamp(uv.x + jump + wave, 0.001, 0.999), uv.y);
}

/// The picture with its colour channels pulled apart (emp) and drawn out towards the edges
/// (boost). The middle stays as it is. `soft` is the same picture at half the resolution.
fn split_colours(src: texture_2d<f32>, soft: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {
    let edge = rim(uv);
    let pull = lens.fx.z * smoothstep(0.42, 1.25, edge);
    let shift = vec2<f32>(0.0035 * disturbed(uv), 0.0) + (uv - 0.5) * 0.012 * pull;
    let r = textureSampleLevel(src, linear_clamp, uv + shift, 0.0).r;
    let g = textureSampleLevel(src, linear_clamp, uv, 0.0).g;
    let b = textureSampleLevel(src, linear_clamp, uv - shift, 0.0).b;
    let sharp = clamp_bright(vec3<f32>(r, g, b));
    if pull <= 0.0 {
        return sharp;
    }
    // A short streak towards the middle, as if the edges rushed past. It comes from the small
    // picture: nobody sees the difference in a streak, and looks that lie far apart in the big
    // one are dear.
    let start = fract(52.9829189 * fract(dot(uv * lens.sizes.xy, vec2<f32>(0.06711056, 0.00583715))));
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 6; i += 1) {
        let at = uv - (uv - 0.5) * 0.10 * pull * (f32(i) + start) / 6.0;
        // Red stays behind and blue runs ahead; over all six looks every colour counts the same.
        let drift = 0.5 - (f32(i) + 0.5) / 6.0;
        let tint = vec3<f32>(1.0 + drift, 1.0, 1.0 - drift);
        sum += textureSampleLevel(soft, linear_clamp, at, 0.0).rgb * tint;
    }
    return mix(sharp, sum / 6.0, smoothstep(0.0, 0.4, pull));
}

/// Light effects, before the tone curve.
fn before_tone(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let edge = rim(uv);
    // Being hit: a red rim at the left and the right, nothing at all in the middle half of the
    // picture.
    let damage = lens.fx.y * smoothstep(0.62, 1.3, edge);
    let grey = vec3<f32>(luma(c));
    var lit = mix(c, grey * vec3<f32>(1.5, 0.16, 0.10) + vec3<f32>(0.10, 0.004, 0.002), damage * 0.85);
    lit *= 1.0 - 0.12 * damage;
    // A blast close by: a short bright rim. The middle must stay readable, whatever goes off.
    let flash = lens.fx.w * lens.fx.w * mix(0.05, 1.0, smoothstep(0.35, 1.2, edge));
    return lit + lens.flash_color.rgb * flash * 0.9;
}

/// Static and scan lines, drawn on the finished picture like interference on a monitor.
fn after_tone(c: vec3<f32>, uv: vec2<f32>, pixel: vec2<f32>) -> vec3<f32> {
    if lens.fx.x <= 0.0 {
        return c;
    }
    let at_the_rim = disturbed(uv);
    let emp = max(at_the_rim, EMP_IN_THE_MIDDLE * lens.fx.x);
    let line_height = max(lens.sizes.y / 360.0, 2.0);
    let lines = 0.5 + 0.5 * cos(pixel.y / line_height * 6.2831853);
    let speck_size = max(lens.sizes.y / 540.0, 1.0);
    let speck = hash12(floor(pixel / speck_size) + floor(lens.timing.w * 24.0) * vec2<f32>(5.3, 9.1));
    let bar = smoothstep(0.93, 1.0, sin((uv.y + lens.timing.w * 0.33) * 6.2831853) * 0.5 + 0.5);
    let grey = vec3<f32>(luma(c));
    var out = mix(c, grey * vec3<f32>(0.80, 1.0, 1.12), 0.65 * emp);
    out *= 1.0 - 0.30 * emp * lines;
    out += (speck - 0.5) * 0.16 * emp;
    out += vec3<f32>(0.10, 0.14, 0.16) * bar * at_the_rim;
    return clamp(out, vec3<f32>(0.0), vec3<f32>(1.0));
}
