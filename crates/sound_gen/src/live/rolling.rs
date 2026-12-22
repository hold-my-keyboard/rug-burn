//! Tyres and tracks from recordings: a loop for rolling and one for sliding on every floor.
//!
//! The synthesised tyres run along. They bring what depends on the way driven and not on the time:
//! joints of the floorboards, crumbs, flat tyres, single track links. On a floor without a recording
//! they play alone.

use super::floors::{Floor, Tyre, TyreSound};
use super::ground::{FULL_SPEED, Ground, GroundControls, SLIDES, slip_ease};
use super::tape::Reel;
use super::tracks::Tracks;
use super::{Controls, Instrument, Records};
use crate::dsp::live::{Drift, Noise, Svf, ease, sine};
use crate::dsp::{SR, clamp01, db, lerp, smoothstep};

/// Longest stretch rendered in one go.
const PART: usize = 256;

/// Name in the library and loudness in dB of rolling at [`FULL_SPEED`] and of a full slide.
const FLOORS: [(&str, f32, f32); Floor::ALL.len()] = [
    ("hardwood", -20.0, -13.0),
    ("carpet", -24.5, -16.5),
    ("fabric", -28.0, -20.0),
    ("plastic_track", -18.0, -13.0),
    ("cardboard", -23.5, -15.0),
    ("paper", -24.0, -15.0),
    ("metal", -21.5, -13.0),
    ("hard_plastic", -18.0, -13.0),
    ("glass", -24.0, -13.5),
    ("rubber", -29.0, -15.5),
    ("soda", -20.0, -14.0),
    ("oil", -21.5, -15.5),
    ("glue", -21.5, -17.0),
];

/// Note in Hz on which rubber sings when it begins to slide and when it slides as hard as it can, how much louder
/// that is than the rush around it, as a factor, and how narrow. Much more of it whistles.
const HOWL: (f32, f32) = (620.0, 1150.0);
const HOWL_GAIN: f32 = 2.5;
const HOWLS: f32 = 3.0;
const SINGS_LESS: f32 = 0.85;
/// Nothing above this many Hz in a gentle and in a hard slide: up there friction hisses like steam.
const BRIGHT: (f32, f32) = (2400.0, 6500.0);
/// What is left of a slide that goes on, as a factor.
const WORN: f32 = 0.5;

struct Surface {
    roll: Option<Reel>,
    skid: Option<Reel>,
    /// How much of the vehicle stands on it, 0..1: glides when the floor changes.
    share: f32,
}

pub struct RecordedGround {
    tyre: TyreSound,
    synth: Ground,
    surfaces: Vec<Surface>,
    target: GroundControls,
    now: GroundControls,
    fresh: bool,
    drift: [Drift; 3],
    knob: f32,
    /// How long the tyres have been sliding, 0 = just begun, 1 = for good.
    worn: f32,
    howl: Svf,
    tone: Svf,
}

impl RecordedGround {
    pub fn new(tyre: Tyre, records: &Records, seed: u32) -> Self {
        let mut noise = Noise::new(seed ^ 0x9d);
        let mut reel = |name: String| {
            let record = records.pick(&name, seed)?;
            Some(Reel::new(record.sample.clone(), noise.unit()))
        };
        let surfaces = FLOORS
            .iter()
            .map(|(name, ..)| Surface {
                roll: reel(format!("roll/{name}")),
                skid: reel(format!("skid/{name}")),
                share: 0.0,
            })
            .collect();
        Self {
            tyre: tyre.sound(),
            synth: Ground::new(tyre, seed),
            surfaces,
            target: GroundControls::default(),
            now: GroundControls::default(),
            fresh: true,
            drift: [0x61, 0x62, 0x63].map(|k| Drift::new(seed ^ k)),
            knob: 0.0,
            worn: 0.0,
            howl: Svf::new(HOWL.0, HOWLS),
            tone: Svf::new(BRIGHT.0, 0.6),
        }
    }
}

impl Instrument for RecordedGround {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Ground(c) = controls {
            if self.fresh {
                self.now = *c;
                self.surfaces[c.floor as usize].share = 1.0;
                self.fresh = false;
            }
            self.target = *c;
            let on = &self.surfaces[c.floor as usize];
            self.synth.leave_out(on.roll.is_some(), on.skid.is_some());
            self.synth.control(controls);
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        for (mid, side) in mid.chunks_mut(PART).zip(side.chunks_mut(PART)) {
            self.synth.render(mid, side);
            self.add(mid);
        }
    }
}

impl RecordedGround {
    fn add(&mut self, mid: &mut [f32]) {
        let n = mid.len();
        let t = self.target;
        self.now.speed += (t.speed - self.now.speed) * ease(0.03, n);
        self.now.slip += (t.slip - self.now.slip) * slip_ease(t.slip > self.now.slip, n);
        self.now.press += (t.press - self.now.press) * ease(0.018, n);
        let c = self.now;
        let pace = c.speed / FULL_SPEED;
        let press = c.press.clamp(0.0, 2.0).sqrt();
        let size = lerp(0.65, 1.8, t.weight);
        let roll = self.tyre.roll * pace.powf(1.25).min(1.8) * press * size;
        let slide = smoothstep(SLIDES.0, SLIDES.1, c.slip) * smoothstep(3.0, 26.0, c.speed) * press;
        // A slide begins sharp and high and settles: what goes on for seconds is no news.
        let goal = if slide > 0.02 { 1.0 } else { 0.0 };
        self.worn += (goal - self.worn) * ease(if goal > self.worn { 0.55 } else { 0.35 }, n);
        let chirp = 1.0 + 0.14 * (1.0 - self.worn).powi(4);
        // Big tyres sound lower, fast ones higher, and no two seconds are alike.
        let heavy = lerp(1.12, 0.80, t.weight);
        let roll_speed =
            lerp(0.62, 1.30, clamp01(pace)) * heavy * (1.0 + 0.015 * self.drift[0].advance(1.7, n));
        let slide_speed = lerp(0.86, 1.16, clamp01(pace))
            * heavy
            * chirp
            * (1.0 + 0.05 * self.drift[1].advance(4.3, n));
        // Recorded friction is a rush. Rubber sings in it, higher the harder it slides.
        let hard = slide.min(1.0);
        let sings = lerp(HOWL.0, HOWL.1, hard) * heavy;
        self.howl
            .tune(sings * (1.0 + 0.14 * self.drift[2].advance(3.1, n)), HOWLS);
        self.tone.tune(lerp(BRIGHT.0, BRIGHT.1, hard), 0.6);
        let slide = SINGS_LESS * slide * lerp(1.0, WORN, self.worn);
        let knob_step = c.speed / self.tyre.knobs.0 / SR;
        let chop = self.tyre.knobs.1 * smoothstep(1.0, 8.0, c.speed);
        let change = ease(0.045, n);

        let mut rush = [0.0f32; PART];
        let rush = &mut rush[..n];
        let from = self.knob;
        for (i, surface) in self.surfaces.iter_mut().enumerate() {
            let goal = if i == t.floor as usize { 1.0 } else { 0.0 };
            let before = surface.share;
            surface.share += (goal - surface.share) * change;
            if before.max(surface.share) < 1e-3 {
                continue;
            }
            let step = (surface.share - before) / n as f32;
            let (_, roll_db, slide_db) = FLOORS[i];
            let (roll, slide) = (roll * db(roll_db), slide * db(slide_db));
            if let Some(reel) = surface.roll.as_mut().filter(|_| roll > 1e-5) {
                let mut share = before;
                let mut knob = from;
                for m in mid.iter_mut() {
                    share += step;
                    knob = (knob + knob_step).fract();
                    *m += roll * share * (1.0 + chop * sine(knob)) * reel.tick(roll_speed).0;
                }
            }
            if let Some(reel) = surface.skid.as_mut().filter(|_| slide > 1e-5) {
                let mut share = before;
                for x in rush.iter_mut() {
                    share += step;
                    *x += slide * share * reel.tick(slide_speed).0;
                }
            }
        }
        for (m, x) in mid.iter_mut().zip(rush) {
            *m += self.tone.low(self.howl.bell(*x, HOWL_GAIN));
        }
        self.knob = (from + knob_step * n as f32).fract();
        self.howl.settle();
        self.tone.settle();
    }
}

/// Track speeds in units/s at which the slow and the fast loop were recorded, and their loudness at
/// [`TOP_TRACK`].
const CLATTER: [(&str, f32, f32); 2] = [
    ("track/clatter", 13.0, -14.0),
    ("track/clatter_fast", 36.0, -14.0),
];
/// As fast as tanks get, units/s. A track that creeps only ticks.
const TOP_TRACK: f32 = 40.0;
/// How much of the synthesised links stays when there is a recording.
const LINKS: f32 = 0.55;

/// How much of the clank a floor swallows, 0..1.
fn swallows(floor: Floor) -> f32 {
    match floor {
        Floor::Fabric => 1.0,
        Floor::Carpet => 0.85,
        Floor::Rubber => 0.6,
        Floor::Paper | Floor::Cardboard => 0.3,
        Floor::Soda | Floor::Oil | Floor::Glue => 0.2,
        Floor::Hardwood
        | Floor::PlasticTrack
        | Floor::Metal
        | Floor::HardPlastic
        | Floor::Glass => 0.0,
    }
}

pub struct RecordedTracks {
    synth: Tracks,
    loops: [Option<Reel>; 2],
    target: GroundControls,
    speed: f32,
    gains: [f32; 2],
    /// See [`swallows`], gliding.
    soft: f32,
    dull: f32,
}

impl RecordedTracks {
    pub fn new(records: &Records, seed: u32) -> Self {
        Self {
            synth: Tracks::new(seed),
            loops: CLATTER.map(|(name, ..)| {
                let record = records.pick(name, seed)?;
                Some(Reel::new(
                    record.sample.clone(),
                    Noise::new(seed ^ 0x2f).unit(),
                ))
            }),
            target: GroundControls::default(),
            speed: 0.0,
            gains: [0.0; 2],
            soft: 0.0,
            dull: 0.0,
        }
    }
}

impl Instrument for RecordedTracks {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Ground(c) = controls {
            self.target = *c;
            self.synth.control(controls);
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        for (mid, side) in mid.chunks_mut(PART).zip(side.chunks_mut(PART)) {
            self.synth.render(mid, side);
            if self.loops.iter().any(Option::is_some) {
                self.add(mid, side);
            }
        }
    }
}

impl RecordedTracks {
    fn add(&mut self, mid: &mut [f32], side: &mut [f32]) {
        for x in mid.iter_mut().chain(side.iter_mut()) {
            *x *= LINKS;
        }
        let n = mid.len();
        let mut clank = [0.0f32; PART];
        let clank = &mut clank[..n];
        let t = self.target;
        let fastest = t.speed.abs() + 0.5 * t.turn.abs();
        self.speed += (fastest - self.speed) * ease(0.05, n);
        let v = self.speed;
        let pace = (v / TOP_TRACK).min(1.2).powf(0.8);
        let there = smoothstep(0.3, 3.0, v) * pace * t.press.clamp(0.0, 1.5).sqrt();
        self.soft += (swallows(t.floor) - self.soft) * ease(0.08, n);
        let there = there * db(-7.0 * self.soft);
        let fast = smoothstep(15.0, 32.0, v) * std::f32::consts::FRAC_PI_2;
        for (((reel, (_, at, level)), blend), gain) in self
            .loops
            .iter_mut()
            .zip(CLATTER)
            .zip([fast.cos(), fast.sin()])
            .zip(&mut self.gains)
        {
            let step = (there * blend * db(level) - *gain) / n as f32;
            if let Some(reel) = reel {
                let speed = (v / at).clamp(0.72, 1.34);
                for x in clank.iter_mut() {
                    *gain += step;
                    *x += *gain * reel.tick(speed).0;
                }
            }
        }
        // One-pole low-pass: open on wood, dull in the pile of a rug.
        let cutoff = lerp(14_000.0, 1100.0, self.soft.sqrt());
        let open = 1.0 - (-std::f32::consts::TAU * cutoff / SR).exp();
        for (m, x) in mid.iter_mut().zip(clank) {
            self.dull += open * (*x - self.dull);
            *m += self.dull;
        }
    }
}
