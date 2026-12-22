//! One general instrument for everything that hisses, hums, roars or rolls: noise bands, tones and
//! small hits, all described by a table row in [`textures`](super::textures).

use super::{Controls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, ease, sine, soft};
use crate::dsp::{SR, lerp, smoothstep};

/// A band of noise.
#[derive(Clone, Copy, Debug)]
pub struct Hiss {
    pub hz: f32,
    pub q: f32,
    pub gain: f32,
    /// How far the centre follows the pitch knob, 0..1.
    pub follow: f32,
    /// Loudness grows with intensity to this power.
    pub power: f32,
}

/// A steady tone.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub hz: f32,
    pub gain: f32,
    pub follow: f32,
    pub power: f32,
    /// Something turning: how often per second it swells, and how deep. Follows the pitch.
    pub spin: (f32, f32),
}

/// Many small hits.
#[derive(Clone, Copy, Debug)]
pub struct Grains {
    /// Hits per second at pitch 1 and full intensity.
    pub rate: f32,
    /// Regular like a ratchet, or random like a crackling fire.
    pub regular: bool,
    pub gain: f32,
    /// What is hit: Hz, seconds, loudness.
    pub modes: [(f32, f32, f32); 3],
}

#[derive(Debug)]
pub struct TextureSpec {
    pub hiss: &'static [Hiss],
    pub tones: &'static [Tone],
    pub grains: Option<Grains>,
    /// Unsteadiness: changes per second and depth.
    pub flutter: (f32, f32),
    /// Seconds to follow the knobs.
    pub lag: f32,
    pub grit: f32,
    /// How different left and right are, 0..1.
    pub width: f32,
    pub level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureControls {
    pub intensity: f32,
    /// Speed ratio of everything that turns, 1 = as in the table.
    pub pitch: f32,
}

const MOST_BANDS: usize = 4;
const MOST_TONES: usize = 6;

pub struct Texture {
    spec: &'static TextureSpec,
    target: TextureControls,
    now: TextureControls,
    fresh: bool,
    noise: Noise,
    drift: [Drift; 2],
    bands: [Svf; MOST_BANDS],
    wide: Svf,
    phases: [f32; MOST_TONES],
    spins: [f32; MOST_TONES],
    modes: [Mode; 3],
    beat: f32,
    gain: f32,
}

impl Texture {
    pub fn new(spec: &'static TextureSpec, seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        let modes = spec.grains.map_or([Mode::default(); 3], |g| {
            g.modes
                .map(|(hz, tau, _)| Mode::new(hz * lerp(0.96, 1.04, noise.unit()), tau))
        });
        Self {
            spec,
            target: TextureControls {
                intensity: 0.0,
                pitch: 1.0,
            },
            now: TextureControls {
                intensity: 0.0,
                pitch: 1.0,
            },
            fresh: true,
            drift: [Drift::new(seed ^ 0x71), Drift::new(seed ^ 0x72)],
            bands: [Svf::new(1000.0, 0.7); MOST_BANDS],
            wide: Svf::new(1000.0, 0.6),
            phases: std::array::from_fn(|_| noise.unit()),
            spins: std::array::from_fn(|_| noise.unit()),
            modes,
            beat: noise.unit(),
            gain: 0.0,
            noise,
        }
    }
}

impl Instrument for Texture {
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
        let spec = self.spec;
        let n = mid.len();
        let a = ease(spec.lag, n);
        self.now.intensity += (self.target.intensity - self.now.intensity) * a;
        self.now.pitch += (self.target.pitch - self.now.pitch) * a;
        let TextureControls { intensity, pitch } = self.now;
        let intensity = intensity.clamp(0.0, 1.5);
        let follow = |hz: f32, share: f32| hz * (1.0 + (pitch - 1.0) * share).max(0.02);

        let mut hiss = [0.0f32; MOST_BANDS];
        for ((band, spec), gain) in self.bands.iter_mut().zip(spec.hiss).zip(&mut hiss) {
            band.tune(follow(spec.hz, spec.follow), spec.q);
            *gain = spec.gain * intensity.powf(spec.power);
        }
        let used = spec.hiss.len().min(MOST_BANDS);
        if let Some(first) = spec.hiss.first() {
            self.wide.tune(follow(first.hz, first.follow) * 1.3, 0.6);
        }
        let mut tones = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); MOST_TONES];
        for (plan, t) in tones.iter_mut().zip(spec.tones) {
            let hz = follow(t.hz, t.follow);
            let audible = 1.0 - smoothstep(14_000.0, 19_000.0, hz);
            *plan = (
                hz / SR,
                t.gain * intensity.powf(t.power) * audible,
                t.spin.0 * pitch / SR,
                t.spin.1,
            );
        }
        let used_tones = spec.tones.len().min(MOST_TONES);
        let (rate, hit) = spec.grains.map_or((0.0, 0.0), |g| {
            (g.rate * pitch * intensity.min(1.0) / SR, g.gain * intensity)
        });
        let flutter = 1.0
            + spec.flutter.1
                * (0.7 * self.drift[0].advance(spec.flutter.0, n)
                    + 0.3 * self.drift[1].advance(spec.flutter.0 * 2.7, n));
        let loud = spec.level * flutter.max(0.0) * smoothstep(0.0, 0.02, intensity);
        let gain_step = (loud - self.gain) / n as f32;
        let drive = 1.0 + spec.grit * intensity;

        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            let white = self.noise.white();
            let mut y = 0.0;
            for (band, gain) in self.bands[..used].iter_mut().zip(hiss) {
                y += gain * band.band(white);
            }
            for (((step, gain, spin, depth), phase), turn) in tones[..used_tones]
                .iter()
                .zip(&mut self.phases)
                .zip(&mut self.spins)
            {
                *phase = (*phase + step).fract();
                *turn = (*turn + spin).fract();
                y += gain * sine(*phase) * (1.0 + depth * sine(*turn));
            }
            if let Some(grains) = &spec.grains {
                let struck = if grains.regular {
                    self.beat += rate;
                    let struck = self.beat >= 1.0;
                    self.beat -= if struck { 1.0 } else { 0.0 };
                    struck
                } else {
                    self.noise.chance(rate)
                };
                let kick = if struck {
                    hit * (0.45 + 0.55 * self.noise.unit())
                } else {
                    0.0
                };
                for (mode, (_, _, gain)) in self.modes.iter_mut().zip(grains.modes) {
                    y += gain * mode.tick(kick);
                }
            }
            if spec.grit > 0.0 {
                y = soft(y * drive) / drive.sqrt();
            }
            self.gain += gain_step;
            *m = y * self.gain;
            *s = if spec.width > 0.0 {
                spec.width * hiss[0] * self.wide.band(self.noise.white()) * self.gain
            } else {
                0.0
            };
        }
        for filter in self.bands.iter_mut().chain([&mut self.wide]) {
            filter.settle();
        }
        for mode in &mut self.modes {
            mode.settle();
        }
    }
}
