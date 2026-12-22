//! The house and the garden: birds, the clock, a pipe in the wall.

use super::kit::*;
use crate::dsp::buf::{Buf, add, silence};
use crate::dsp::filter::lowpass;
use crate::dsp::rng::Rng;
use crate::dsp::{SR, TAU, secs};

/// One whistled syllable: pitch from, over the middle, to, in Hz.
fn syllable(out: &mut [f32], at: f32, pitch: [f32; 3], seconds: f32, gain: f32, rough: f32) {
    let n = secs(seconds);
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().skip(secs(at)).take(n).enumerate() {
        let t = i as f32 / n as f32;
        let hz = if t < 0.5 {
            pitch[0] + (pitch[1] - pitch[0]) * t * 2.0
        } else {
            pitch[1] + (pitch[2] - pitch[1]) * (t - 0.5) * 2.0
        };
        let trill = 1.0 + rough * (TAU * 48.0 * i as f32 / SR).sin();
        phase += TAU * hz * trill / SR;
        let swell = (t * std::f32::consts::PI).sin().powf(0.7);
        *x += gain * swell * (phase.sin() + 0.08 * (2.0 * phase).sin());
    }
}

/// A garden bird sings one phrase. Three singers, never the same phrase.
pub fn bird(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(2.6));
    let mut t = 0.05;
    match rng.index(3) {
        // Two notes, over and over, like a squeaky pump.
        0 => {
            let high = rng.range(4300.0, 5200.0);
            let low = high * rng.range(0.70, 0.80);
            for _ in 0..rng.index(3) + 3 {
                syllable(&mut out, t, [high, high * 1.03, high], 0.11, 0.7, 0.0);
                syllable(
                    &mut out,
                    t + 0.15,
                    [low, low * 1.02, low * 0.99],
                    0.14,
                    0.8,
                    0.0,
                );
                t += 0.36;
            }
        }
        // A chatter of short chirps.
        1 => {
            let base = rng.range(3300.0, 4300.0);
            for _ in 0..rng.index(5) + 6 {
                let p = base * rng.range(0.85, 1.25);
                syllable(&mut out, t, [p * 0.8, p * 1.25, p * 0.9], 0.055, 0.6, 0.02);
                t += rng.range(0.09, 0.22);
            }
        }
        // Slow flutes, each phrase ending in a scribble.
        _ => {
            let base = rng.range(1900.0, 2500.0);
            for _ in 0..rng.index(2) + 3 {
                let a = base * rng.range(0.8, 1.2);
                let b = base * rng.range(0.8, 1.3);
                let long = rng.range(0.16, 0.30);
                syllable(&mut out, t, [a, (a + b) * 0.5, b], long, 0.8, 0.003);
                t += long + rng.range(0.04, 0.10);
            }
            for _ in 0..5 {
                let p = rng.range(4200.0, 6200.0);
                syllable(&mut out, t, [p, p * 1.15, p * 0.8], 0.035, 0.25, 0.0);
                t += 0.045;
            }
        }
    }
    out
}

/// A pigeon on the roof.
pub fn pigeon(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(3.0));
    let base = rng.range(430.0, 480.0);
    let mut t = 0.05;
    for (length, pitch, gap) in [(0.22, 1.0, 0.08), (0.55, 1.09, 0.10), (0.34, 1.0, 0.16)]
        .into_iter()
        .chain([(0.22, 0.98, 0.10), (0.26, 0.96, 0.20)])
    {
        let hz = base * pitch;
        syllable(
            &mut out,
            t,
            [hz * 0.94, hz * 1.02, hz * 0.96],
            length,
            0.9,
            0.012,
        );
        t += length + gap;
    }
    lowpass(&mut out, 1200.0);
    out
}

pub fn clock_tick(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(0.09));
    for (at, gain) in [(0.0, 1.0), (0.0065, 0.55), (0.016, 0.30)] {
        let tick = strike(rng, DIE_CAST, 0.36, 0.95, 0.03);
        add(&mut out, &tick, secs(at), gain);
        let case = strike(rng, PLASTIC, 0.8, 0.6, 0.03);
        add(&mut out, &case, secs(at), gain * 0.5);
    }
    out
}

/// Water pipes in the wall, or somebody downstairs.
pub fn house_knock(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.4));
    let mut t = 0.05;
    for _ in 0..rng.index(3) + 1 {
        let size = rng.range(1.6, 2.4);
        let knock = strike(rng, BOARD, size, 0.4, 0.5);
        add(&mut out, &knock, secs(t), rng.range(0.6, 1.0));
        t += rng.range(0.18, 0.42);
    }
    lowpass(&mut out, 420.0);
    out
}

/// A floorboard or a door hinge gives way in little jerks.
pub fn house_creak(rng: &mut Rng) -> Buf {
    let seconds = rng.range(0.7, 1.3);
    let mut out = silence(secs(seconds + 0.2));
    let mut t = 0.0;
    let hz = rng.range(340.0, 520.0);
    while t < seconds {
        let u = t / seconds;
        let pull = (u * std::f32::consts::PI).sin();
        let pitch = hz * (1.0 + 0.35 * pull);
        ring(&mut out, secs(t), pitch, 0.006, 0.7 * pull);
        ring(&mut out, secs(t), pitch * 2.31, 0.004, 0.5 * pull);
        ring(&mut out, secs(t), pitch * 4.1, 0.002, 0.25 * pull);
        t += rng.range(0.010, 0.016) / (0.35 + pull);
    }
    lowpass(&mut out, 1800.0);
    out
}

/// The dog next door, two gardens away.
pub fn dog(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.6));
    let mut t = 0.05;
    for _ in 0..rng.index(2) + 2 {
        let base = rng.range(300.0, 340.0);
        let mut phase = 0.0f32;
        for (i, x) in out.iter_mut().skip(secs(t)).take(secs(0.16)).enumerate() {
            let u = i as f32 / secs(0.16) as f32;
            let hz = base * (1.0 + 0.9 * (u * std::f32::consts::PI).sin());
            phase += TAU * hz / SR;
            let throat = (2.5 * phase.sin()).tanh() + 0.4 * (2.0 * phase).sin();
            *x += throat * (u * std::f32::consts::PI).sin() * (1.0 + 0.3 * rng.signed());
        }
        t += rng.range(0.30, 0.48);
    }
    lowpass(&mut out, 1400.0);
    out
}
