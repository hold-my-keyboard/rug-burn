//! One playing sound: where it comes from, its pitch, muffling, loudness and place.

use super::BLOCK;
use super::proto::{Blast, Ended, OPEN, PlayCmd, Sample, Source, Start, VoiceId, VoiceParams};
use crate::dsp::SR;
use crate::dsp::live::between;
use crate::live::{Controls, Instrument};
use std::sync::Arc;

/// A value that glides to its target, advanced a block at a time. Linear inside a block, so there
/// is no stepping noise when the game changes it every frame.
#[derive(Clone, Copy, Debug)]
pub struct Smooth {
    value: f32,
    target: f32,
    step: f32,
}

impl Smooth {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.0,
        }
    }

    /// Glide to `target` over `samples` samples (0 = jump).
    pub fn set(&mut self, target: f32, samples: f32) {
        self.target = target;
        self.step = if samples <= 1.0 {
            f32::INFINITY.copysign(target - self.value)
        } else {
            (target - self.value) / samples
        };
    }

    /// Moves on by `n` samples and returns the value before and after.
    pub fn advance(&mut self, n: usize) -> (f32, f32) {
        let start = self.value;
        if self.value != self.target {
            let delta = self.step * n as f32;
            if !delta.is_finite() || (self.target - self.value).abs() <= delta.abs() {
                self.value = self.target;
            } else {
                self.value += delta;
            }
        }
        (start, self.value)
    }

    pub fn value(&self) -> f32 {
        self.value
    }
}

/// A bang stands in the way of others for this many seconds. What follows is rumble and rubble.
const BANG_SECONDS: f32 = 0.7;
/// Fastest playback the live buffer is made for: pitch times the ratio of the sample rates.
const MOST_RATE: f64 = 3.0;
const FIFO: usize = BLOCK * 3 + 16;

/// What the voice reads from.
enum Feed {
    Empty,
    Sample {
        sample: Arc<Sample>,
        looped: bool,
        /// Read position in frames.
        at: f64,
    },
    Live(Box<dyn Instrument>),
}

/// What an instrument has played ahead. Pitch and card rate decide how fast it is used up.
struct Ahead {
    mid: [f32; FIFO],
    side: [f32; FIFO],
    filled: usize,
    at: f64,
}

impl Feed {
    /// Fills `mid` and `side`; false when the sound is over.
    fn read(
        &mut self,
        ahead: &mut Ahead,
        out_rate: f32,
        rate: (f32, f32),
        mid: &mut [f32],
        side: &mut [f32],
    ) -> bool {
        let n = mid.len();
        match self {
            Self::Empty => false,
            Self::Sample { sample, looped, at } => {
                let ratio = f64::from(sample.rate / out_rate);
                let step = |i: usize| {
                    let t = (i as f32 + 0.5) / n as f32;
                    f64::from(rate.0 + (rate.1 - rate.0) * t).max(0.0) * ratio
                };
                let frames = sample.frames();
                if frames == 0 {
                    return false;
                }
                let data = &sample.data[..];
                let gain = sample.gain;
                let wrap = |k: isize| -> Option<usize> {
                    let len = frames as isize;
                    if *looped {
                        Some(k.rem_euclid(len) as usize)
                    } else {
                        (0..len).contains(&k).then_some(k as usize)
                    }
                };
                for i in 0..n {
                    let whole = at.floor();
                    let f = (*at - whole) as f32;
                    let k = whole as isize;
                    let taps = [wrap(k - 1), wrap(k), wrap(k + 1), wrap(k + 2)];
                    if sample.stereo {
                        let ear = |c: usize| {
                            let [a, b, d, e] =
                                taps.map(|t| t.map_or(0.0, |t| f32::from(data[t * 2 + c])));
                            gain * between(a, b, d, e, f)
                        };
                        let (l, r) = (ear(0), ear(1));
                        mid[i] = 0.5 * (l + r);
                        side[i] = 0.5 * (l - r);
                    } else {
                        let [a, b, d, e] = taps.map(|t| t.map_or(0.0, |t| f32::from(data[t])));
                        mid[i] = gain * between(a, b, d, e, f);
                        side[i] = 0.0;
                    }
                    *at += step(i);
                    if *at >= frames as f64 {
                        if *looped {
                            *at %= frames as f64;
                        } else {
                            mid[i + 1..].fill(0.0);
                            side[i + 1..].fill(0.0);
                            return false;
                        }
                    }
                }
                true
            }
            Self::Live(instrument) => {
                let Ahead {
                    mid: made,
                    side: made_side,
                    filled,
                    at,
                } = ahead;
                let ratio = f64::from(SR / out_rate);
                let speed = |r: f32| (f64::from(r) * ratio).clamp(0.0, MOST_RATE);
                let (r0, r1) = (speed(rate.0), speed(rate.1));
                let need = (*at + r0.max(r1) * n as f64).ceil() as usize + 4;
                let need = need.min(FIFO);
                if need > *filled {
                    instrument.render(&mut made[*filled..need], &mut made_side[*filled..need]);
                    *filled = need;
                }
                for i in 0..n {
                    let k = (*at as usize).min(FIFO - 4);
                    let f = (*at - k as f64) as f32;
                    mid[i] = between(made[k], made[k + 1], made[k + 2], made[k + 3], f);
                    side[i] = between(
                        made_side[k],
                        made_side[k + 1],
                        made_side[k + 2],
                        made_side[k + 3],
                        f,
                    );
                    *at += r0 + (r1 - r0) * ((i as f64 + 0.5) / n as f64);
                }
                let used = (*at as usize).min(*filled);
                made.copy_within(used..*filled, 0);
                made_side.copy_within(used..*filled, 0);
                *filled -= used;
                *at -= used as f64;
                true
            }
        }
    }
}

/// Longest way around the head as a delay, in seconds. Kept below the real 0.6 ms because it must
/// also sound right on loudspeakers.
const EAR_DELAY: f32 = 0.000_33;
const HISTORY: usize = 128;

/// Two ears: the far one hears a sound later, quieter and duller.
struct Ears {
    history: [f32; HISTORY],
    write: usize,
    shade: [f32; 2],
}

impl Ears {
    fn read(&self, delay: f32) -> f32 {
        let whole = delay as usize;
        let part = delay - whole as f32;
        let a = self.history[(self.write + HISTORY - whole) & (HISTORY - 1)];
        let b = self.history[(self.write + HISTORY - whole - 1) & (HISTORY - 1)];
        a + (b - a) * part
    }
}

/// Loudness of left and right for a position between -1 and 1; both 1 in the middle.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) * 0.84 + 1.0) * std::f32::consts::FRAC_PI_4;
    let (sin, cos) = angle.sin_cos();
    (
        cos * std::f32::consts::SQRT_2,
        sin * std::f32::consts::SQRT_2,
    )
}

pub struct Voice {
    pub id: VoiceId,
    pub active: bool,
    pub group: usize,
    pub priority: u8,
    pub age: u64,
    feed: Feed,
    ahead: Ahead,
    flat: bool,
    gain: Smooth,
    pan: Smooth,
    rate: Smooth,
    cutoff: Smooth,
    send: Smooth,
    width: Smooth,
    /// Fade, 0..1.
    fade: Smooth,
    stopping: bool,
    delay: usize,
    /// Loudness a bang was asked to have, 0 for everything else.
    bang: f32,
    muffle: [[f32; 2]; 2],
    ears: Ears,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            id: VoiceId(0),
            active: false,
            group: 0,
            priority: 0,
            age: 0,
            feed: Feed::Empty,
            ahead: Ahead {
                mid: [0.0; FIFO],
                side: [0.0; FIFO],
                filled: 0,
                at: 0.0,
            },
            flat: false,
            gain: Smooth::new(0.0),
            pan: Smooth::new(0.0),
            rate: Smooth::new(1.0),
            cutoff: Smooth::new(OPEN),
            send: Smooth::new(0.0),
            width: Smooth::new(1.0),
            fade: Smooth::new(1.0),
            stopping: false,
            delay: 0,
            bang: 0.0,
            muffle: [[0.0; 2]; 2],
            ears: Ears {
                history: [0.0; HISTORY],
                write: 0,
                shade: [0.0; 2],
            },
        }
    }
}

/// The buffers one voice adds itself to.
pub struct Target<'a> {
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
    pub send: &'a mut [f32],
}

impl Voice {
    /// Starts playing. `other` is the position of the voice to start in step with, `crowd` a factor
    /// for blasts that are not the only ones.
    pub fn start(&mut self, cmd: PlayCmd, out_rate: f32, age: u64, other: Option<f64>, crowd: f32) {
        self.feed = match cmd.source {
            Source::Sample(sample) => {
                let at = match (cmd.start, other) {
                    (Start::With(_), Some(at)) => at % sample.frames().max(1) as f64,
                    (Start::At(seconds), _) => f64::from(seconds.max(0.0) * sample.rate),
                    _ => 0.0,
                };
                Feed::Sample {
                    sample,
                    looped: cmd.looped,
                    at,
                }
            }
            Source::Live(instrument) => Feed::Live(instrument),
        };
        self.ahead.filled = 0;
        self.ahead.at = 0.0;
        self.id = cmd.id;
        self.active = true;
        self.group = cmd.group as usize;
        self.priority = cmd.priority;
        self.age = age;
        self.flat = cmd.flat;
        self.gain = Smooth::new(cmd.params.gain * crowd);
        self.bang = if cmd.blast == Blast::Bang {
            cmd.params.gain
        } else {
            0.0
        };
        self.pan = Smooth::new(cmd.params.pan);
        self.rate = Smooth::new(cmd.params.rate);
        self.cutoff = Smooth::new(cmd.params.cutoff);
        self.send = Smooth::new(cmd.params.send);
        self.width = Smooth::new(cmd.params.width);
        self.stopping = false;
        self.muffle = [[0.0; 2]; 2];
        self.ears.history = [0.0; HISTORY];
        self.ears.shade = [0.0; 2];
        self.delay = (cmd.delay * out_rate) as usize;
        self.fade = Smooth::new(if cmd.fade_in > 0.0 { 0.0 } else { 1.0 });
        self.fade.set(1.0, cmd.fade_in * out_rate);
    }

    pub fn set(&mut self, params: VoiceParams, ramp: f32) {
        self.gain.set(params.gain, ramp);
        self.pan.set(params.pan, ramp);
        self.rate.set(params.rate, ramp);
        self.cutoff.set(params.cutoff, ramp);
        self.send.set(params.send, ramp);
        self.width.set(params.width, ramp);
    }

    pub fn control(&mut self, controls: &Controls) {
        if let Feed::Live(instrument) = &mut self.feed {
            instrument.control(controls);
        }
    }

    pub fn stop(&mut self, fade: f32) {
        self.stopping = true;
        if self.delay > 0 {
            // Nothing of it was heard yet, so there is nothing to fade.
            self.delay = 0;
            self.fade = Smooth::new(0.0);
        } else {
            self.fade.set(0.0, fade.max(32.0));
        }
    }

    /// On its way out: nobody misses it when its place is needed.
    pub fn stopping(&self) -> bool {
        self.stopping
    }

    /// How loud the voice is right now, for deciding whom to cut when the pool is full.
    pub fn loudness(&self) -> f32 {
        self.gain.value() * self.fade.value()
    }

    /// How loud a bang that others have to get along with was asked to be. 0 for everything that is no
    /// bang, and for bangs that are over or cut.
    pub fn bang(&self) -> f32 {
        let fresh = match &self.feed {
            Feed::Sample { sample, at, .. } => *at < f64::from(BANG_SECONDS * sample.rate),
            Feed::Empty | Feed::Live(_) => false,
        };
        if self.active && fresh && !self.stopping {
            self.bang
        } else {
            0.0
        }
    }

    /// Position in the sample, for starting other layers in step.
    pub fn position(&self) -> Option<f64> {
        match &self.feed {
            Feed::Sample { at, .. } => Some(*at),
            _ => None,
        }
    }

    /// Frees the slot and hands back what must not be freed on the audio thread.
    pub fn finish(&mut self) -> Ended {
        self.active = false;
        let instrument = match std::mem::replace(&mut self.feed, Feed::Empty) {
            Feed::Live(instrument) => Some(instrument),
            _ => None,
        };
        Ended {
            id: self.id,
            instrument,
        }
    }

    /// Adds the next block to `out`. Returns false once the voice is over.
    pub fn render(&mut self, out_rate: f32, out: &mut Target) -> bool {
        let n = out.left.len();
        if self.delay >= n {
            self.delay -= n;
            return true;
        }
        self.delay = 0;
        let mut mid = [0.0f32; BLOCK];
        let mut side = [0.0f32; BLOCK];
        let (mid, side) = (&mut mid[..n], &mut side[..n]);
        let rate = self.rate.advance(n);
        let mut alive = self.feed.read(&mut self.ahead, out_rate, rate, mid, side);

        let (_, cutoff) = self.cutoff.advance(n);
        if cutoff < OPEN * 0.98 {
            let g = (std::f32::consts::PI * cutoff.clamp(40.0, out_rate * 0.45) / out_rate).tan();
            let a1 = 1.0 / (1.0 + g * (g + std::f32::consts::SQRT_2));
            let (a2, a3) = (g * a1, g * g * a1);
            for (buffer, state) in [&mut *mid, &mut *side].into_iter().zip(&mut self.muffle) {
                for x in buffer {
                    let v3 = *x - state[1];
                    let v1 = a1 * state[0] + a2 * v3;
                    let v2 = state[1] + a2 * state[0] + a3 * v3;
                    state[0] = 2.0 * v1 - state[0] + 1e-20;
                    state[1] = 2.0 * v2 - state[1];
                    *x = v2;
                }
            }
        }

        let (g0, g1) = self.gain.advance(n);
        let (f0, f1) = self.fade.advance(n);
        let (from, to) = (g0 * f0, g1 * f1);
        let (s0, s1) = self.send.advance(n);
        let (w0, w1) = self.width.advance(n);
        let (p0, p1) = self.pan.advance(n);
        let ((l0, r0), (l1, r1)) = (pan_gains(p0), pan_gains(p1));
        let scale = 1.0 / n as f32;
        let longest = EAR_DELAY * out_rate;
        let shade_step = 1.0 - (-std::f32::consts::TAU * 2600.0 / out_rate).exp();
        for i in 0..n {
            let t = (i as f32 + 0.5) * scale;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let gain = mix(from, to);
            let y = mid[i] * gain;
            let wide = side[i] * gain * mix(w0, w1);
            let (gl, gr) = (mix(l0, l1), mix(r0, r1));
            if self.flat {
                out.left[i] += (y + wide) * gl;
                out.right[i] += (y - wide) * gr;
            } else {
                let pan = mix(p0, p1);
                self.ears.write = (self.ears.write + 1) & (HISTORY - 1);
                self.ears.history[self.ears.write] = y;
                let l = self.ears.read(pan.max(0.0) * longest);
                let r = self.ears.read((-pan).max(0.0) * longest);
                self.ears.shade[0] += shade_step * (l - self.ears.shade[0]) + 1e-20;
                self.ears.shade[1] += shade_step * (r - self.ears.shade[1]) + 1e-20;
                let (dl, dr) = (0.75 * pan.max(0.0), 0.75 * (-pan).max(0.0));
                out.left[i] += (l + (self.ears.shade[0] - l) * dl) * gl + wide * gl;
                out.right[i] += (r + (self.ears.shade[1] - r) * dr) * gr - wide * gr;
            }
            out.send[i] += y * mix(s0, s1);
        }
        if self.stopping && f1 <= 0.0 {
            alive = false;
        }
        alive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_reaches_its_target_and_stays() {
        let mut s = Smooth::new(0.0);
        s.set(1.0, 100.0);
        let (a, b) = s.advance(50);
        assert_eq!(a, 0.0);
        assert!((b - 0.5).abs() < 1e-6);
        let (_, c) = s.advance(80);
        assert_eq!(c, 1.0);
        assert_eq!(s.advance(10), (1.0, 1.0));
    }

    #[test]
    fn jumping_is_immediate_in_both_directions() {
        let mut s = Smooth::new(1.0);
        s.set(0.25, 0.0);
        assert_eq!(s.advance(1).1, 0.25);
        s.set(2.0, 0.0);
        assert_eq!(s.advance(1).1, 2.0);
    }

    #[test]
    fn the_middle_is_even_and_the_far_ear_is_quiet_but_not_deaf() {
        let (l, r) = pan_gains(0.0);
        assert!((l - 1.0).abs() < 1e-5 && (r - 1.0).abs() < 1e-5);
        let (l, r) = pan_gains(1.0);
        assert!(l > 0.05 && l < 0.35 && r > 1.3, "{l} {r}");
    }
}
