//! Engines from recordings: a few loops of the same motor at different speeds, played at the pitch
//! the motor has right now and blended into each other.
//!
//! A recording knows nothing about the throttle, so the load is made here: closed, the exhaust gets
//! quiet and dull, open, it is bright and overdriven. The synthesised engine of the same kind runs
//! underneath in step and brings what a loop cannot have: overrun pops, misfires, turbo, blower.

use super::combustion::glide;
use super::engines::EngineId;
use super::levels::wanted;
use super::{Controls, EngineControls, Instrument, Records};
use crate::dsp::live::{Drift, Noise, Svf, soft};
use crate::dsp::{clamp01, db, lerp, smoothstep};
use crate::live::tape::Reel;

/// Names of the loops, slow to fast.
const SPEEDS: [&str; 4] = ["idle", "low", "mid", "high"];
/// From idle to the top a motor climbs at least this far, whatever pitches were recorded...
const LEAST_CLIMB: f32 = 3.2;
/// ...and at most this far.
const MOST_CLIMB: f32 = 7.5;
/// The top speed lies this much above the fastest loop.
const ABOVE_FASTEST: f32 = 1.18;
/// Tape speeds outside this range sound like a toy or like a monster.
const TAPE: (f32, f32) = (0.55, 1.9);
/// Level inside the overdrive, where 1 is where it bends.
const INSIDE: f32 = 0.13;

struct Loop {
    hz: f32,
    reel: Reel,
    gain: f32,
}

pub struct RecordedMotor {
    id: EngineId,
    /// Slow to fast by their pitch, whatever their names say.
    loops: Vec<Loop>,
    /// Pitch at idle and at the top.
    range: (f32, f32),
    under: Box<dyn Instrument>,
    /// Buffers for the synthesised layer.
    layer: ([f32; LAYER], [f32; LAYER]),
    target: EngineControls,
    now: EngineControls,
    fresh: bool,
    tone: Svf,
    presence: Svf,
    drift: [Drift; 3],
    gain: f32,
}

/// Longest stretch rendered in one go.
const LAYER: usize = 256;

impl RecordedMotor {
    /// `None` when there are not at least two loops with a known pitch.
    pub fn new(
        id: EngineId,
        records: &Records,
        under: Box<dyn Instrument>,
        seed: u32,
    ) -> Option<Self> {
        let folder = id.recording()?;
        let mut noise = Noise::new(seed ^ 0x3c);
        let mut loops: Vec<Loop> = SPEEDS
            .iter()
            .filter_map(|speed| {
                let record = records.pick(&format!("engine/{folder}/{speed}"), seed)?;
                Some(Loop {
                    hz: record.hz.filter(|hz| *hz > 4.0)?,
                    reel: Reel::new(record.sample.clone(), noise.unit()),
                    gain: 0.0,
                })
            })
            .collect();
        loops.sort_by(|a, b| a.hz.total_cmp(&b.hz));
        let (slowest, fastest) = (loops.first()?.hz, loops.last()?.hz);
        if loops.len() < 2 {
            return None;
        }
        let top = (fastest * ABOVE_FASTEST).clamp(slowest * LEAST_CLIMB, slowest * MOST_CLIMB);
        Some(Self {
            id,
            loops,
            range: (slowest, top),
            under,
            layer: ([0.0; LAYER], [0.0; LAYER]),
            target: EngineControls::default(),
            now: EngineControls::default(),
            fresh: true,
            tone: Svf::new(8000.0, 0.6),
            presence: Svf::new(2400.0, 0.7),
            drift: [
                Drift::new(seed ^ 0x81),
                Drift::new(seed ^ 0x82),
                Drift::new(seed ^ 0x83),
            ],
            gain: 0.0,
        })
    }

    /// The pitch of the motor at a speed of 0..1. Climbs like a real one: evenly in turns, not in
    /// notes.
    fn pitch(&self, rev: f32) -> f32 {
        lerp(self.range.0, self.range.1, rev)
    }

    /// How loud each loop plays at a pitch: only the two around it, blended so that the loudness
    /// stays the same.
    fn blend(&self, hz: f32) -> [f32; SPEEDS.len()] {
        let mut gains = [0.0; SPEEDS.len()];
        let last = self.loops.len() - 1;
        let above = self.loops.iter().position(|l| l.hz > hz);
        match above {
            Some(0) => gains[0] = 1.0,
            None => gains[last] = 1.0,
            Some(i) => {
                let (a, b) = (self.loops[i - 1].hz, self.loops[i].hz);
                let t = clamp01((hz / a).ln() / (b / a).ln().max(1e-4));
                let angle = smoothstep(0.15, 0.85, t) * std::f32::consts::FRAC_PI_2;
                gains[i - 1] = angle.cos();
                gains[i] = angle.sin();
            }
        }
        gains
    }
}

impl Instrument for RecordedMotor {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Engine(c) = controls {
            if self.fresh {
                self.now = *c;
                self.fresh = false;
            }
            self.target = *c;
            // The layer underneath fires as often as the recording says.
            let mut below = *c;
            if let Some(rev) = self.id.rev_at(self.pitch(clamp01(c.rpm))) {
                below.rpm = clamp01(rev);
            }
            self.under.control(&Controls::Engine(below));
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        for (mid, side) in mid.chunks_mut(LAYER).zip(side.chunks_mut(LAYER)) {
            self.part(mid, side);
        }
    }
}

impl RecordedMotor {
    fn part(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let n = mid.len();
        glide(&mut self.now, &self.target, n);
        let c = self.now;
        let rev = clamp01(c.rpm);
        let pull = clamp01(c.load + 0.35 * c.boost);

        let limp = smoothstep(0.35, 1.0, c.damage);
        let hunting = 0.006 * self.drift[0].advance(2.1, n);
        let sick = 0.035 * limp * self.drift[1].advance(7.0, n);
        let dying = smoothstep(0.0, 0.75, c.spark).max(0.05);
        let hz = self.pitch(rev) * (1.0 + hunting + sick + 0.05 * c.boost) * dying;
        let wanted_gains = self.blend(hz);
        let speeds: [f32; SPEEDS.len()] = std::array::from_fn(|i| {
            self.loops
                .get(i)
                .map_or(1.0, |l| (hz / l.hz).clamp(TAPE.0, TAPE.1))
        });

        // Off the throttle dull and quiet, on it bright and overdriven.
        self.tone.tune(
            lerp(1500.0, 15_000.0, pull.powf(0.7)) * lerp(0.7, 1.0, rev),
            0.55,
        );
        let bite = lerp(0.75, 1.5, pull) + 0.25 * c.boost;
        let drive = 1.0 + 1.8 * pull * (0.4 + 0.6 * rev);
        // Coughs when it is badly hurt.
        let cough = 1.0 - 0.75 * limp * smoothstep(0.45, 0.8, self.drift[2].advance(10.0, n));
        let loud = db(wanted(self.id, rev, pull))
            * cough
            * smoothstep(0.02, 0.3, c.spark)
            * self.id.standing(rev, pull);
        let step = (loud - self.gain) / n as f32;
        let steps: [f32; SPEEDS.len()] = std::array::from_fn(|i| {
            self.loops
                .get(i)
                .map_or(0.0, |l| (wanted_gains[i] - l.gain) / n as f32)
        });

        let layer = &mut self.layer;
        let (low, wide) = (&mut layer.0[..n], &mut layer.1[..n]);
        self.under.render(low, wide);
        let under = self.id.underlay();

        for i in 0..n {
            let mut y = 0.0;
            for ((l, step), speed) in self.loops.iter_mut().zip(steps).zip(speeds) {
                l.gain += step;
                if l.gain > 1e-3 {
                    y += l.gain * l.reel.tick(speed).0;
                }
            }
            let y = self.tone.low(y);
            let y = self.presence.bell(y, bite);
            // The loops play at 0 dB; bring them to where the overdrive starts to bend, and back.
            let y = soft(y * INSIDE * drive) / (INSIDE * drive.sqrt());
            self.gain += step;
            mid[i] = y * self.gain + under * low[i];
            side[i] = under * wide[i];
        }
        self.tone.settle();
        self.presence.settle();
    }
}
