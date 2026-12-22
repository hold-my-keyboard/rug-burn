//! The instruments of the toy band.

use crate::bank::kit::{thump, toy_note};
use crate::bank::signals::kazoo;
use crate::dsp::buf::{Buf, white};
use crate::dsp::filter::{bandpass, highpass, lowpass};
use crate::dsp::rng::Rng;
use crate::dsp::{SR, secs};

/// A plucked string: a burst of noise runs round a loop that swallows a little treble every time.
pub fn string(rng: &mut Rng, hz: f32, seconds: f32, soft: f32, keep: f32) -> Buf {
    let length = (SR / hz).max(4.0);
    let whole = length as usize;
    let part = length - whole as f32;
    let mut loop_: Buf = white(whole + 1, rng);
    lowpass(&mut loop_, soft);
    let n = secs(seconds + 0.12);
    let mut out = Vec::with_capacity(n);
    let mut last = 0.0;
    for i in 0..n {
        let at = i % (whole + 1);
        let next = loop_[(at + 1) % (whole + 1)];
        let y = loop_[at] * (1.0 - part) + next * part;
        loop_[at] = keep * (0.5 * y + 0.5 * last);
        last = y;
        // The finger comes down on the string at the end of the note.
        let left = seconds + 0.12 - i as f32 / SR;
        out.push(y * (left / 0.09).min(1.0));
    }
    out
}

pub fn ukulele(rng: &mut Rng, hz: f32, seconds: f32) -> Buf {
    string(rng, hz, seconds, 5200.0, 0.992)
}

pub fn bass(rng: &mut Rng, hz: f32, seconds: f32) -> Buf {
    let mut low = string(rng, hz, seconds.min(0.5), 900.0, 0.996);
    let thud = thump(hz * 1.6, hz, 0.02, 0.09, 0.2);
    for (x, t) in low.iter_mut().zip(&thud) {
        *x = 1.6 * *x + 0.35 * t;
    }
    low
}

pub fn piano(rng: &mut Rng, hz: f32, seconds: f32) -> Buf {
    toy_note(rng, hz, (seconds * 1.6).max(0.35))
}

pub fn brass(rng: &mut Rng, hz: f32, seconds: f32) -> Buf {
    let note = 69.0 + 12.0 * (hz / 440.0).log2();
    kazoo(rng, note, (seconds * 0.9).max(0.08))
}

pub fn brush(rng: &mut Rng, hz: f32, q: f32, tau: f32) -> Buf {
    let n = secs(tau * 5.0);
    let mut hiss = white(n, rng);
    bandpass(&mut hiss, hz, q);
    for (i, x) in hiss.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.004).min(1.0) * (-t / tau).exp();
    }
    hiss
}

pub fn snare(rng: &mut Rng) -> Buf {
    let mut wires = brush(rng, 3400.0, 0.5, 0.050);
    let head = thump(260.0, 185.0, 0.01, 0.030, 0.12);
    for (x, h) in wires.iter_mut().zip(&head) {
        *x += 0.7 * h;
    }
    wires
}

pub fn clap(rng: &mut Rng) -> Buf {
    let mut out = vec![0.0; secs(0.22)];
    for (at, gain) in [(0.0, 0.7), (0.011, 0.8), (0.023, 1.0)] {
        let hand = brush(rng, 1500.0, 0.9, 0.022);
        for (x, h) in out[secs(at)..].iter_mut().zip(&hand) {
            *x += gain * h;
        }
    }
    out
}

pub fn shaker(rng: &mut Rng) -> Buf {
    let mut beans = brush(rng, 7600.0, 0.7, 0.018);
    highpass(&mut beans, 4500.0);
    beans
}
