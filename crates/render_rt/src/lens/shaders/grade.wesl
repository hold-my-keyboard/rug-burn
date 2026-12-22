// Colour: from light in the scene to light on the screen.
import package::lens::shaders::base::luma;

/// Middle grey of the tone curve: contrast turns around it.
const GREY: f32 = 0.18;
/// The tone curve: a toe up to TOE_END, a straight middle, and from SHOULDER on a roll-off that
/// takes as long as that of negative film. White at 1.4 ends up at 90 % of the screen's white and
/// at 2.2 at 94 %. What is brighter in the scene than that comes here only when it is small: big
/// areas have been burnt in before (`local_light.wesl`).
const TOE_END: f32 = 0.20;
const TOE_POWER: f32 = 1.18;
const SHOULDER: f32 = 0.36;
const ROLL_OFF: f32 = 1.7;
/// Light of one colour spills into the other two layers of the film before the curve; the part
/// that the curve did not touch is taken back after it. Bright colours pale, others stay. Much
/// more than this turns red paint in the light pink.
const SPILL: f32 = 0.10;
/// Share of the curve that works on brightness instead of on each colour channel. Channels alone
/// turn a bright red into orange, brightness alone turns it into plastic neon.
const KEEP_HUE: f32 = 0.35;
/// Brightness at which even a pure colour begins to fade to white, like over-exposed film.
const FADE_START: f32 = 0.92;

fn curve(x: vec3<f32>) -> vec3<f32> {
    let toe = TOE_END * pow(max(x, vec3<f32>(0.0)) / TOE_END, vec3<f32>(TOE_POWER));
    let low = mix(toe, x, smoothstep(vec3<f32>(0.0), vec3<f32>(TOE_END), x));
    let room = 1.0 - SHOULDER;
    let above = max(x - SHOULDER, vec3<f32>(0.0)) / (room * ROLL_OFF);
    let shoulder = 1.0 - room * pow(1.0 + above, vec3<f32>(-ROLL_OFF));
    return select(low, shoulder, x > vec3<f32>(SHOULDER));
}

/// Tone curve for a colour, linear in and out, 0 to 1 out.
fn tone_map(c: vec3<f32>) -> vec3<f32> {
    let spilt = curve(mix(c, vec3<f32>(dot(c, vec3<f32>(1.0 / 3.0))), SPILL));
    let mean = dot(spilt, vec3<f32>(1.0 / 3.0));
    let channels = max((spilt - SPILL * mean) / (1.0 - SPILL), vec3<f32>(0.0));
    let peak = max(max(c.r, max(c.g, c.b)), 1.0e-5);
    let top = curve(vec3<f32>(peak)).r;
    // The hue as it was, fading to white near the top of the curve.
    let fade = smoothstep(FADE_START, 1.0, top);
    let hue = mix(c / peak, vec3<f32>(1.0), fade * fade) * top;
    return clamp(mix(channels, hue, KEEP_HUE), vec3<f32>(0.0), vec3<f32>(1.0));
}

/// Warm light, cool shadows, a little more colour and contrast. Works on light before the curve.
fn grade(c: vec3<f32>, saturation: f32, contrast: f32, split: f32) -> vec3<f32> {
    let l = max(luma(c), 1.0e-6);
    let contrasted = c * pow(l / GREY, contrast - 1.0);
    let level = luma(contrasted);
    let coloured = max(mix(vec3<f32>(level), contrasted, saturation), vec3<f32>(0.0));
    let warm = smoothstep(0.10, 0.90, level);
    let tint = mix(vec3<f32>(0.90, 0.985, 1.12), vec3<f32>(1.045, 1.0, 0.925), warm);
    return coloured * mix(vec3<f32>(1.0), tint, split);
}
