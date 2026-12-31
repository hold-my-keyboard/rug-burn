//! Building blocks that run on the audio thread: no allocation while they play, cheap per sample.
//!
//! Filters are tuned once per block; everything runs at [`SR`].

use super::SR;

/// White noise from a 32-bit xorshift: a few instructions per sample.
#[derive(Clone, Debug)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    fn bits(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in -1..1.
    pub fn white(&mut self) -> f32 {
        self.bits() as i32 as f32 / 2_147_483_648.0
    }

    /// Uniform in 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 8) as f32 / 16_777_216.0
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }
}

/// Sine of a phase given in turns (0..1 is one period). Good to about -60 dB, plenty for what it does here: it makes
/// recordings louder and quieter in time with knobs on a tyre.
pub fn sine(turns: f32) -> f32 {
    let x = turns - turns.round();
    let y = 8.0 * x - 16.0 * x * x.abs();
    y + 0.225 * (y * y.abs() - y)
}

/// Curve through four neighbouring samples, for reading between the middle two.
pub fn between(a: f32, b: f32, c: f32, d: f32, f: f32) -> f32 {
    let c1 = 0.5 * (c - a);
    let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let c3 = 0.5 * (d - a) + 1.5 * (b - c);
    ((c3 * f + c2) * f + c1) * f + b
}

/// Soft limiter that bends instead of cutting. Close to `tanh`, much cheaper.
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// Per-sample factor of an exponential decay with time constant `tau` seconds.
pub fn fall(tau: f32) -> f32 {
    (-1.0 / (tau.max(1e-5) * SR)).exp()
}

/// How far a one-pole with time constant `tau` moves towards its target in `n` samples.
pub fn ease(tau: f32, n: usize) -> f32 {
    1.0 - (-(n as f32) / (tau.max(1e-5) * SR)).exp()
}

/// State-variable filter: low, band and high-pass from one structure, safe to retune while playing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    pub fn new(hz: f32, q: f32) -> Self {
        let mut filter = Self::default();
        filter.tune(hz, q);
        filter
    }

    pub fn tune(&mut self, hz: f32, q: f32) {
        self.g = (std::f32::consts::PI * hz.clamp(8.0, SR * 0.45) / SR).tan();
        self.k = 1.0 / q.max(0.1);
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    /// `(low, band, high)`; the band output is 1 at its centre whatever the Q.
    pub fn split(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, self.k * v1, x - self.k * v1 - v2)
    }

    pub fn low(&mut self, x: f32) -> f32 {
        self.split(x).0
    }

    pub fn band(&mut self, x: f32) -> f32 {
        self.split(x).1
    }

    pub fn high(&mut self, x: f32) -> f32 {
        self.split(x).2
    }

    /// Bell equaliser: `gain` is linear at the centre.
    pub fn bell(&mut self, x: f32, gain: f32) -> f32 {
        x + (gain - 1.0) * self.split(x).1
    }

    /// Call between blocks: values too small to hear become zero, because the processor is very slow
    /// with numbers next to nothing.
    pub fn settle(&mut self) {
        settle(&mut self.ic1);
        settle(&mut self.ic2);
    }
}

/// See [`Svf::settle`].
pub fn settle(x: &mut f32) {
    if x.abs() < 1e-12 {
        *x = 0.0;
    }
}

/// Smooth random wandering in -1..1 with a given speed, for everything that should not be steady.
#[derive(Clone, Debug)]
pub struct Drift {
    noise: Noise,
    from: f32,
    to: f32,
    t: f32,
}

impl Drift {
    pub fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        let to = noise.white();
        Self {
            noise,
            from: 0.0,
            to,
            t: 0.0,
        }
    }

    /// Moves on by `n` samples at `hz` new directions per second.
    pub fn advance(&mut self, hz: f32, n: usize) -> f32 {
        self.t += hz * n as f32 / SR;
        while self.t >= 1.0 {
            self.t -= 1.0;
            self.from = self.to;
            self.to = self.noise.white();
        }
        let s = self.t * self.t * (3.0 - 2.0 * self.t);
        self.from + (self.to - self.from) * s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::rms;

    #[test]
    fn the_quick_sine_is_a_sine() {
        for i in 0..1000 {
            let turns = i as f32 * 0.0137 - 3.0;
            let real = (turns * std::f32::consts::TAU).sin();
            assert!((sine(turns) - real).abs() < 0.0025, "{turns}");
        }
    }

    #[test]
    fn the_curve_passes_through_its_points() {
        assert!((between(0.0, 1.0, 2.0, 3.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((between(0.0, 1.0, 2.0, 3.0, 0.5) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn noise_is_centred_and_fills_its_range() {
        let mut noise = Noise::new(5);
        let samples: Vec<f32> = (0..50_000).map(|_| noise.white()).collect();
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean.abs() < 0.02);
        assert!((rms(&samples) - 0.577).abs() < 0.02);
    }

    #[test]
    fn the_filter_splits_a_sum_that_adds_up_again() {
        let mut filter = Svf::new(800.0, 0.7);
        let mut noise = Noise::new(1);
        for _ in 0..500 {
            let x = noise.white();
            let (l, b, h) = filter.split(x);
            assert!((l + b + h - x).abs() < 1e-4);
        }
    }
}
