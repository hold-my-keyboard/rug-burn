//! Building blocks of the short sounds: struck bodies, blasts, crunches, bubbles, whooshes, bells.

use crate::dsp::buf::{Buf, add, saturate, scale, silence, white};
use crate::dsp::env::{apply, attack_decay, decay};
use crate::dsp::filter::{bandpass, bandpass_sweep, highpass, lowpass_sweep};
use crate::dsp::rng::Rng;
use crate::dsp::{SR, TAU, clamp01, lerp, secs};

/// The notes a body rings with when it is struck: Hz, seconds to fall to a third, loudness.
pub type Body = &'static [(f32, f32, f32)];

/// Cast metal the size of a toy car: many short notes, no clear pitch.
pub const DIE_CAST: Body = &[
    (610.0, 0.030, 0.7),
    (985.0, 0.042, 0.9),
    (1420.0, 0.036, 1.0),
    (1890.0, 0.030, 0.8),
    (2610.0, 0.026, 0.8),
    (3380.0, 0.021, 0.6),
    (4470.0, 0.016, 0.5),
    (5900.0, 0.012, 0.35),
    (7700.0, 0.009, 0.2),
];
/// Sheet steel: longer and lower, wobbly.
pub const STEEL: Body = &[
    (148.0, 0.10, 0.9),
    (262.0, 0.12, 0.8),
    (417.0, 0.14, 0.9),
    (655.0, 0.13, 0.7),
    (1010.0, 0.12, 0.6),
    (1530.0, 0.10, 0.5),
    (2240.0, 0.08, 0.4),
    (3150.0, 0.06, 0.3),
    (4600.0, 0.04, 0.2),
];
/// A saw blade: a thin disc that sings.
pub const BLADE: Body = &[
    (1170.0, 0.42, 0.6),
    (2010.0, 0.36, 0.9),
    (3090.0, 0.30, 1.0),
    (4380.0, 0.22, 0.8),
    (5930.0, 0.16, 0.6),
    (7750.0, 0.10, 0.4),
];
/// A hardwood block. The upper notes are those of a free bar.
pub const WOOD: Body = &[
    (520.0, 0.020, 1.0),
    (1433.0, 0.010, 0.55),
    (2810.0, 0.006, 0.35),
    (4645.0, 0.004, 0.15),
];
/// Floorboards and furniture: hollow, low.
pub const BOARD: Body = &[
    (92.0, 0.050, 1.0),
    (163.0, 0.040, 0.9),
    (271.0, 0.028, 0.6),
    (455.0, 0.018, 0.4),
    (820.0, 0.010, 0.2),
];
/// Hard toy plastic.
pub const PLASTIC: Body = &[
    (430.0, 0.012, 0.9),
    (870.0, 0.010, 1.0),
    (1510.0, 0.008, 0.8),
    (2430.0, 0.006, 0.6),
    (3900.0, 0.004, 0.35),
];
pub const GLASS: Body = &[
    (2350.0, 0.055, 0.6),
    (4120.0, 0.045, 1.0),
    (6380.0, 0.032, 0.8),
    (9100.0, 0.020, 0.5),
    (12200.0, 0.012, 0.3),
];
/// An empty drink can.
pub const TIN: Body = &[
    (690.0, 0.050, 0.8),
    (1130.0, 0.065, 1.0),
    (1720.0, 0.055, 0.8),
    (2540.0, 0.045, 0.7),
    (3610.0, 0.030, 0.5),
    (5200.0, 0.018, 0.3),
];
/// A cardboard box.
pub const BOX: Body = &[
    (128.0, 0.030, 1.0),
    (214.0, 0.022, 0.9),
    (372.0, 0.014, 0.6),
    (690.0, 0.008, 0.3),
];
/// Metal rods struck by little hammers: a toy piano. The notes of a rod fixed at one end.
pub const TOY_PIANO: Body = &[
    (1.0, 0.42, 1.0),
    (2.0, 0.20, 0.18),
    (6.267, 0.055, 0.30),
    (17.55, 0.015, 0.10),
];

/// Strikes a body once. `size` 2 is twice as big (an octave lower, rings longer); `hard` is the
/// striker, 0 a finger, 1 a steel ball.
pub fn strike(rng: &mut Rng, body: Body, size: f32, hard: f32, seconds: f32) -> Buf {
    let mut out = silence(secs(seconds));
    let cut = lerp(700.0, 11_000.0, hard * hard);
    for (hz, tau, gain) in body {
        let hz = hz / size * rng.range(0.965, 1.035);
        let tau = tau * size.sqrt() * rng.range(0.85, 1.2);
        let gain = gain * rng.range(0.65, 1.1) / (1.0 + (hz / cut).powi(2));
        ring(&mut out, 0, hz, tau, gain);
    }
    out
}

/// Adds one decaying tone starting at sample `at`.
pub fn ring(out: &mut [f32], at: usize, hz: f32, tau: f32, gain: f32) {
    if hz > 20_000.0 || at >= out.len() {
        return;
    }
    let fall = (-1.0 / (tau * SR)).exp();
    let step = TAU * hz / SR;
    let mut level = gain;
    for (i, x) in out[at..].iter_mut().take(secs(tau * 8.0)).enumerate() {
        *x += level * (step * i as f32).sin();
        level *= fall;
    }
}

/// A tone that falls (or rises) from one pitch to another: the body of drums and blasts.
pub fn thump(from: f32, to: f32, slide: f32, tau: f32, seconds: f32) -> Buf {
    let mut phase = 0.0f32;
    (0..secs(seconds))
        .map(|i| {
            let t = i as f32 / SR;
            let hz = to + (from - to) * (-t / slide).exp();
            phase += TAU * hz / SR;
            let attack = clamp01(t / 0.0015);
            phase.sin() * attack * (-t / tau).exp()
        })
        .collect()
}

/// A short burst of coloured noise.
pub fn puff(rng: &mut Rng, hz: f32, q: f32, attack: f32, tau: f32, seconds: f32) -> Buf {
    let mut out = white(secs(seconds), rng);
    bandpass(&mut out, hz, q);
    let env = attack_decay(out.len(), attack, tau);
    apply(&mut out, &env);
    out
}

/// Noise that starts bright and gets dull while it dies: every explosion and gunshot.
pub fn blast(rng: &mut Rng, bright: f32, dull: f32, slide: f32, tau: f32, seconds: f32) -> Buf {
    let mut out = white(secs(seconds), rng);
    lowpass_sweep(&mut out, 0.7, |i| {
        dull + (bright - dull) * (-(i as f32) / (slide * SR)).exp()
    });
    let env = decay(out.len(), tau);
    apply(&mut out, &env);
    out
}

/// Air pushed aside: a band of noise whose pitch follows a curve and swells in the middle.
pub fn whoosh(rng: &mut Rng, from: f32, to: f32, q: f32, peak_at: f32, seconds: f32) -> Buf {
    let n = secs(seconds);
    let mut out = white(n, rng);
    bandpass_sweep(&mut out, q, |i| {
        from * (to / from).powf(i as f32 / n as f32)
    });
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        let swell = if t < peak_at {
            (t / peak_at).powi(2)
        } else {
            (1.0 - (t - peak_at) / (1.0 - peak_at)).powi(2)
        };
        *x *= swell;
    }
    out
}

/// Things that break, crumple or fall in a heap: many small strikes, dense at first, then thinning
/// out. `density` is hits per second at the start.
pub fn crumble(
    rng: &mut Rng,
    body: Body,
    size: (f32, f32),
    density: f32,
    thinning: f32,
    seconds: f32,
) -> Buf {
    let n = secs(seconds);
    let mut out = silence(n);
    let mut t = 0.0f32;
    while t < seconds {
        let left = (-t / thinning).exp();
        let bit_size = size.0 * (size.1 / size.0).powf(rng.f32());
        let bit = strike(rng, body, bit_size, 0.5, 0.12);
        add(
            &mut out,
            &bit,
            secs(t),
            left * (0.25 + 0.75 * rng.f32().powi(2)),
        );
        t += rng.range(0.3, 1.7) / (density * left).max(3.0);
    }
    out
}

/// Tiny random clicks through a filter: sparks, crackle, paper, dry leaves.
pub fn crackle(rng: &mut Rng, hz: f32, q: f32, density: f32, tau: f32, seconds: f32) -> Buf {
    let n = secs(seconds);
    let mut out = silence(n);
    for (i, x) in out.iter_mut().enumerate() {
        let left = (-(i as f32) / (tau * SR)).exp();
        if rng.chance(density * left / SR) {
            *x = rng.signed() * (0.3 + 0.7 * left);
        }
    }
    bandpass(&mut out, hz, q);
    out
}

/// A bubble: a short tone that rises while it closes.
pub fn bubble(out: &mut [f32], at: f32, hz: f32, rise: f32, tau: f32, gain: f32) {
    let start = secs(at);
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().skip(start).take(secs(tau * 7.0)).enumerate() {
        let t = i as f32 / SR;
        phase += TAU * hz * (1.0 + rise * t / tau) / SR;
        *x += gain * phase.sin() * (-t / tau).exp() * clamp01(t / 0.002);
    }
}

/// A clean electronic tone with soft ends. `square` adds the hollow colour of a cheap beeper.
pub fn beep(hz: f32, seconds: f32, square: f32) -> Buf {
    let n = secs(seconds);
    let edge = secs(0.003).min(n / 2).max(1);
    (0..n)
        .map(|i| {
            let p = TAU * hz * i as f32 / SR;
            let tone = p.sin() + square * ((3.0 * p).sin() / 3.0 + (5.0 * p).sin() / 5.0);
            let ends = (i.min(n - 1 - i) as f32 / edge as f32).min(1.0);
            tone * ends
        })
        .collect()
}

/// One note of the toy piano.
pub fn toy_note(rng: &mut Rng, hz: f32, seconds: f32) -> Buf {
    let mut out = silence(secs(seconds));
    for (ratio, tau, gain) in TOY_PIANO {
        let tau = tau * (880.0 / hz).powf(0.35);
        ring(
            &mut out,
            0,
            hz * ratio * rng.range(0.998, 1.002),
            tau,
            *gain,
        );
    }
    // The hammer on the rod and the wooden box around it.
    let knock = strike(rng, WOOD, 1.3, 0.7, 0.05);
    add(&mut out, &knock, 0, 0.10);
    out
}

/// Lays sounds on top of each other: start in seconds, loudness, sound.
pub fn layers(seconds: f32, parts: &[(f32, f32, Buf)]) -> Buf {
    let mut out = silence(secs(seconds));
    for (at, gain, part) in parts {
        add(&mut out, part, secs(*at), *gain);
    }
    out
}

/// Brings a sound to full scale and bends its peaks: loud things overload the ear.
pub fn overload(mut buf: Buf, drive: f32) -> Buf {
    let peak = buf.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    scale(&mut buf, 1.0 / peak);
    saturate(&mut buf, drive);
    buf
}

pub fn above(mut buf: Buf, hz: f32) -> Buf {
    highpass(&mut buf, hz);
    buf
}
