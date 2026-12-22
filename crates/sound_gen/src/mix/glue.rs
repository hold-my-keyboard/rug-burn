//! What makes twelve cars, a war and a band sound like one thing: a slow hand on the volume of the whole
//! mix, and the warmth of a desk that is driven hard.

use crate::dsp::live::{Svf, soft};
use crate::dsp::{db, to_db};

/// Level in dB around which the mix begins to be held back, and how wide that beginning is.
const FROM: f32 = -21.0;
const KNEE: f32 = 9.0;
/// Of every dB above it, this share is taken away.
const HOLD: f32 = 0.42;
/// Slow enough that the first blow of everything gets through.
const ATTACK: f32 = 0.018;
const RELEASE: f32 = 0.22;
/// What is won that way is given to everything, dB.
const GAIN: f32 = 4.0;
/// Hz below which nothing counts: a deep hit must not make the music breathe.
const BASS: f32 = 120.0;
/// The desk bends the wave towards this height.
const BEND: f32 = 1.6;

pub struct Glue {
    rate: f32,
    ears: [Svf; 2],
    /// Smoothed energy of both sides.
    energy: f32,
    gain: f32,
}

impl Glue {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            ears: [Svf::new(BASS * 48_000.0 / rate, 0.7); 2],
            energy: 0.0,
            gain: db(GAIN),
        }
    }

    /// How many dB a mix at this level is turned down.
    fn held(level: f32) -> f32 {
        let above = level - FROM;
        let over = if above <= -0.5 * KNEE {
            0.0
        } else if above < 0.5 * KNEE {
            (above + 0.5 * KNEE).powi(2) / (2.0 * KNEE)
        } else {
            above
        };
        HOLD * over
    }

    /// Works on one block of both sides.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        if n == 0 {
            return;
        }
        let mut heard = 0.0;
        for (side, ear) in [&*left, &*right].into_iter().zip(&mut self.ears) {
            heard += side.iter().map(|x| ear.high(*x).powi(2)).sum::<f32>();
            ear.settle();
        }
        let now = heard / (2 * n) as f32;
        let tau = if now > self.energy { ATTACK } else { RELEASE };
        self.energy += (now - self.energy) * (1.0 - (-(n as f32) / (tau * self.rate)).exp());
        let level = 0.5 * to_db(self.energy.max(1e-12));
        let wanted = db(GAIN - Self::held(level));
        let step = (wanted - self.gain) / n as f32;
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += step;
            *l = BEND * soft(*l * self.gain / BEND);
            *r = BEND * soft(*r * self.gain / BEND);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{SR, live::sine};

    /// Loudness in dB of a tone after a second in the desk.
    fn through(hz: f32, height: f32) -> f32 {
        let mut glue = Glue::new(SR);
        let mut turns = 0.0;
        let mut power = 0.0;
        for block in 0..750 {
            let mut left = [0.0f32; 64];
            for x in &mut left {
                turns = (turns + hz / SR) % 1.0;
                *x = height * sine(turns);
            }
            let mut right = left;
            glue.process(&mut left, &mut right);
            if block >= 600 {
                power += left.iter().map(|x| x * x).sum::<f32>() / (64.0 * 150.0);
            }
        }
        0.5 * to_db(power)
    }

    #[test]
    fn quiet_things_come_up_and_loud_ones_stay() {
        let quiet = through(700.0, 0.01) - 0.5 * to_db(0.5 * 0.01f32.powi(2));
        let loud = through(700.0, 0.5) - 0.5 * to_db(0.5 * 0.5f32.powi(2));
        assert!((quiet - GAIN).abs() < 0.2, "{quiet}");
        assert!((-3.5..0.5).contains(&loud), "{loud}");
    }

    #[test]
    fn deep_bass_does_not_turn_the_rest_down() {
        let (deep, middle) = (through(40.0, 0.3), through(700.0, 0.3));
        assert!(deep > middle + 1.5, "{deep} and {middle}");
    }
}
