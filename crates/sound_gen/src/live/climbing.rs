//! Engines from recorded climbs, dressed up the way an arcade machine does it.
//!
//! [`Tapes`] finds the note the motor has right now somewhere in recordings of the same motor going
//! up and down. A recording knows nothing about the throttle, so that is made here: closed, the
//! exhaust gets dull and quiet, open, it is bright, overdriven and kicks. Below it lies a bass in
//! step with the note, which no microphone next to an exhaust ever catches. And around it is what
//! belongs to the car: the turbo, the whine of the gears, pops when the throttle is shut.

use super::climb::Tapes;
use super::combustion::glide;
use super::engines::EngineId;
use super::levels::wanted;
use super::{Controls, EngineControls, Instrument, Records};
use crate::dsp::live::{Drift, Noise, Svf, between, ease, fall, sine, soft};
use crate::dsp::{SR, clamp01, db, inverse_lerp, lerp, smoothstep};
use crate::mix::Sample;
use std::sync::Arc;

/// Samples between two looks at the controls.
const BLOCK: usize = 64;
/// Level inside the overdrive, where 1 is where it bends.
const INSIDE: f32 = 0.19;
/// The recordings hiss above this many Hz, the more the higher the motor screams.
const HISS: f32 = 6000.0;
/// How much later the sound comes back from the sides of the player's own car, samples...
const WIDTH: usize = 523;
/// ...and how strong.
const WIDE: f32 = 0.34;

/// What the recordings of a motor lack.
struct Voicing {
    /// Its note at idle and at the top, Hz. The recordings go about three semitones higher, but up there
    /// even a V8 turns into a kazoo.
    span: (f32, f32),
    /// Bass under the note.
    sub: f32,
    /// Overdrive with the throttle open, dB.
    drive: f32,
    /// With the throttle shut nothing is left above this many Hz, and with it open above that many.
    dull: f32,
    open: f32,
    /// How much the hiss at high revs is turned down, 0..1.
    smooth: f32,
    turbo: f32,
    gears: f32,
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
    turbo: 0.0,
    gears: 0.0,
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
            span: (62.0, 185.0),
            drive: 6.0,
            dull: 2800.0,
            smooth: 0.6,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::RcBrushless => Voicing {
            span: (45.0, 285.0),
            sub: 0.26,
            gears: 0.45,
            ..PLAIN
        },
        EngineId::MuscleV8 => Voicing {
            span: (48.0, 270.0),
            pops: 1.0,
            ..PLAIN
        },
        EngineId::TurboSix => Voicing {
            span: (62.0, 280.0),
            sub: 0.28,
            turbo: 1.0,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::BlownV8 => Voicing {
            span: (60.0, 225.0),
            sub: 0.45,
            pops: 1.0,
            ..PLAIN
        },
        EngineId::OffroadDiesel => Voicing {
            span: (28.0, 150.0),
            ..DIESEL
        },
        EngineId::HaulerSix => Voicing {
            span: (30.0, 120.0),
            ..DIESEL
        },
        EngineId::CabOverV8 => Voicing {
            span: (36.0, 160.0),
            drive: 3.5,
            dull: 5000.0,
            ..PLAIN
        },
        EngineId::TankTwelve => Voicing {
            span: (42.0, 193.0),
            sub: 0.10,
            ..DIESEL
        },
        EngineId::LiftMotors => Voicing {
            span: (62.0, 300.0),
            sub: 0.35,
            gears: 0.27,
            ..PLAIN
        },
        EngineId::HoverFans => Voicing {
            span: (52.0, 150.0),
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
            gears: 0.16,
            ..PLAIN
        },
        EngineId::Mower => PLAIN,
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
    /// Of the note, 0..2: the bass has a voice an octave below it.
    turns: f32,
    fizz: Svf,
    tone: Svf,
    presence: Svf,
    drift: [Drift; 3],
    gain: f32,
    turbo: Turbo,
    gears: f32,
    pops: Pops,
    width: Width,
}

impl ClimbingMotor {
    /// `None` when nothing was recorded for this engine.
    pub fn new(id: EngineId, records: &Records, seed: u32) -> Option<Self> {
        let folder = id.recording()?;
        let climbs = records.climbs(&format!("engine/{folder}/tape"));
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
            turns: 0.0,
            fizz: Svf::new(HISS, 0.7),
            tone: Svf::new(8000.0, 0.6),
            presence: Svf::new(2300.0, 0.8),
            drift: [
                Drift::new(seed ^ 0x81),
                Drift::new(seed ^ 0x82),
                Drift::new(seed ^ 0x83),
            ],
            gain: 0.0,
            turbo: Turbo::new(seed),
            gears: 0.0,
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
        let common = db(wanted(self.id, rev, pull) + v.level) * alive;
        let loud = common * after * (1.0 + 0.35 * self.kick.min(1.0));
        let step = (loud - self.gain) / n as f32;
        let turn = hz / SR;
        // The bass sinks an octave below the note as that climbs.
        let bass = 0.36 * v.sub * Voicing::bass(hz) * (0.35 + 0.65 * pull);
        let (full, half) = (
            bass * lerp(1.0, 0.3, inverse_lerp(90.0, 200.0, hz)),
            bass * 0.7 * inverse_lerp(70.0, 130.0, hz),
        );
        for y in mid.iter_mut() {
            let x = INSIDE * *y;
            let x = x + hiss * self.fizz.high(x);
            let x = self.presence.bell(self.tone.low(x), bite);
            self.turns = (self.turns + turn) % 2.0;
            let low =
                full * sine(self.turns.fract()) + half * sine((0.5 * self.turns + 0.08).fract());
            self.gain += step;
            *y = soft((x + low) * hot) * self.gain;
        }

        let idling = db(wanted(self.id, 0.0, 0.0)) * alive;
        if v.turbo > 0.0 {
            self.turbo.add(mid, pull, rev, 0.68 * v.turbo * idling);
        }
        if v.gears > 0.0 {
            let whine = 0.35 * v.gears * (0.25 + 0.75 * pull) * rev.powf(0.7) * idling;
            for y in mid.iter_mut() {
                self.gears = (self.gears + 4.0 * turn) % 1.0;
                *y += whine
                    * (sine((2.0 * self.gears).fract()) + 0.4 * sine((3.0 * self.gears).fract()));
            }
        }
        if v.pops > 0.0 {
            self.pops.add(mid, pull, rev, limp, v.pops * idling);
        }
        self.width.spread(mid, side);
        for filter in [&mut self.fizz, &mut self.tone, &mut self.presence] {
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

/// Whines behind the throttle.
struct Turbo {
    speed: f32,
    turns: f32,
    air: Svf,
    noise: Noise,
}

impl Turbo {
    fn new(seed: u32) -> Self {
        Self {
            speed: 0.0,
            turns: 0.0,
            air: Svf::new(2500.0, 0.7),
            noise: Noise::new(seed ^ 0x70b0),
        }
    }

    fn add(&mut self, out: &mut [f32], pull: f32, rev: f32, level: f32) {
        let n = out.len();
        let wanted = pull * (0.25 + 0.75 * rev);
        let tau = if wanted > self.speed { 0.30 } else { 0.12 };
        self.speed += (wanted - self.speed) * ease(tau, n);
        let turn = (1500.0 + 6500.0 * self.speed) / SR;
        let whine = self.speed.powf(1.6) * level;
        for y in out {
            self.turns = (self.turns + turn) % 1.0;
            let hiss = self.air.high(self.noise.white());
            *y += whine * (sine(self.turns) + 0.25 * hiss);
        }
        self.air.settle();
    }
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
            takes: records
                .takes("engine/pops")
                .map(|r| r.sample.clone())
                .collect(),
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

    #[test]
    fn a_turbo_whines_a_while_after_the_throttle_opened() {
        let mut turbo = Turbo::new(1);
        let mut heard = |pull: f32, seconds: f32| {
            let mut out = vec![0.0; (seconds * SR) as usize];
            for block in out.chunks_mut(BLOCK) {
                turbo.add(block, pull, 0.9, 1.0);
            }
            let power = out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32;
            power.sqrt()
        };
        let (still, starting, spooled) = (heard(0.0, 0.2), heard(1.0, 0.1), heard(1.0, 1.5));
        assert!(still < 1e-3, "{still}");
        assert!(spooled > 3.0 * starting, "{starting}, then {spooled}");
    }
}
