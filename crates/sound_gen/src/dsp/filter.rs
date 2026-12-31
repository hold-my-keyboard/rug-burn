//! Filters for whole recordings. State is kept in `f64` so low cutoffs stay clean.

use super::SR;

/// Second-order section (RBJ cookbook shapes).
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn from(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// `(cos w0, alpha)` of the cookbook formulas.
    fn terms(fc: f32, q: f32) -> (f64, f64) {
        let fc = f64::from(fc).clamp(5.0, f64::from(SR) * 0.49);
        let w0 = std::f64::consts::TAU * fc / f64::from(SR);
        (w0.cos(), w0.sin() / (2.0 * f64::from(q.max(0.05))))
    }

    pub fn lowpass(fc: f32, q: f32) -> Self {
        let (c, alpha) = Self::terms(fc, q);
        Self::from(
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            [1.0 + alpha, -2.0 * c, 1.0 - alpha],
        )
    }

    pub fn low_shelf(fc: f32, gain_db: f32) -> Self {
        let (c, _) = Self::terms(fc, 0.707);
        let a = 10f64.powf(f64::from(gain_db) / 40.0);
        let w0 = std::f64::consts::TAU * f64::from(fc) / f64::from(SR);
        let beta = 2.0 * a.sqrt() * (w0.sin() / (2.0 * 0.707));
        Self::from(
            [
                a * ((a + 1.0) - (a - 1.0) * c + beta),
                2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                a * ((a + 1.0) - (a - 1.0) * c - beta),
            ],
            [
                (a + 1.0) + (a - 1.0) * c + beta,
                -2.0 * ((a - 1.0) + (a + 1.0) * c),
                (a + 1.0) + (a - 1.0) * c - beta,
            ],
        )
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y as f32
    }

    pub fn run(&mut self, buf: &mut [f32]) {
        for x in buf {
            *x = self.process(*x);
        }
    }
}

/// Fourth-order (two sections) low-pass for steeper roll-off.
pub fn lowpass4(buf: &mut [f32], fc: f32) {
    Biquad::lowpass(fc, 0.54).run(buf);
    Biquad::lowpass(fc, 1.31).run(buf);
}

/// Turns the deep bass down until it is no more than `most` of the energy (a share, 0..1). A blast that
/// is nothing but bass is silent on small loudspeakers and leaves no room for anything else on big ones.
/// `endless`: the sound is a loop, its end has to fit its start afterwards too.
pub fn tame_bass(buf: &mut [f32], below: f32, most: f32, endless: bool) {
    /// Deepest cut in dB.
    const DEEPEST: f32 = -18.0;
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    let mut low = buf.to_vec();
    lowpass4(&mut low, below);
    let (low, all) = (energy(&low), energy(buf).max(1e-12));
    let rest = (all - low).max(1e-12);
    // The share after a cut by g is g low / (g low + rest).
    let wanted = most * rest / ((1.0 - most) * low.max(1e-12));
    if wanted < 1.0 {
        let cut = (10.0 * wanted.log10()).max(DEEPEST);
        let mut shelf = Biquad::low_shelf(1.3 * below, cut);
        if endless {
            // One round before, so that the filter starts the way it will end.
            shelf.run(&mut buf.to_vec());
        }
        shelf.run(buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::rms;

    fn tone(freq: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (std::f32::consts::TAU * freq * i as f32 / SR).sin())
            .collect()
    }

    #[test]
    fn lowpass_keeps_lows_and_removes_highs() {
        let mut low = tone(200.0, 9600);
        let mut high = tone(9000.0, 9600);
        lowpass4(&mut low, 1000.0);
        lowpass4(&mut high, 1000.0);
        assert!(rms(&low[2000..]) > 0.65);
        assert!(rms(&high[2000..]) < 0.02);
    }

    #[test]
    fn a_blast_loses_only_the_bass_it_has_too_much_of() {
        let share = |buf: &[f32]| {
            let mut low = buf.to_vec();
            lowpass4(&mut low, 80.0);
            (rms(&low) / rms(buf)).powi(2)
        };
        let mixed = |bass: f32| -> Vec<f32> {
            let (low, high) = (tone(45.0, 48_000), tone(700.0, 48_000));
            low.iter().zip(&high).map(|(l, h)| bass * l + h).collect()
        };
        let (mut boomy, mut fine) = (mixed(3.0), mixed(0.3));
        let before = fine.clone();
        tame_bass(&mut boomy, 80.0, 0.2, false);
        tame_bass(&mut fine, 80.0, 0.2, false);
        assert!((0.08..0.32).contains(&share(&boomy)), "{}", share(&boomy));
        assert_eq!(fine, before);
    }

    #[test]
    fn a_loop_without_its_bass_is_still_a_loop() {
        // 45 whole waves in a second, so the tone itself has no seam.
        let mut hum = tone(45.0, 48_000);
        let step = |b: &[f32]| (b[0] - b[b.len() - 1]).abs();
        let before = step(&hum);
        tame_bass(&mut hum, 80.0, 0.2, true);
        assert!(rms(&hum) < 0.3);
        assert!(step(&hum) < 1.2 * before, "{} {before}", step(&hum));
    }
}
