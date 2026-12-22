//! Building blocks that run on the audio thread: no allocation while they play, cheap per sample.
//!
//! Filters and resonators are tuned once per block; everything runs at [`SR`].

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

/// Sine of a phase given in turns (0..1 is one period). Good to about -60 dB, which is far below the
/// noise every one of our machines makes.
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

/// One ringing mode of a solid body, set off by hits.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    c1: f32,
    c2: f32,
    y1: f32,
    y2: f32,
    norm: f32,
}

impl Mode {
    /// `tau` is the time in seconds for the ring to fall to a third.
    pub fn new(hz: f32, tau: f32) -> Self {
        let mut mode = Self::default();
        mode.tune(hz, tau);
        mode
    }

    pub fn tune(&mut self, hz: f32, tau: f32) {
        let w = std::f32::consts::TAU * hz.clamp(10.0, SR * 0.45) / SR;
        let r = fall(tau);
        self.c1 = 2.0 * r * w.cos();
        self.c2 = -r * r;
        // A unit impulse rings with peak 1.
        self.norm = w.sin();
    }

    pub fn tick(&mut self, x: f32) -> f32 {
        let y = x * self.norm + self.c1 * self.y1 + self.c2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    pub fn settle(&mut self) {
        if self.y1.abs() + self.y2.abs() < 1e-9 {
            self.y1 = 0.0;
            self.y2 = 0.0;
        }
    }
}

/// A pipe, closed where the sound goes in and open at the far end: exhausts, intakes, mortar tubes.
///
/// The open end sends most of the lows back upside down and lets the highs out, so a pulse rings at
/// the odd multiples of a quarter wave, like in a real exhaust.
#[derive(Clone, Debug)]
pub struct Tube {
    line: Vec<f32>,
    write: usize,
    delay: f32,
    reflect: f32,
    damp: f32,
    state: f32,
    /// Samples a wave of strength 1 gains on its way: see [`Tube::steepened`].
    steep: f32,
    lead: f32,
}

/// Speed of sound in hot exhaust gas is higher than in air; pipes are given in metres of real-size
/// cars, because the toys are meant to sound like full-size ones.
const GAS_SOUND_SPEED: f32 = 440.0;

impl Tube {
    pub fn new(metres: f32, reflect: f32, damping_hz: f32) -> Self {
        let delay = (2.0 * metres / GAS_SOUND_SPEED * SR).max(4.0);
        Self {
            line: vec![0.0; (delay as usize * 3 / 2 + 4).next_power_of_two()],
            write: 0,
            delay,
            reflect,
            damp: 1.0 - (-std::f32::consts::TAU * damping_hz / SR).exp(),
            state: 0.0,
            steep: 0.0,
            lead: 0.0,
        }
    }

    /// Strong waves run faster where the pressure is high, so on a long way their front gets steep.
    /// That is why an engine under load is not only louder but rasps, and a trumpet turns brassy.
    pub fn steepened(mut self, samples: f32) -> Self {
        self.steep = samples.min(0.5 * self.delay);
        self
    }

    /// Feeds one sample in at the closed end, returns what leaves the open end.
    pub fn tick(&mut self, x: f32) -> f32 {
        let mask = self.line.len() - 1;
        let delay = self.delay - self.lead;
        let whole = delay as usize;
        let part = delay - whole as f32;
        let a = self.line[(self.write + self.line.len() - whole) & mask];
        let b = self.line[(self.write + self.line.len() - whole - 1) & mask];
        let arriving = a + (b - a) * part;
        self.lead = self.steep * arriving.clamp(-1.0, 1.0);
        self.state += self.damp * (arriving - self.state);
        let back = -self.reflect * self.state;
        self.line[self.write] = x + back + 1e-20;
        self.write = (self.write + 1) & mask;
        arriving + back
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
    use crate::dsp::buf::rms;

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
    fn a_struck_mode_rings_at_its_pitch_with_peak_one() {
        let mut mode = Mode::new(440.0, 0.1);
        let ring: Vec<f32> = (0..9600)
            .map(|i| mode.tick(if i == 0 { 1.0 } else { 0.0 }))
            .collect();
        let peak = ring.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((0.85..1.05).contains(&peak), "peak {peak}");
        let crossings = ring
            .windows(2)
            .take(4800)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        assert!((42..=46).contains(&crossings), "{crossings} cycles");
    }

    #[test]
    fn a_tube_rings_at_a_quarter_wave_and_not_at_its_double() {
        let mut tube = Tube::new(1.0, 0.9, 5000.0);
        let ring: Vec<f32> = (0..24_000)
            .map(|i| tube.tick(if i == 0 { 1.0 } else { 0.0 }))
            .collect();
        let power = |hz: f32| {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, x) in ring.iter().enumerate() {
                let phase = std::f32::consts::TAU * hz * i as f32 / SR;
                re += x * phase.cos();
                im += x * phase.sin();
            }
            re * re + im * im
        };
        assert!(power(110.0) > 6.0 * power(220.0));
        assert!(power(330.0) > 4.0 * power(220.0));
    }

    #[test]
    fn a_strong_wave_leaves_a_long_tube_brighter() {
        let highs = |strength: f32| {
            let mut tube = Tube::new(2.5, 0.0, 20_000.0).steepened(12.0);
            let out: Vec<f32> = (0..9600)
                .map(|i| tube.tick(strength * sine(i as f32 * 150.0 / SR)))
                .collect();
            let bends: Vec<f32> = out.windows(2).map(|w| w[1] - w[0]).collect();
            bends.iter().fold(0.0f32, |m, x| m.max(x.abs())) / strength
        };
        assert!(highs(1.0) > 1.15 * highs(0.1));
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
