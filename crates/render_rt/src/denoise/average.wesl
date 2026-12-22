//! Running averages of rays, for the temporal pass: how well a memory agrees with the rays of this frame,
//! how it is pulled towards them, and how a new ray goes in.

import package::denoise::common::{MAX_LENGTH, luma, sanitize};

/// History that had to be corrected counts for no more frames than this.
const CORRECTED_LENGTH: f32 = 5.0;
/// Where two histories disagree, the one that is taken counts for no more frames than this.
const CONTESTED_LENGTH: f32 = 16.0;
/// A single ray may be this many times brighter than the rays around it or what is known: while nothing
/// is known yet, and once the pixel has its history. Rare bright rays are part of the light, but a new
/// pixel has nothing to spread them over. In glossy reflections they are only white dots.
const FIREFLY_NEW: f32 = 4.0;
const FIREFLY: f32 = 64.0;
const FIREFLY_GLOSS: f32 = 12.0;
/// Below this perceptual roughness a mirror sees the same thing in every frame: no dots to fear.
const CLEAR: f32 = 0.04;
/// Frames until a pixel's own rays tell how noisy it is. Before that, the rays around it do.
const OWN_NOISE: f32 = 4.0;
/// History may differ from the mean of the 25 rays around it by this many of their standard
/// deviations, or by this many of the history's own if those are larger: where light comes from a
/// few rare rays, 25 of them may well all miss it.
const BOX_NOW: f32 = 1.25;
const BOX_THEN: f32 = 0.6;

/// How many times brighter than its surroundings a ray of a reflection may be.
fn rare_in_reflection(roughness: f32) -> f32 {
    if roughness < CLEAR { return FIREFLY; }
    return mix(FIREFLY_GLOSS, FIREFLY, smoothstep(0.1, 0.35, roughness));
}

/// The rays of this frame around a pixel.
struct Around {
    mean: vec3<f32>,
    deviation: vec3<f32>,
    count: f32,
}

/// How much better `b` agrees with the rays around the pixel than `a`, 0 to 1. With `trust`, `b` is taken
/// unless it is worse by that many times the noise.
fn better(a: vec4<f32>, b: vec4<f32>, around: Around, trust: f32) -> f32 {
    let now = luma(around.mean);
    let noise = sqrt(max(max(a.a, b.a), luma(around.deviation) * luma(around.deviation)) / 25.0);
    let gain = abs(luma(a.rgb) - now) - abs(luma(b.rgb) - now);
    return smoothstep(0.0, 1.0, gain / (noise * 1.5 + 0.02 * now + 1.0e-6) + trust);
}

/// What a pixel has learnt so far: light (rgb) with the variance from ray to ray (a), and from how many
/// frames.
struct Known {
    light: vec4<f32>,
    frames: f32,
}

/// Two memories of one pixel, `share` of the second.
fn merge(a: Known, b: Known, share: f32) -> Known {
    let bright = vec2<f32>(luma(a.light.rgb), luma(b.light.rgb));
    let apart = abs(bright.x - bright.y) / max(max(bright.x, bright.y), 1.0e-6);
    let contested = smoothstep(0.1, 0.3, apart) * saturate(min(a.frames, b.frames));
    let frames = mix(a.frames, b.frames, share);
    return Known(mix(a.light, b.light, share), mix(frames, min(frames, CONTESTED_LENGTH), contested));
}

/// Pulls history towards the rays of this frame if it cannot be reconciled with them.
fn correct(known: Known, around: Around) -> Known {
    let width = max(around.deviation * BOX_NOW, vec3<f32>(sqrt(known.light.a) * BOX_THEN));
    let pulled = clamp(known.light.rgb, around.mean - width, around.mean + width);
    let before = luma(known.light.rgb);
    let after = luma(pulled);
    let moved = saturate(2.0 * abs(after - before) / max(max(after, before), 1.0e-5));
    return Known(
        vec4<f32>(pulled, known.light.a * (1.0 - 0.5 * moved)),
        mix(known.frames, min(known.frames, CORRECTED_LENGTH), moved),
    );
}

/// One new ray into a running mean (rgb) with its variance (a). A pixel with a history believes a ray
/// that is `rare` times brighter than all it knows.
fn learn(known: Known, ray: vec4<f32>, around: Around, rare: f32) -> Known {
    // Below zero: no ray for this pixel this frame.
    if ray.a < 0.0 { return known; }
    let light = sanitize(ray.rgb);
    let settled = saturate(known.frames / OWN_NOISE);
    // With the pixel's own ray among them no ray would ever stand out.
    let others = max((luma(around.mean) * around.count - luma(light)) / max(around.count - 1.0, 1.0), 0.0);
    let usual = rare * max(others, luma(known.light.rgb));
    let limit = max(mix(min(FIREFLY_NEW * others, usual), usual, settled), 1.0e-5);
    let sample = light * min(1.0, limit / max(luma(light), 1.0e-6));
    let frames = min(known.frames + 1.0, MAX_LENGTH);
    let share = 1.0 / frames;
    let difference = luma(sample) - luma(known.light.rgb);
    let own = (1.0 - share) * (known.light.a + share * difference * difference);
    let spread = min(luma(around.deviation), limit);
    let variance = mix(spread * spread, own, settled);
    return Known(vec4<f32>(mix(known.light.rgb, sample, share), min(variance, 60000.0)), frames);
}

fn summary(sum: vec3<f32>, squares: vec3<f32>, count: f32) -> Around {
    let mean = sum / max(count, 1.0);
    return Around(mean, sqrt(max(squares / max(count, 1.0) - mean * mean, vec3<f32>(0.0))), count);
}
