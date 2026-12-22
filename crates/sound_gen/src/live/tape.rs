//! Endless recordings: a loop of tape that runs at any speed, and an instrument around it for
//! everything that hisses, hums and burns.

use super::{Controls, Instrument, Record, TextureControls};
use crate::dsp::live::{Drift, Noise, Svf, between, ease};
use crate::dsp::{SR, db, lerp};
use crate::mix::Sample;
use std::sync::Arc;

/// A recording whose end fits its start, with a reading head on it.
#[derive(Clone, Debug)]
pub struct Reel {
    sample: Arc<Sample>,
    at: f64,
    /// Steps per output sample at normal speed.
    pace: f64,
}

impl Reel {
    /// `start` says where on the loop the head stands, 0..1, so that two of a kind are never in step.
    pub fn new(sample: Arc<Sample>, start: f32) -> Self {
        let at = f64::from(start.clamp(0.0, 0.999)) * sample.frames() as f64;
        let pace = f64::from(sample.rate / SR);
        Self { sample, at, pace }
    }

    /// The next sample, left and right, with the tape running at `speed` (1 = as recorded).
    pub fn tick(&mut self, speed: f32) -> (f32, f32) {
        let frames = self.sample.frames();
        if frames < 4 {
            return (0.0, 0.0);
        }
        let k = self.at as usize;
        let f = (self.at - k as f64) as f32;
        let wrap = |i: usize| if i >= frames { i - frames } else { i };
        let taps = [wrap(k + frames - 1), wrap(k), wrap(k + 1), wrap(k + 2)];
        let data = &self.sample.data;
        let gain = self.sample.gain;
        let read = |stride: usize, ear: usize| {
            let [a, b, c, d] = taps.map(|t| f32::from(data[t * stride + ear]));
            gain * between(a, b, c, d, f)
        };
        let out = if self.sample.stereo {
            (read(2, 0), read(2, 1))
        } else {
            let y = read(1, 0);
            (y, y)
        };
        self.at += self.pace * f64::from(speed.clamp(0.0, 4.0));
        if self.at >= frames as f64 {
            self.at %= frames as f64;
        }
        out
    }
}

/// How a texture uses its recording.
#[derive(Clone, Copy, Debug)]
pub struct TapeSpec {
    /// Name in the library.
    pub name: &'static str,
    /// Loudness at full intensity, dB.
    pub level: f32,
    /// How far the speed of the tape follows the pitch knob, 0..1.
    pub follow: f32,
}

/// A texture played from a recording.
pub struct LoopTape {
    spec: TapeSpec,
    reel: Reel,
    target: TextureControls,
    now: TextureControls,
    fresh: bool,
    tone: [Svf; 2],
    drift: Drift,
    gain: f32,
}

impl LoopTape {
    pub fn new(spec: TapeSpec, record: &Record, seed: u32) -> Self {
        let rest = TextureControls {
            intensity: 0.0,
            pitch: 1.0,
        };
        Self {
            spec,
            reel: Reel::new(record.sample.clone(), Noise::new(seed).unit()),
            target: rest,
            now: rest,
            fresh: true,
            tone: [Svf::new(9000.0, 0.6); 2],
            drift: Drift::new(seed ^ 0x5d),
            gain: 0.0,
        }
    }
}

impl Instrument for LoopTape {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Texture(c) = controls {
            if self.fresh {
                self.now = *c;
                self.fresh = false;
            }
            self.target = *c;
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let n = mid.len();
        let a = ease(0.035, n);
        self.now.intensity += (self.target.intensity - self.now.intensity) * a;
        self.now.pitch += (self.target.pitch - self.now.pitch) * a;
        let strength = self.now.intensity.clamp(0.0, 1.3);
        // Weak is not only quieter but duller, and nothing alive keeps its pitch exactly.
        for tone in &mut self.tone {
            tone.tune(lerp(900.0, 17_000.0, strength.min(1.0).powf(0.8)), 0.6);
        }
        let speed = (1.0 + (self.now.pitch - 1.0) * self.spec.follow).max(0.05)
            * (1.0 + 0.012 * self.drift.advance(1.3, n));
        let loud = db(self.spec.level) * strength.powf(1.2);
        let step = (loud - self.gain) / n as f32;
        let [tone_mid, tone_side] = &mut self.tone;
        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            let (l, r) = self.reel.tick(speed);
            self.gain += step;
            *m = tone_mid.low(0.5 * (l + r)) * self.gain;
            *s = tone_side.low(0.5 * (l - r)) * self.gain;
        }
        tone_mid.settle();
        tone_side.settle();
    }
}
