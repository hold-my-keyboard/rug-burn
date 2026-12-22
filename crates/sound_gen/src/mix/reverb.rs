//! The room around the listener.
//!
//! Two networks of delay lines: a small dense one that sounds like a box (drawer, under the bed) and a
//! big one that sounds like the bedroom at toy scale. They are blended by size, and everything glides
//! when the listener drives from one place into another. A few single echoes from the walls come first.

use super::proto::ReverbParams;
use crate::dsp::live::sine;

const LINES: usize = 8;
/// Lengths in samples at 48 kHz without common divisors, so the echoes never fall on each other.
const SMALL: [usize; LINES] = [151, 211, 263, 317, 383, 449, 523, 601];
const BIG: [usize; LINES] = [1117, 1367, 1621, 1907, 2203, 2539, 2903, 3251];
/// Opposite sign patterns, so the two ears get different mixes of the same lines.
const LEFT: [f32; LINES] = [1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const RIGHT: [f32; LINES] = [1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0];
/// Smearing in front of the big network: turns single echoes into a wash.
const SMEAR: [usize; 4] = [142, 107, 379, 277];
/// First echoes: share of the pre-delay buffer per unit of size, loudness, side (-1 left, 1 right).
const WALLS: [(f32, f32, f32); 7] = [
    (0.0071, 0.60, -0.7),
    (0.0113, 0.52, 0.8),
    (0.0179, 0.44, 0.3),
    (0.0241, 0.38, -0.9),
    (0.0313, 0.30, 0.6),
    (0.0397, 0.25, -0.3),
    (0.0493, 0.20, 0.9),
];
const LONGEST_PRE_DELAY: f32 = 0.16;
/// Seconds the reverb takes to settle after a change of place.
const GLIDE: f32 = 0.30;

struct Line {
    buffer: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len.max(4)],
            at: 0,
        }
    }

    fn oldest(&self) -> f32 {
        self.buffer[self.at]
    }

    /// Reads a little short of the full length, between samples: a slowly moving read point keeps the
    /// tail from ringing at fixed notes.
    fn oldest_but(&self, shift: f32) -> f32 {
        let len = self.buffer.len();
        let whole = shift as usize;
        let part = shift - whole as f32;
        let a = self.buffer[(self.at + whole) % len];
        let b = self.buffer[(self.at + whole + 1) % len];
        a + (b - a) * part
    }

    fn push(&mut self, x: f32) {
        self.buffer[self.at] = x;
        self.at += 1;
        if self.at >= self.buffer.len() {
            self.at = 0;
        }
    }
}

struct Network {
    lines: [Line; LINES],
    damp: [f32; LINES],
}

impl Network {
    fn new(lengths: [usize; LINES], scale: f32) -> Self {
        Self {
            lines: lengths.map(|l| Line::new((l as f32 * scale) as usize)),
            damp: [0.0; LINES],
        }
    }

    /// Feedback per line for a decay time: every line loses the same 60 dB in it.
    fn gains(&self, decay: f32, rate: f32) -> [f32; LINES] {
        std::array::from_fn(|i| {
            let seconds = self.lines[i].buffer.len() as f32 / rate;
            10f32.powf(-3.0 * seconds / decay.max(0.05))
        })
    }

    fn process(
        &mut self,
        input: f32,
        gains: &[f32; LINES],
        damp: f32,
        sway: [f32; 2],
    ) -> (f32, f32) {
        let mut back = [0.0f32; LINES];
        let (mut l, mut r, mut sum) = (0.0, 0.0, 0.0);
        for i in 0..LINES {
            let tap = match i {
                0 | 3 => self.lines[i].oldest_but(sway[0]),
                1 | 6 => self.lines[i].oldest_but(sway[1]),
                _ => self.lines[i].oldest(),
            };
            l += LEFT[i] * tap;
            r += RIGHT[i] * tap;
            self.damp[i] += damp * (tap - self.damp[i]);
            back[i] = gains[i] * self.damp[i];
            sum += back[i];
        }
        let mix = sum * (2.0 / LINES as f32);
        for (line, back) in self.lines.iter_mut().zip(back) {
            line.push(input * 0.4 + back - mix + 1e-20);
        }
        (l * 0.5, r * 0.5)
    }

    fn quiet(&self) -> bool {
        self.damp.iter().all(|d| d.abs() < 1e-6)
    }
}

pub struct Reverb {
    rate: f32,
    small: Network,
    big: Network,
    smear: [Line; 4],
    pre: Vec<f32>,
    pre_at: usize,
    sway: f32,
    now: ReverbParams,
    target: ReverbParams,
    /// Samples since something was last heard in the lines. Once that is longer than the way through
    /// all of them, the room is silent and costs nothing.
    silent: usize,
}

impl Reverb {
    pub fn new(rate: f32) -> Self {
        let scale = rate / 48_000.0;
        Self {
            rate,
            small: Network::new(SMALL, scale),
            big: Network::new(BIG, scale),
            smear: SMEAR.map(|l| Line::new((l as f32 * scale) as usize)),
            pre: vec![0.0; ((LONGEST_PRE_DELAY * rate) as usize + 2).next_power_of_two()],
            pre_at: 0,
            sway: 0.0,
            now: ReverbParams::DRY,
            target: ReverbParams::DRY,
            silent: usize::MAX / 2,
        }
    }

    pub fn set(&mut self, target: ReverbParams) {
        self.target = target;
    }

    /// Where the glide is heading.
    pub fn target(&self) -> ReverbParams {
        self.target
    }

    /// Adds the room's answer to `send` to `left` and `right`.
    pub fn process(&mut self, send: &[f32], left: &mut [f32], right: &mut [f32]) {
        let n = send.len();
        let a = 1.0 - (-(n as f32) / (GLIDE * self.rate)).exp();
        let (t, p) = (self.target, &mut self.now);
        p.wet += (t.wet - p.wet) * a;
        p.decay += (t.decay - p.decay) * a;
        p.damping += (t.damping - p.damping) * a;
        p.size += (t.size - p.size) * a;
        p.pre_delay += (t.pre_delay - p.pre_delay) * a;
        let p = self.now;

        let nothing_new = send.iter().all(|x| x.abs() < 1e-7);
        if nothing_new && self.small.quiet() && self.big.quiet() {
            self.silent += n;
            if self.silent as f32 > (LONGEST_PRE_DELAY + 0.1) * self.rate {
                return;
            }
        } else {
            self.silent = 0;
        }

        let turn = p.size.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
        let (big_share, small_share) = turn.sin_cos();
        let small_back = self.small.gains(p.decay.min(0.9), self.rate);
        let big_back = self.big.gains(p.decay, self.rate);
        let cutoff = 12_000.0 * (1.0 - 0.88 * p.damping.clamp(0.0, 1.0));
        let damp = 1.0 - (-std::f32::consts::TAU * cutoff / self.rate).exp();
        let mask = self.pre.len() - 1;
        let pre = ((p.pre_delay * self.rate) as usize).clamp(1, mask);
        // Walls move apart with the size of the place.
        let reach = 0.25 + 0.95 * p.size;
        let walls = WALLS.map(|(at, gain, side)| {
            let samples = ((at * reach * self.rate) as usize + pre / 2).clamp(1, mask);
            (
                samples,
                gain * (0.7 - 0.35 * side),
                gain * (0.7 + 0.35 * side),
            )
        });
        let bright = 1.0 - 0.45 * p.damping;
        for i in 0..n {
            self.pre[self.pre_at] = send[i];
            let echo = |samples: usize| self.pre[(self.pre_at + self.pre.len() - samples) & mask];
            let (mut early_l, mut early_r) = (0.0, 0.0);
            for (samples, gl, gr) in walls {
                let x = echo(samples);
                early_l += x * gl;
                early_r += x * gr;
            }
            let mut wash = echo(pre);
            self.pre_at = (self.pre_at + 1) & mask;
            for line in &mut self.smear {
                let old = line.oldest();
                let fed = wash + 0.62 * old;
                line.push(fed + 1e-20);
                wash = old - 0.62 * fed;
            }
            // Under one turn per second, by a few samples.
            self.sway = (self.sway + 0.71 / self.rate).fract();
            let swing = [
                3.0 + 2.6 * sine(self.sway),
                3.0 + 2.6 * sine(self.sway + 0.31),
            ];
            let (sl, sr) = self.small.process(send[i], &small_back, damp, [0.0; 2]);
            let (bl, br) = self.big.process(wash, &big_back, damp, swing);
            let early = 0.55 * bright;
            left[i] += (sl * small_share + bl * big_share + early_l * early) * p.wet;
            right[i] += (sr * small_share + br * big_share + early_r * early) * p.wet;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(params: ReverbParams, seconds: f32) -> (Vec<f32>, Vec<f32>) {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(params);
        reverb.now = params;
        let n = (seconds * 48_000.0) as usize;
        let mut send = vec![0.0f32; n];
        send[0] = 1.0;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for chunk in (0..n).step_by(64) {
            let end = (chunk + 64).min(n);
            reverb.process(&send[chunk..end], &mut l[chunk..end], &mut r[chunk..end]);
        }
        (l, r)
    }

    fn energy(x: &[f32]) -> f32 {
        x.iter().map(|v| v * v).sum()
    }

    const HALL: ReverbParams = ReverbParams {
        wet: 1.0,
        decay: 1.2,
        damping: 0.2,
        size: 1.0,
        pre_delay: 0.01,
    };

    /// Seconds until the energy still to come has fallen by 60 dB (from a fit over -5 to -25 dB).
    fn measured_decay(x: &[f32]) -> f32 {
        let mut left: Vec<f32> = x
            .iter()
            .rev()
            .scan(0.0f32, |sum, v| {
                *sum += v * v;
                Some(*sum)
            })
            .collect();
        left.reverse();
        let at = |level: f32| {
            let goal = left[0] * 10f32.powf(level / 10.0);
            left.iter().position(|e| *e < goal).unwrap_or(left.len()) as f32 / 48_000.0
        };
        (at(-25.0) - at(-5.0)) * 3.0
    }

    #[test]
    fn the_tail_lasts_as_long_as_asked() {
        let (l, _) = run(HALL, 3.0);
        let seconds = measured_decay(&l);
        assert!((0.7..1.35).contains(&seconds), "{seconds}");
        let (l, _) = run(
            ReverbParams {
                size: 0.0,
                decay: 0.25,
                ..HALL
            },
            1.0,
        );
        let seconds = measured_decay(&l);
        assert!((0.12..0.35).contains(&seconds), "{seconds}");
    }

    #[test]
    fn the_two_ears_get_different_signals() {
        let (l, r) = run(ReverbParams { size: 0.6, ..HALL }, 1.0);
        let diff: f32 = l.iter().zip(&r).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 0.5 * l.iter().map(|x| x.abs()).sum::<f32>());
    }

    #[test]
    fn it_never_blows_up_at_a_very_long_decay() {
        let (l, _) = run(
            ReverbParams {
                decay: 20.0,
                ..HALL
            },
            4.0,
        );
        assert!(l.iter().all(|x| x.is_finite() && x.abs() < 4.0));
    }

    #[test]
    fn a_dull_room_loses_its_highs() {
        let bright = |damping| {
            let (l, _) = run(ReverbParams { damping, ..HALL }, 1.0);
            let steps: f32 = l[9600..].windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
            steps / energy(&l[9600..])
        };
        assert!(bright(0.0) > 2.0 * bright(0.9));
    }
}
