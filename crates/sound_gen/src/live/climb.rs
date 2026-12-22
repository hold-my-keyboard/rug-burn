//! Recordings of motors that climb, with the note they have at every moment, and the reading head that
//! finds its way on them.
//!
//! A loop that is played faster and slower sounds like a tape, because the whole colour of the motor
//! slides along with its note. So the head runs with a recorded climb for as long as that fits, and
//! rests on a held note while the car cruises. Only when the tape would have to run ever faster or
//! slower to keep the note does the head jump to a better place. It lands wave on wave and blends over.

use crate::dsp::live::{Noise, Svf, between};
use crate::dsp::{SR, clamp01};
use crate::mix::Sample;
use std::sync::Arc;

/// Samples of the recording between two entries of its note curve: a hundred a second.
const HOP: usize = 480;
/// Of the dark copy, which is there for comparing waves, only every eighth sample is kept...
const COARSE: usize = 8;
/// ...and nothing above this many Hz.
const DARK: f32 = 1400.0;
/// Seconds at both ends of a recording where a head may run on, but not land.
const MARGIN: f32 = 0.25;
/// Shortest recording that is any use, seconds.
const SHORTEST: f32 = 1.0;

/// How far the speed of the tape may wander before the ear hears the colour slide, in octaves.
const DRIFT: f32 = 0.085;
/// A tape that runs this many octaves off its own speed is left for any better one.
const FAR: f32 = 0.40;
/// Looking further ahead than this many seconds is pointless: the driver does something else by then.
const AHEAD: f32 = 2.6;
/// Places that are compared on every recording.
const LOOKS: usize = 8;
/// How much better a new place must be than going on.
const WORTH_IT: f32 = 0.35;
/// Blocks between two searches when the last one found nothing better.
const REST: u32 = 12;
/// Places used last are avoided, or a cruising car would sing the same bar over and over.
const REMEMBERED: usize = 5;

/// A stretch of tape with a motor on it, and the note the motor has at every moment.
#[derive(Clone, Debug)]
pub struct Climb {
    sample: Arc<Sample>,
    /// Brings the wave to an average of 1. The recordings are equally loud from end to end: how loud
    /// a motor is, the game decides.
    gain: f32,
    /// Octaves above 1 Hz, one entry every [`HOP`] samples.
    notes: Vec<f32>,
    lowest: f32,
    highest: f32,
    dark: Vec<f32>,
}

impl Climb {
    /// `points` are (second, Hz) in the order of time; the note glides from one to the next. `None` for
    /// anything a motor cannot be made of.
    pub fn new(sample: Arc<Sample>, points: &[(f32, f32)]) -> Option<Self> {
        let usable = points.iter().all(|(_, hz)| *hz > 1.0) && sample.rate == SR;
        if points.is_empty() || !usable || sample.stereo || sample.seconds() < SHORTEST {
            return None;
        }
        let frames = sample.frames();
        let notes: Vec<f32> = (0..=frames / HOP)
            .map(|i| note_at(points, (i * HOP) as f32 / SR))
            .collect();
        let inside = Self::inside(frames);
        let of = |pick: fn(f32, f32) -> f32, start| {
            notes[inside.clone()]
                .iter()
                .fold(start, |m: f32, n| pick(m, *n))
        };
        let (lowest, highest) = (of(f32::min, f32::MAX), of(f32::max, f32::MIN));

        let power: f32 = sample.data.iter().map(|x| f32::from(*x).powi(2)).sum();
        let gain = (frames as f32 / power.max(1.0)).sqrt();
        let mut filters = [Svf::new(DARK, 0.54), Svf::new(DARK, 1.31)];
        let mut dark = Vec::with_capacity(frames / COARSE + 1);
        for (i, x) in sample.data.iter().enumerate() {
            let [first, second] = &mut filters;
            let y = second.low(first.low(f32::from(*x) * gain));
            if i % COARSE == 0 {
                dark.push(y);
            }
        }
        Some(Self {
            sample,
            gain,
            notes,
            lowest,
            highest,
            dark,
        })
    }

    /// Entries of the note curve where a head may land.
    fn inside(frames: usize) -> std::ops::Range<usize> {
        let margin = (MARGIN * SR) as usize / HOP;
        margin..(frames / HOP).saturating_sub(margin).max(margin + 1)
    }

    fn landing(&self) -> std::ops::Range<usize> {
        Self::inside(self.sample.frames())
    }

    /// Its note in octaves, `at` samples from the start.
    fn note(&self, at: f64) -> f32 {
        let k = at / HOP as f64;
        let i = (k as usize).min(self.notes.len().saturating_sub(2));
        let (a, b) = (self.notes[i], self.notes[(i + 1).min(self.notes.len() - 1)]);
        a + (b - a) * (k - i as f64).min(1.0) as f32
    }

    fn read(&self, at: f64) -> f32 {
        let data = &self.sample.data;
        let last = data.len() - 1;
        let k = (at as usize).min(last);
        let f = (at - k as f64).min(1.0) as f32;
        let tap = |i: usize| f32::from(data[i.min(last)]);
        self.gain * between(tap(k.saturating_sub(1)), tap(k), tap(k + 1), tap(k + 2), f)
    }

    /// The dark copy, read between its samples.
    fn shadow(&self, at: f64) -> f32 {
        let at = (at / COARSE as f64).max(0.0);
        let last = self.dark.len() - 1;
        let k = (at as usize).min(last);
        let (a, b) = (self.dark[k], self.dark[(k + 1).min(last)]);
        a + (b - a) * (at - k as f64).min(1.0) as f32
    }

    fn end(&self) -> f64 {
        self.sample.frames() as f64
    }
}

/// The note in octaves at a second, on the line through `points`.
fn note_at(points: &[(f32, f32)], second: f32) -> f32 {
    let after = points.partition_point(|(t, _)| *t <= second);
    let octave = |i: usize| points[i].1.log2();
    match (after.checked_sub(1), after < points.len()) {
        (None, _) => octave(0),
        (Some(i), false) => octave(i),
        (Some(i), true) => {
            let (from, to) = (points[i].0, points[after].0);
            let t = clamp01((second - from) / (to - from).max(1e-6));
            octave(i) + (octave(after) - octave(i)) * t
        }
    }
}

/// Where a head stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Head {
    climb: usize,
    /// Samples from the start of the recording.
    at: f64,
}

/// A head that is being blended out.
#[derive(Clone, Copy, Debug)]
struct Leaving {
    head: Head,
    /// 0..1, and how much of it goes by with every sample.
    gone: f32,
    pace: f32,
    /// How alike the two waves are, 0..1: like waves add up, strange ones only by their power.
    alike: f32,
}

/// Longest stretch of waves that is compared, and furthest shift that is tried, in coarse samples.
const WAVES: usize = 224;
const SHIFT: usize = 128;

/// Plays the motor on a handful of climbs at any note.
#[derive(Debug)]
pub struct Tapes {
    climbs: Vec<Arc<Climb>>,
    head: Option<Head>,
    leaving: Option<Leaving>,
    /// How much faster than recorded the tape ran when the head landed, in octaves...
    landed: f32,
    /// ...and how far it may get from there.
    patience: f32,
    rest: u32,
    used: [Head; REMEMBERED],
    noise: Noise,
    /// Octaves per second the wanted note is climbing, and what is needed to know it.
    rate: [f32; 2],
    before: f32,
    waves: Box<([f32; WAVES], [f32; WAVES + 2 * SHIFT])>,
    #[cfg(test)]
    pub jumps: usize,
}

impl Tapes {
    pub fn new(climbs: Vec<Arc<Climb>>, seed: u32) -> Option<Self> {
        if climbs.is_empty() {
            return None;
        }
        let nowhere = Head {
            climb: usize::MAX,
            at: 0.0,
        };
        Some(Self {
            climbs,
            head: None,
            leaving: None,
            landed: 0.0,
            patience: DRIFT,
            rest: 0,
            used: [nowhere; REMEMBERED],
            noise: Noise::new(seed ^ 0x7a9e),
            rate: [0.0; 2],
            before: 0.0,
            waves: Box::new(([0.0; WAVES], [0.0; WAVES + 2 * SHIFT])),
            #[cfg(test)]
            jumps: 0,
        })
    }

    /// The next few samples of the motor at `wanted` octaves above 1 Hz. Best in blocks of 64: the
    /// speed of the tape is set once for each.
    pub fn play(&mut self, wanted: f32, out: &mut [f32]) {
        let n = out.len();
        let first = self.head.is_none();
        self.watch(if first { None } else { Some(wanted) }, wanted, n);
        let head = match self.head {
            Some(head) => self.follow(head, wanted),
            None => match self.search(wanted) {
                Some((_, head)) => {
                    self.land(head, wanted);
                    head
                }
                None => return out.fill(0.0),
            },
        };

        let climb = &self.climbs[head.climb];
        let speed = f64::from((wanted - climb.note(head.at)).exp2());
        for (i, y) in out.iter_mut().enumerate() {
            *y = climb.read(head.at + speed * i as f64);
        }
        let stop = climb.end() - 4.0;
        self.head = Some(Head {
            at: (head.at + speed * n as f64).min(stop),
            ..head
        });

        if let Some(old) = &mut self.leaving {
            let climb = &self.climbs[old.head.climb];
            let speed = f64::from((wanted - climb.note(old.head.at)).exp2());
            for (i, y) in out.iter_mut().enumerate() {
                let gone = (old.gone + old.pace * i as f32).min(1.0);
                let f = gone * gone * (3.0 - 2.0 * gone);
                let g = 1.0 - f;
                let sum = (f * f + g * g + 2.0 * old.alike * f * g).sqrt();
                *y = (*y * f + climb.read(old.head.at + speed * i as f64) * g) / sum;
            }
            old.head.at = (old.head.at + speed * n as f64).min(climb.end() - 4.0);
            old.gone += old.pace * n as f32;
            if old.gone >= 1.0 {
                self.leaving = None;
            }
        }
    }

    /// Keeps track of how fast the wanted note is climbing.
    fn watch(&mut self, known: Option<f32>, wanted: f32, n: usize) {
        if let Some(now) = known {
            let pace = (now - self.before) * SR / n as f32;
            let a = 1.0 - (-(n as f32) / (0.022 * SR)).exp();
            self.rate[0] += (pace - self.rate[0]) * a;
            self.rate[1] += (self.rate[0] - self.rate[1]) * a;
        }
        self.before = wanted;
    }

    /// Stays with the tape, or jumps to a better place.
    fn follow(&mut self, head: Head, wanted: f32) -> Head {
        if self.leaving.is_some() {
            return head;
        }
        self.rest = self.rest.saturating_sub(1);
        let climb = &self.climbs[head.climb];
        let off = wanted - climb.note(head.at);
        let over = head.at > climb.end() - f64::from(SR * (MARGIN + 0.04));
        let slid = (off - self.landed).abs() > self.patience || off.abs() > FAR;
        if !over && (!slid || self.rest > 0) {
            return head;
        }
        let now = self.worth(head, wanted);
        match self.search(wanted) {
            Some((worth, place)) if over || worth > now + WORTH_IT => {
                self.jump(head, place, wanted)
            }
            _ => {
                // Nothing better anywhere: this is what it sounds like now.
                self.landed = off;
                self.rest = REST;
                head
            }
        }
    }

    /// Goes on at another place, where the waves fit best.
    fn jump(&mut self, from: Head, to: Head, wanted: f32) -> Head {
        let (old, new) = (&self.climbs[from.climb], &self.climbs[to.climb]);
        let hz = wanted.exp2();
        let coarse = SR / COARSE as f32;
        let length = ((2.4 / hz).min(0.035) * coarse).clamp(16.0, WAVES as f32) as usize;
        let shift = ((2.0 / hz).min(0.02) * coarse).clamp(4.0, SHIFT as f32) as usize;
        let speeds = [old.note(from.at), new.note(to.at)]
            .map(|note| f64::from((wanted - note).exp2()) * COARSE as f64);
        let (a, b) = &mut *self.waves;
        let (a, b) = (&mut a[..length], &mut b[..length + 2 * shift]);
        for (i, x) in a.iter_mut().enumerate() {
            *x = old.shadow(from.at + speeds[0] * i as f64);
        }
        for (i, x) in b.iter_mut().enumerate() {
            *x = new.shadow(to.at + speeds[1] * (i as f64 - shift as f64));
        }
        let power = |w: &[f32]| w.iter().map(|x| x * x).sum::<f32>();
        let strength = power(a);
        let (mut best, mut alike) = (shift, -1.0f32);
        let mut energy = power(&b[..length]);
        for k in 0..=2 * shift {
            let window = &b[k..k + length];
            let same: f32 = a.iter().zip(window).map(|(x, y)| x * y).sum();
            let fit = same / (strength * energy.max(0.0) + 1e-9).sqrt();
            if fit > alike {
                (best, alike) = (k, fit);
            }
            if k < 2 * shift {
                energy += b[k + length].powi(2) - b[k].powi(2);
            }
        }
        let at = to.at + speeds[1] * (best as f64 - shift as f64);
        let place = Head {
            at: at.clamp(1.0, new.end() - 4.0),
            ..to
        };
        // A cruising car has time for a long blend, a racing one does not.
        let seconds = 0.045 + 0.16 * clamp01(1.0 - self.rate[1].abs() / 0.5);
        self.leaving = Some(Leaving {
            head: from,
            gone: 0.0,
            pace: 1.0 / (seconds * SR),
            alike: clamp01(alike),
        });
        self.land(place, wanted);
        place
    }

    fn land(&mut self, place: Head, wanted: f32) {
        self.landed = wanted - self.climbs[place.climb].note(place.at);
        self.patience = DRIFT * (0.9 + 0.4 * self.noise.unit());
        self.used.rotate_left(1);
        self.used[REMEMBERED - 1] = place;
        self.rest = 0;
        #[cfg(test)]
        {
            self.jumps += 1;
        }
    }

    /// The best of some random places that know the note, and how good it is.
    fn search(&mut self, wanted: f32) -> Option<(f32, Head)> {
        let mut best: Option<(f32, Head)> = None;
        for k in 0..self.climbs.len() {
            let climb = &self.climbs[k];
            let miss = (wanted - wanted.clamp(climb.lowest, climb.highest)).abs();
            if miss > FAR + 0.3 && best.is_some() {
                continue;
            }
            let near = (miss + 0.03).max(0.12);
            // Picks a few of all the fitting places, every one with the same chance.
            let mut picks = [0usize; LOOKS];
            let mut found = 0;
            for i in climb.landing() {
                if (climb.notes[i] - wanted).abs() < near {
                    if found < LOOKS {
                        picks[found] = i;
                    } else {
                        let slot = (self.noise.unit() * (found + 1) as f32) as usize;
                        if slot < LOOKS {
                            picks[slot] = i;
                        }
                    }
                    found += 1;
                }
            }
            for i in &picks[..found.min(LOOKS)] {
                let head = Head {
                    climb: k,
                    at: (i * HOP) as f64,
                };
                let same = self.head.is_some_and(|h| h.climb == k);
                let worth = self.worth(head, wanted)
                    + 0.25 * self.noise.unit()
                    + if same { 0.15 } else { 0.0 };
                if best.is_none_or(|(most, _)| worth > most) {
                    best = Some((worth, head));
                }
            }
        }
        best
    }

    /// How good a place is: the longer the tape can stay there at a steady speed, the better, and the
    /// closer that speed is to its own.
    fn worth(&self, place: Head, wanted: f32) -> f32 {
        let climb = &self.climbs[place.climb];
        let first = (place.at / HOP as f64) as usize;
        let notes = &climb.notes[first.min(climb.notes.len() - 1)..];
        let left = climb.landing().end.saturating_sub(first);
        let most = ((AHEAD * SR) as usize / HOP).min(left).min(notes.len());
        let off = wanted - notes[0];
        let stays = (0..most).step_by(2).find(|k| {
            let later = wanted + self.rate[1] * (*k as f32 * 0.01).min(0.5);
            ((later - notes[*k]) - off).abs() > DRIFT
        });
        let seconds = stays.unwrap_or(most) as f32 * HOP as f32 / SR;
        let again = self
            .used
            .iter()
            .filter(|u| u.climb == place.climb && (u.at - place.at).abs() < 0.12 * f64::from(SR))
            .count();
        (1.0 + seconds / 0.15).log2() - 7.0 * off.abs().powf(1.25) - 0.5 * again as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{loudness, secs};

    /// A motor with a few harmonics that climbs from one note to another, and its curve.
    fn climb(from: f32, to: f32, seconds: f32) -> Arc<Climb> {
        let mut phase = 0.0f64;
        let n = secs(seconds);
        let wave: Vec<f32> = (0..n)
            .map(|i| {
                let hz = from * (to / from).powf(i as f32 / n as f32);
                phase += f64::from(hz / SR);
                let turn = |k: f64| ((phase * k).fract() as f32 * std::f32::consts::TAU).sin();
                0.3 * (turn(1.0) + 0.6 * turn(2.0) + 0.4 * turn(3.0) + 0.2 * turn(5.0))
            })
            .collect();
        let sample = Sample::pack(&wave, false, SR);
        let points: Vec<(f32, f32)> = (0..=20)
            .map(|i| {
                let t = i as f32 / 20.0;
                (t * seconds, from * (to / from).powf(t))
            })
            .collect();
        Arc::new(Climb::new(Arc::new(sample), &points).unwrap())
    }

    fn drive(tapes: &mut Tapes, seconds: f32, note: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut out = vec![0.0; secs(seconds)];
        for (i, block) in out.chunks_mut(64).enumerate() {
            tapes.play(note((i * 64) as f32 / SR).log2(), block);
        }
        out
    }

    /// The pitch of a buffer by counting how often it repeats.
    fn pitch(buf: &[f32], low: f32, high: f32) -> f32 {
        let score = |lag: usize| -> f32 {
            let (a, b) = (&buf[..buf.len() - lag], &buf[lag..]);
            a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / a.len() as f32
        };
        let lags = (SR / high) as usize..(SR / low) as usize;
        SR / lags.max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap() as f32
    }

    #[test]
    fn the_note_is_the_wanted_one_wherever_the_tape_came_from() {
        let mut tapes =
            Tapes::new(vec![climb(60.0, 240.0, 5.0), climb(150.0, 150.0, 4.0)], 3).unwrap();
        for hz in [70.0, 110.0, 165.0, 220.0] {
            let out = drive(&mut tapes, 1.2, |_| hz);
            let heard = pitch(&out[secs(0.6)..secs(1.0)], hz * 0.7, hz * 1.4);
            assert!((heard / hz - 1.0).abs() < 0.02, "{heard} Hz, wanted {hz}");
        }
    }

    #[test]
    fn a_cruising_motor_rests_on_the_held_note() {
        let mut tapes =
            Tapes::new(vec![climb(60.0, 240.0, 3.0), climb(150.0, 150.0, 9.0)], 5).unwrap();
        drive(&mut tapes, 0.5, |_| 160.0);
        let before = tapes.jumps;
        drive(&mut tapes, 5.0, |_| 160.0);
        assert!(tapes.jumps - before <= 2, "{} jumps", tapes.jumps - before);
        assert_eq!(tapes.head.unwrap().climb, 1);
    }

    #[test]
    fn a_climb_is_played_as_one_and_without_clicks_or_holes() {
        let mut tapes =
            Tapes::new(vec![climb(60.0, 240.0, 3.0), climb(80.0, 260.0, 4.0)], 9).unwrap();
        // Up through the gears; from one to the next the note falls within 80 ms.
        let out = drive(&mut tapes, 6.0, |t| {
            let turn = (t / 2.0).fract();
            65.0 + 160.0 * (turn / 0.96).min((1.0 - turn) / 0.04)
        });
        let bend = |w: &[f32]| (w[0] - 2.0 * w[1] + w[2]).abs();
        for part in out[secs(0.1)..].windows(4800).step_by(2400) {
            let bends: Vec<f32> = part.windows(3).map(bend).collect();
            let usual = bends.iter().sum::<f32>() / bends.len() as f32;
            let worst = bends.iter().fold(0.0f32, |m, b| m.max(*b));
            assert!(worst < 14.0 * usual, "a click: {worst} against {usual}");
        }
        let levels: Vec<f32> = out[secs(0.1)..]
            .chunks(4800)
            .map(loudness::steady)
            .collect();
        let quiet = levels[..levels.len() - 1]
            .iter()
            .fold(0.0f32, |m, l| m.min(*l));
        assert!(quiet > -9.0, "{levels:?}");
    }

    #[test]
    fn a_recording_without_notes_or_length_is_no_motor() {
        let short = Arc::new(Sample::pack(&[0.1; 4800], false, SR));
        assert!(Climb::new(short, &[(0.0, 80.0)]).is_none());
        let long = Arc::new(Sample::pack(&vec![0.1; 96_000], false, SR));
        assert!(Climb::new(long.clone(), &[]).is_none());
        assert!(Climb::new(long.clone(), &[(0.0, 0.0)]).is_none());
        assert!(Climb::new(long, &[(0.0, 80.0)]).is_some());
        assert!(Tapes::new(Vec::new(), 1).is_none());
    }
}
