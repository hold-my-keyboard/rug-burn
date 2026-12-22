//! The last stage: a look-ahead peak limiter, so a pile-up of explosions can never clip.

/// Output never goes above this.
pub const CEILING: f32 = 0.92;
/// Seconds the limiter looks ahead (and so delays the sound).
const LOOKAHEAD: f32 = 0.0025;
/// Seconds for the gain to recover after a peak.
const RELEASE: f32 = 0.12;

pub struct Limiter {
    left: Vec<f32>,
    right: Vec<f32>,
    /// Gain each incoming sample needs, over the look-ahead window.
    need: Vec<f32>,
    pos: usize,
    gain: f32,
    attack: f32,
    release: f32,
    /// Deepest reduction since the last [`Limiter::take_meter`] as a gain below 1.
    deepest: f32,
    peak: f32,
}

impl Limiter {
    pub fn new(rate: f32) -> Self {
        let n = ((LOOKAHEAD * rate) as usize).max(8);
        Self {
            left: vec![0.0; n],
            right: vec![0.0; n],
            need: vec![1.0; n],
            pos: 0,
            gain: 1.0,
            attack: 1.0 - (-4.6 / n as f32).exp(),
            release: 1.0 - (-1.0 / (RELEASE * rate)).exp(),
            deepest: 1.0,
            peak: 0.0,
        }
    }

    pub fn process(&mut self, l: &mut f32, r: &mut f32) {
        let incoming = l.abs().max(r.abs());
        let need = if incoming > CEILING {
            CEILING / incoming
        } else {
            1.0
        };
        let (out_l, out_r) = (self.left[self.pos], self.right[self.pos]);
        self.left[self.pos] = *l;
        self.right[self.pos] = *r;
        self.need[self.pos] = need;
        self.pos = (self.pos + 1) % self.need.len();
        let target = self.need.iter().fold(1.0f32, |m, v| m.min(*v));
        let coefficient = if target < self.gain {
            self.attack
        } else {
            self.release
        };
        self.gain += (target - self.gain) * coefficient;
        self.deepest = self.deepest.min(self.gain);
        let (mut ol, mut or) = (out_l * self.gain, out_r * self.gain);
        // The glide can still be a few percent short of the target on the very first sample of a
        // huge peak: cut that residue instead of letting it through.
        ol = ol.clamp(-CEILING, CEILING);
        or = or.clamp(-CEILING, CEILING);
        self.peak = self.peak.max(ol.abs()).max(or.abs());
        *l = ol;
        *r = or;
    }

    /// `(peak, deepest gain)` since the last call.
    pub fn take_meter(&mut self) -> (f32, f32) {
        let meter = (self.peak, self.deepest);
        self.peak = 0.0;
        self.deepest = 1.0;
        meter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_burst_stays_under_the_ceiling_with_no_jump() {
        let mut limiter = Limiter::new(48_000.0);
        let mut out = Vec::new();
        for i in 0..9600 {
            let burst = if (2000..4000).contains(&i) { 6.0 } else { 0.2 };
            let x = burst * (i as f32 * 0.07).sin();
            let (mut l, mut r) = (x, x);
            limiter.process(&mut l, &mut r);
            out.push(l);
        }
        assert!(out.iter().all(|x| x.abs() <= CEILING + 1e-6));
        let (_, deepest) = limiter.take_meter();
        assert!(deepest < 0.3, "reduction should be deep: {deepest}");
        // Loud bursts are turned down ahead of time, not cut flat.
        let flat = out.iter().filter(|x| x.abs() >= CEILING - 1e-4).count();
        assert!(flat < 60, "{flat} samples were cut");
    }

    #[test]
    fn quiet_audio_passes_unchanged_apart_from_the_delay() {
        let mut limiter = Limiter::new(48_000.0);
        let delay = limiter.need.len();
        let input: Vec<f32> = (0..2000).map(|i| 0.3 * (i as f32 * 0.05).sin()).collect();
        let mut out = Vec::new();
        for x in &input {
            let (mut l, mut r) = (*x, *x);
            limiter.process(&mut l, &mut r);
            out.push(l);
        }
        for i in delay..input.len() {
            assert!((out[i] - input[i - delay]).abs() < 1e-6);
        }
    }
}
