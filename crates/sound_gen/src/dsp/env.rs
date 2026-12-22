//! Envelopes: the loudness shape of a sound over time.

use super::SR;

/// Exponential decay with time constant `tau` seconds, `n` samples long.
pub fn decay(n: usize, tau: f32) -> Vec<f32> {
    let k = (-1.0 / (tau.max(1e-4) * SR)).exp();
    let mut v = 1.0f32;
    (0..n)
        .map(|_| {
            let out = v;
            v *= k;
            out
        })
        .collect()
}

/// Rises with time constant `attack`, then falls with `tau`. Starts at 0, peaks near 1.
pub fn attack_decay(n: usize, attack: f32, tau: f32) -> Vec<f32> {
    let slow = decay(n, tau);
    let fast = decay(n, attack);
    let mut env: Vec<f32> = slow.iter().zip(&fast).map(|(s, f)| s - f).collect();
    let peak = env.iter().cloned().fold(0.0f32, f32::max).max(1e-9);
    for x in &mut env {
        *x /= peak;
    }
    env
}

/// Multiplies a buffer by an envelope (the shorter one decides the length).
pub fn apply(buf: &mut [f32], env: &[f32]) {
    for (x, e) in buf.iter_mut().zip(env) {
        *x *= e;
    }
}

/// Straight line from `a` to `b` over `n` samples.
pub fn line(n: usize, a: f32, b: f32) -> Vec<f32> {
    (0..n)
        .map(|i| a + (b - a) * i as f32 / n.max(1) as f32)
        .collect()
}

/// Holds, then falls linearly to zero: for sounds that must stop cleanly.
pub fn gate(n: usize, hold: usize, fall: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            if i < hold {
                1.0
            } else {
                (1.0 - (i - hold) as f32 / fall.max(1) as f32).max(0.0)
            }
        })
        .collect()
}
