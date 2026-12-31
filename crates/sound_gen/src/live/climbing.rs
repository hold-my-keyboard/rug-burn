//! Engines from recorded climbs, dressed up the way an arcade machine does it.
//!
//! [`Tapes`] finds the note the motor has right now somewhere in recordings of the same motor going
//! up and down. A recording knows nothing about the throttle, so that is made here: closed, the
//! exhaust gets dull and quiet, open, it is bright, overdriven and kicks. Its deepest note, of which a
//! microphone next to an exhaust catches little, is lifted by a filter that follows it. And when the
//! throttle is shut, recorded pops go off.

use super::climb::Tapes;
use super::engines::EngineId;
use super::{Controls, EngineControls, Instrument, Records};
use crate::dsp::live::{Drift, Noise, Svf, between, ease, fall, soft};
use crate::dsp::{SR, clamp01, db, lerp, smoothstep};
use crate::mix::Sample;
use std::sync::Arc;

/// Bangs in the exhaust.
const POPS: &str = "engine/pops";

/// Samples between two looks at the controls.
const BLOCK: usize = 64;
/// Level inside the overdrive, where 1 is where it bends.
const INSIDE: f32 = 0.19;
/// The recordings hiss above this many Hz, the more the higher the motor screams.
const HISS: f32 = 6000.0;
/// How far the note of a motor is lifted at most, as a factor on top of 1.
const BODY: f32 = 2.2;
/// How much later the sound comes back from the sides of the player's own car, samples...
const WIDTH: usize = 523;
/// ...and how strong.
const WIDE: f32 = 0.34;

/// How the recordings of a motor are played.
struct Voicing {
    /// Its note at idle and at the top, Hz. The recordings go about three semitones higher, but up there
    /// even a V8 turns into a kazoo.
    span: (f32, f32),
    /// How much its note is lifted out of the recording.
    sub: f32,
    /// Overdrive with the throttle open, dB.
    drive: f32,
    /// With the throttle shut nothing is left above this many Hz, and with it open above that many.
    dull: f32,
    open: f32,
    /// How much the hiss at high revs is turned down, 0..1.
    smooth: f32,
    pops: f32,
    /// Brings it to the common loudness, dB.
    level: f32,
}

const PLAIN: Voicing = Voicing {
    span: (50.0, 300.0),
    sub: 0.37,
    drive: 4.5,
    dull: 3400.0,
    open: 16_500.0,
    smooth: 1.0,
    pops: 0.0,
    level: 0.0,
};
/// Diesels knock: the clatter must stay, and overdrive makes mud of it.
const DIESEL: Voicing = Voicing {
    sub: 0.12,
    drive: 1.0,
    dull: 9000.0,
    smooth: 0.3,
    ..PLAIN
};

fn voicing(id: EngineId) -> Voicing {
    match id {
        EngineId::AirCooledTwin => Voicing {
            span: (74.0, 210.0),
            drive: 6.0,
            dull: 2800.0,
            smooth: 0.6,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::RcBrushless => Voicing {
            span: (43.0, 235.0),
            sub: 0.26,
            ..PLAIN
        },
        EngineId::MuscleV8 => Voicing {
            span: (42.0, 210.0),
            pops: 1.0,
            ..PLAIN
        },
        EngineId::TurboSix => Voicing {
            span: (42.0, 300.0),
            sub: 0.28,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::BlownV8 => Voicing {
            span: (60.0, 290.0),
            sub: 0.45,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::OffroadDiesel => Voicing {
            span: (27.0, 160.0),
            ..DIESEL
        },
        EngineId::HaulerSix => Voicing {
            span: (26.0, 172.0),
            ..DIESEL
        },
        EngineId::CabOverV8 => Voicing {
            span: (27.0, 145.0),
            drive: 3.5,
            dull: 5000.0,
            ..PLAIN
        },
        EngineId::TankTwelve => Voicing {
            span: (28.0, 178.0),
            sub: 0.10,
            ..DIESEL
        },
        EngineId::LiftMotors => Voicing {
            span: (42.0, 195.0),
            sub: 0.35,
            ..PLAIN
        },
        EngineId::HoverFans => Voicing {
            span: (39.0, 172.0),
            sub: 0.26,
            ..PLAIN
        },
        // Its note is the ticking of the spring, three octaves up.
        EngineId::Clockwork => Voicing {
            span: (56.0, 400.0),
            // Tin gears are nothing but rattle: the weight has to come from here.
            sub: 1.1,
            drive: 7.0,
            dull: 2600.0,
            open: 5200.0,
            ..PLAIN
        },
    }
}

impl Voicing {
    /// The note at a speed of 0..1. A real motor climbs evenly in turns; to the ear that is a jump at
    /// the bottom and nothing at the top, so it goes a third of the way towards even steps in notes.
    fn note(&self, rev: f32) -> f32 {
        let (low, high) = self.span;
        let octaves = (high / low).log2();
        let turns = (1.0 + (high / low - 1.0) * rev).log2();
        low * (0.35 * rev * octaves + 0.65 * turns).exp2()
    }

    /// How loud the bass is at a note: a car body carries 60 Hz best.
    fn bass(hz: f32) -> f32 {
        const AT: [(f32, f32); 4] = [(25.0, 0.5), (60.0, 1.0), (130.0, 0.8), (240.0, 0.25)];
        let after = AT.iter().position(|(f, _)| *f > hz);
        match after {
            Some(0) => AT[0].1,
            None => AT[AT.len() - 1].1,
            Some(i) => {
                let ((f0, a), (f1, b)) = (AT[i - 1], AT[i]);
                lerp(a, b, (hz - f0) / (f1 - f0))
            }
        }
    }
}

/// Name of the recording of a motor.
fn tape(id: EngineId) -> String {
    format!("engine/{}/tape", id.recording())
}

/// Names of all recordings that motors play.
pub fn names() -> impl Iterator<Item = String> {
    EngineId::ALL.into_iter().map(tape).chain([POPS.to_owned()])
}

pub struct ClimbingMotor {
    id: EngineId,
    voicing: Voicing,
    tapes: Tapes,
    target: EngineControls,
    now: EngineControls,
    fresh: bool,
    /// The throttle, which answers faster than everything in `now`.
    pull: f32,
    kick: f32,
    body: Svf,
    fizz: Svf,
    tone: Svf,
    presence: Svf,
    drift: [Drift; 3],
    gain: f32,
    pops: Pops,
    width: Width,
}

impl ClimbingMotor {
    /// `None` when nothing was recorded for this engine.
    pub fn new(id: EngineId, records: &Records, seed: u32) -> Option<Self> {
        let climbs = records.climbs(&tape(id));
        let tapes = Tapes::new(climbs.to_vec(), seed)?;
        Some(Self {
            id,
            voicing: voicing(id),
            tapes,
            target: EngineControls::default(),
            now: EngineControls::default(),
            fresh: true,
            pull: 0.0,
            kick: 0.0,
            body: Svf::new(80.0, 0.9),
            fizz: Svf::new(HISS, 0.7),
            tone: Svf::new(8000.0, 0.6),
            presence: Svf::new(2300.0, 0.8),
            drift: [
                Drift::new(seed ^ 0x81),
                Drift::new(seed ^ 0x82),
                Drift::new(seed ^ 0x83),
            ],
            gain: 0.0,
            pops: Pops::new(records, seed),
            width: Width::new(),
        })
    }

    fn part(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let n = mid.len();
        glide(&mut self.now, &self.target, n);
        let c = self.now;
        let v = &self.voicing;
        let rev = clamp01(c.rpm);
        let was = self.pull;
        let throttle = clamp01(self.target.load + 0.35 * self.target.boost);
        self.pull += (throttle - was) * ease(0.012, n);
        let pull = self.pull;
        self.kick = self.kick * fall(0.05).powi(n as i32) + (pull - was).max(0.0);

        let limp = smoothstep(0.35, 1.0, c.damage);
        let hunting = 0.004 * self.drift[0].advance(2.1, n);
        let sick = 0.035 * limp * self.drift[1].advance(7.0, n);
        let dying = smoothstep(0.0, 0.75, c.spark).max(0.05);
        let hz = v.note(rev) * (1.0 + hunting + sick + 0.05 * c.boost) * dying;
        self.tapes.play(hz.log2(), mid);

        // Off the throttle dull and quiet, on it bright and overdriven. An idle keeps its clatter.
        let idle = 1.0 - smoothstep(0.03, 0.22, rev);
        let open = pull.sqrt().max(0.6 * idle);
        self.tone.tune(v.dull * (v.open / v.dull).powf(open), 0.6);
        let bite = lerp(1.0, db(2.5), pull);
        let hiss = (db(-12.0) - 1.0) * v.smooth * (0.5 + 0.45 * smoothstep(0.45, 1.0, rev));
        let hot = db(v.drive * (0.3 + 0.7 * pull) + 2.0 * c.boost);
        let after = 1.0 / (INSIDE * hot.powf(0.55));
        // Coughs when it is badly hurt.
        let cough = 1.0 - 0.75 * limp * smoothstep(0.45, 0.8, self.drift[2].advance(10.0, n));
        let alive = cough * smoothstep(0.02, 0.3, c.spark) * self.id.standing(rev, pull);
        let common = db(self.id.loudness(rev, pull) + v.level) * alive;
        let loud = common * after * (1.0 + 0.35 * self.kick.min(1.0));
        let step = (loud - self.gain) / n as f32;
        // The note of a fast motor is no bass any more.
        self.body.tune(hz.clamp(35.0, 170.0), 0.9);
        let lift = 1.0 + BODY * v.sub * Voicing::bass(hz) * (0.35 + 0.65 * pull);
        for y in mid.iter_mut() {
            let x = INSIDE * *y;
            let x = x + hiss * self.fizz.high(x);
            let x = self.body.bell(x, lift);
            let x = self.presence.bell(self.tone.low(x), bite);
            self.gain += step;
            *y = soft(x * hot) * self.gain;
        }

        if v.pops > 0.0 {
            let idling = db(self.id.loudness(0.0, 0.0)) * alive;
            self.pops.add(mid, pull, rev, limp, v.pops * idling);
        }
        self.width.spread(mid, side);
        for filter in [
            &mut self.fizz,
            &mut self.body,
            &mut self.tone,
            &mut self.presence,
        ] {
            filter.settle();
        }
    }
}

impl Instrument for ClimbingMotor {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Engine(c) = controls {
            if self.fresh {
                self.now = *c;
                self.pull = clamp01(c.load + 0.35 * c.boost);
                self.fresh = false;
            }
            self.target = *c;
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        for (mid, side) in mid.chunks_mut(BLOCK).zip(side.chunks_mut(BLOCK)) {
            self.part(mid, side);
        }
    }
}

/// Moves every knob towards its target: quick enough to feel direct, slow enough not to step.
fn glide(now: &mut EngineControls, target: &EngineControls, n: usize) {
    let quick = ease(0.030, n);
    let slow = ease(0.12, n);
    now.rpm += (target.rpm - now.rpm) * quick;
    now.load += (target.load - now.load) * quick;
    now.boost += (target.boost - now.boost) * ease(0.06, n);
    now.damage += (target.damage - now.damage) * slow;
    let die = if target.spark < now.spark { 0.30 } else { 0.14 };
    now.spark += (target.spark - now.spark) * ease(die, n);
}

/// Bangs in the exhaust while the car pushes the motor.
struct Pops {
    takes: Vec<Arc<Sample>>,
    playing: [Option<Pop>; 2],
    /// Seconds since the throttle was shut, and until the next bang may come.
    shut: f32,
    wait: f32,
    noise: Noise,
}

#[derive(Clone, Copy)]
struct Pop {
    take: usize,
    at: f32,
    speed: f32,
    gain: f32,
}

impl Pops {
    fn new(records: &Records, seed: u32) -> Self {
        Self {
            takes: records.takes(POPS).cloned().collect(),
            playing: [None; 2],
            shut: 1e3,
            wait: 0.0,
            noise: Noise::new(seed ^ 0x9095),
        }
    }

    fn add(&mut self, out: &mut [f32], pull: f32, rev: f32, limp: f32, level: f32) {
        let time = out.len() as f32 / SR;
        self.wait -= time;
        self.shut = if pull < 0.08 { self.shut + time } else { 0.0 };
        let crackles = rev > 0.3 && (0.04..1.1).contains(&self.shut);
        let often = if crackles { 13.0 * rev } else { 0.0 } + 5.0 * limp * rev;
        if self.wait <= 0.0 && !self.takes.is_empty() && self.noise.chance(often * time) {
            self.wait = lerp(0.05, 0.22, self.noise.unit());
            let pop = Pop {
                take: (self.noise.unit() * self.takes.len() as f32) as usize % self.takes.len(),
                at: 0.0,
                speed: lerp(0.8, 1.25, self.noise.unit()),
                gain: lerp(0.35, 1.0, self.noise.unit()) * (1.4 * rev).min(1.0) * db(10.0),
            };
            let free = self.playing.iter().position(Option::is_none).unwrap_or(0);
            self.playing[free] = Some(pop);
        }
        for slot in &mut self.playing {
            let Some(pop) = slot else { continue };
            let sample = &self.takes[pop.take];
            let tap = |i: usize| sample.data.get(i).map_or(0.0, |x| f32::from(*x));
            let step = pop.speed * sample.rate / SR;
            let gain = pop.gain * level * sample.gain;
            for y in out.iter_mut() {
                let i = pop.at as usize;
                let before = if i == 0 { 0.0 } else { tap(i - 1) };
                *y += gain * between(before, tap(i), tap(i + 1), tap(i + 2), pop.at.fract());
                pop.at += step;
            }
            if pop.at as usize >= sample.data.len() {
                *slot = None;
            }
        }
    }
}

/// Gives the player's own car some width: what comes back a moment later is louder on the left at some
/// notes and on the right at others. Both ears together hear the plain motor.
struct Width {
    line: Box<[f32; WIDTH]>,
    at: usize,
    cut: Svf,
}

impl Width {
    fn new() -> Self {
        Self {
            line: Box::new([0.0; WIDTH]),
            at: 0,
            cut: Svf::new(260.0, 0.7),
        }
    }

    fn spread(&mut self, mid: &[f32], side: &mut [f32]) {
        for (x, side) in mid.iter().zip(side) {
            *side = WIDE * self.line[self.at];
            // The bass stays in the middle.
            self.line[self.at] = self.cut.high(*x);
            self.at = (self.at + 1) % WIDTH;
        }
        self.cut.settle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_climbs_from_idle_to_the_top_and_never_falls() {
        for id in EngineId::ALL {
            let v = voicing(id);
            assert!((v.note(0.0) - v.span.0).abs() < 0.1);
            assert!((v.note(1.0) - v.span.1).abs() < 0.5);
            let notes: Vec<f32> = (0..=50).map(|i| v.note(i as f32 / 50.0)).collect();
            assert!(notes.windows(2).all(|w| w[1] > w[0]), "{id:?}");
        }
    }
}
