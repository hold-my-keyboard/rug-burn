// Random numbers. The first decisions of a pixel take blue noise, which spreads the error evenly over
// neighbouring pixels and frames, so a denoiser gets rid of it with a small blur. Everything after
// that is plain white noise from `scene/random.wesl`.

import package::realtime::bindings::{blue_noise_texture, constants};
import package::scene::random::{hash, random_3};

/// Size of Bevy's spatio-temporal blue noise texture.
const NOISE_SIZE = 128u;
const NOISE_FRAMES = 32u;

/// A start value for white noise, different for every index and frame.
fn seed(index: u32) -> u32 {
    return hash(index ^ hash(constants.frame));
}

/// Three numbers for one decision of a pixel. Each `decision` gets a noise of its own.
fn blue_noise(pixel: vec2<u32>, decision: u32, state: ptr<function, u32>) -> vec3<f32> {
    // The texture repeats after 32 frames; then it is shifted somewhere else.
    let shift = hash(decision * 7919u + constants.frame / NOISE_FRAMES);
    let at = (pixel + vec2(shift & 0xffffu, shift >> 16u)) % NOISE_SIZE;
    let noise = textureLoad(blue_noise_texture, at, constants.frame % NOISE_FRAMES, 0).rgb;
    // It has 256 steps, white noise fills the gaps between them.
    return min((noise * 255.0 + random_3(state)) / 256.0, vec3(0.9999999));
}
