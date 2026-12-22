//! Petrol and diesel engines, built up the way the real sound is.
//!
//! Every cylinder that fires lets a puff of hot gas into its bank's exhaust. The puffs run through two
//! pipes (header and tail), which ring at their own notes, then through a muffler. Which cylinder
//! fires into which bank, and when, is what makes a V8 burble and an inline four buzz; nothing here is
//! a filtered sawtooth. The intake breathes in the same rhythm, and turbo, blower, gears, injector
//! clatter, overrun pops and misfires are added where the engine has them.

use super::levels::LevelGrid;
use super::{Controls, EngineControls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, Tube, ease, fall, sine, soft};
use crate::dsp::{SR, clamp01, lerp, smoothstep};

/// A resonance: centre in Hz, sharpness, linear gain at the centre.
pub type Formant = (f32, f32, f32);

/// The character of one engine.
#[derive(Debug)]
pub struct Combustion {
    pub idle: f32,
    pub redline: f32,
    /// When each cylinder fires, as a share of the two-turn cycle, and into which bank (0 or 1).
    pub firing: &'static [(f32, usize)],
    /// Pipe lengths per bank in metres.
    pub header: [f32; 2],
    pub tail: [f32; 2],
    /// How much of the wave the open ends throw back: header, tail.
    pub reflect: [f32; 2],
    /// Highs above this die in the pipes, Hz.
    pub pipe_hz: f32,
    /// How much a strong pressure wave steepens on its way out: bark and rasp under load.
    pub bark: f32,
    /// Loudness of each bank at the listener: uneven banks bring out the burble.
    pub banks: [f32; 2],
    /// Muffler: low-pass at full load, Hz, and how much goes past it, 0..1.
    pub muffler_hz: f32,
    pub open: f32,
    /// Unevenness from one puff to the next at idle.
    pub lope: f32,
    /// Hiss of the gas in each puff.
    pub gas: f32,
    /// Overdrive under load: rasp.
    pub grit: f32,
    pub formants: [Formant; 3],
    /// The breathing: resonance of the air box and its share of the sound at full throttle.
    pub intake: Formant,
    /// Injector and combustion clatter.
    pub clatter: f32,
    pub turbo: f32,
    /// Roots blower whine.
    pub blower: f32,
    /// Chance of an overrun pop per puff.
    pub pops: f32,
    /// Compression brake on the overrun.
    pub jake: f32,
    /// Gear whine at full speed.
    pub gears: f32,
}

#[derive(Debug)]
struct Bank {
    slow: f32,
    fast: f32,
    /// Loudness of a pop still burning in the pipe.
    pop: f32,
    /// Unburnt fuel left by a misfire; the next puff lights it.
    unburnt: f32,
    header: Tube,
    tail: Tube,
}

pub struct CombustionEngine {
    spec: &'static Combustion,
    levels: LevelGrid,
    target: EngineControls,
    now: EngineControls,
    noise: Noise,
    drift: [Drift; 2],
    /// Position in the two-turn cycle, 0..1.
    cycle: f32,
    next: usize,
    banks: [Bank; 2],
    /// Decay factors of a puff, and the factor that makes its peak 1.
    puff: (f32, f32, f32),
    muffler: Svf,
    formants: [Svf; 3],
    intake: Svf,
    intake_high: Svf,
    breath: f32,
    breath_fall: f32,
    knock: [Mode; 4],
    knock_in: f32,
    rattle: [Mode; 3],
    rumble_cut: Svf,
    /// Turbine speed, 0..1, always late.
    spool: f32,
    dump: f32,
    dump_age: f32,
    whine: [f32; 4],
    gas_band: Svf,
    whistle_band: Svf,
    /// Seconds since the engine last pulled hard, for the overrun.
    lifted: f32,
    gain: f32,
}

const KNOCK_MODES: [(f32, f32); 4] = [
    (1130.0, 0.0032),
    (1910.0, 0.0026),
    (2870.0, 0.0021),
    (4350.0, 0.0014),
];
const RATTLE_MODES: [(f32, f32); 3] = [(870.0, 0.018), (1490.0, 0.012), (2630.0, 0.009)];

impl CombustionEngine {
    pub fn new(spec: &'static Combustion, levels: LevelGrid, seed: u32) -> Self {
        let bank = |i: usize| Bank {
            slow: 0.0,
            fast: 0.0,
            pop: 0.0,
            unburnt: 0.0,
            header: Tube::new(spec.header[i], spec.reflect[0], spec.pipe_hz)
                .steepened(6.0 * spec.bark),
            tail: Tube::new(spec.tail[i], spec.reflect[1], spec.pipe_hz * 0.8)
                .steepened(16.0 * spec.bark),
        };
        let mut noise = Noise::new(seed);
        Self {
            spec,
            levels,
            target: EngineControls::default(),
            now: EngineControls::default(),
            drift: [Drift::new(seed ^ 0x51), Drift::new(seed ^ 0xa7)],
            cycle: 0.0,
            next: 0,
            banks: [bank(0), bank(1)],
            puff: (0.0, 0.0, 1.0),
            muffler: Svf::new(spec.muffler_hz, 0.7),
            formants: spec.formants.map(|(hz, q, _)| Svf::new(hz, q)),
            intake: Svf::new(spec.intake.0, spec.intake.1),
            intake_high: Svf::new(spec.intake.0 * 2.6, spec.intake.1 * 1.3),
            breath: 0.0,
            breath_fall: 0.0,
            knock: KNOCK_MODES.map(|(hz, tau)| Mode::new(hz * lerp(0.94, 1.06, noise.unit()), tau)),
            knock_in: 0.0,
            rattle: RATTLE_MODES.map(|(hz, tau)| Mode::new(hz * lerp(0.9, 1.1, noise.unit()), tau)),
            rumble_cut: Svf::new(30.0, 0.7),
            spool: 0.0,
            dump: 0.0,
            dump_age: 9.0,
            whine: [0.0; 4],
            gas_band: Svf::new(1500.0, 0.6),
            whistle_band: Svf::new(5000.0, 5.0),
            lifted: 9.0,
            gain: 0.0,
            noise,
        }
    }

    /// One cylinder fires (or fails to). `late` is how far into this sample it happened, 0..1.
    fn fire(&mut self, bank: usize, late: f32, strength: f32, rev: f32) {
        let spec = self.spec;
        let c = self.now;
        let lope = lerp(spec.lope, 0.05, clamp01(rev * 2.2 + c.load * 0.5));
        let mut puff = strength * (1.0 + self.noise.white() * lope);
        let weak = smoothstep(0.35, 1.0, c.damage) * 0.22 + smoothstep(0.82, 1.0, c.heat) * 0.08;
        let b = &mut self.banks[bank];
        if self.noise.chance(weak) {
            puff *= 0.06;
            b.unburnt = 1.0;
        } else if b.unburnt > 0.0 {
            puff *= 1.5;
            b.pop += 0.5 * strength;
            b.unburnt = 0.0;
        }
        // Lifting off at high revs: fuel burns in the pipe, for a second or two.
        let overrun = (1.0 - c.load * 5.0).max(0.0)
            * smoothstep(0.35, 0.75, rev)
            * (1.0 - smoothstep(0.7, 1.8, self.lifted));
        if self.noise.chance(spec.pops * overrun * c.spark) {
            let bang = lerp(0.25, 0.85, self.noise.unit().powi(2));
            b.pop += bang;
            puff += bang * 0.7;
        }
        // The exhaust valves of a braking diesel let compressed air out with a crack.
        let brake = spec.jake * (1.0 - c.load * 4.0).max(0.0) * smoothstep(0.35, 0.6, rev);
        puff = lerp(puff, 0.85 + 0.2 * self.noise.white(), brake * c.spark);
        let (slow, fast, _) = self.puff;
        b.slow += puff * (1.0 - late * (1.0 - slow));
        b.fast += puff * (1.0 - late * (1.0 - fast));
        self.breath += 1.0;
        if spec.clatter > 0.0 {
            let hard = lerp(1.0, 0.45, rev) * (0.55 + 0.45 * c.load) * c.spark;
            self.knock_in += hard * (1.0 + 0.5 * self.noise.white());
        }
        // Loose sheet metal jumps with some of the puffs.
        if c.damage > 0.3 && self.noise.chance(0.35 * c.damage) {
            let kick = 0.5 * c.damage * self.noise.white();
            for mode in &mut self.rattle {
                mode.tick(kick);
            }
        }
    }
}

impl Instrument for CombustionEngine {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Engine(c) = controls {
            if self.gain == 0.0 && self.cycle == 0.0 {
                self.now = *c;
            }
            self.target = *c;
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let spec = self.spec;
        let n = mid.len();
        let dt = n as f32 / SR;
        let was_loaded = self.now.load;
        glide(&mut self.now, &self.target, n);
        let c = self.now;
        self.lifted = if c.load > 0.35 { 0.0 } else { self.lifted + dt };

        // Speed of the crankshaft.
        let rev = clamp01(c.rpm);
        let hunting = self.drift[0].advance(2.3, n) * lerp(0.035, 0.004, clamp01(rev * 3.0));
        let sick = self.drift[1].advance(7.0, n) * 0.03 * smoothstep(0.4, 1.0, c.damage);
        let rpm = lerp(spec.idle, spec.redline, rev)
            * (1.0 + hunting + sick + 0.03 * c.boost)
            * smoothstep(0.0, 0.75, c.spark).max(0.02);
        let step = rpm / 120.0 / SR;
        let degree = 1.0 / (6.0 * rpm.max(60.0));
        let rise = 0.000_16 + 5.0 * degree * lerp(1.0, 0.6, c.load);
        let decay = 0.000_7 + 24.0 * degree;
        self.puff = (fall(decay), fall(rise), {
            let peak_at = (decay / rise).ln() * decay * rise / (decay - rise);
            1.0 / ((-peak_at / decay).exp() - (-peak_at / rise).exp()).max(0.05)
        });
        self.breath_fall = fall(34.0 * degree);

        let pull = clamp01(c.load + 0.35 * c.boost);
        let strength = lerp(0.30, 1.0, pull.powf(0.8)) * lerp(0.10, 1.0, c.spark);
        let muffler = spec.muffler_hz * lerp(0.5, 1.0, pull) * lerp(0.75, 1.1, rev);
        self.muffler.tune(muffler, 0.75);
        let open = spec.open * lerp(0.35, 1.0, pull) + 0.35 * smoothstep(0.5, 1.0, c.damage);
        let drive = 1.0 + spec.grit * (0.25 + pull) * (0.4 + 0.6 * rev);
        let gas = spec.gas * lerp(0.35, 1.0, pull) * (1.0 + 0.8 * c.boost);
        let breathing = spec.intake.2 * pull.powf(1.4) * c.spark;
        let pop_fall = fall(0.0045);
        self.gas_band.tune(lerp(900.0, 2600.0, rev), 0.55);

        // Turbine: spins up late, whistles, and sighs when the throttle closes.
        let wanted = pull * smoothstep(0.08, 0.6, rev) * c.spark;
        let lag = if wanted > self.spool { 0.42 } else { 0.75 };
        self.spool += (wanted - self.spool) * ease(lag, n);
        let lifted = was_loaded > 0.3 && self.target.load < 0.15;
        if spec.turbo > 0.0 && lifted && self.spool > 0.35 && self.dump_age > 0.6 {
            self.dump = self.spool;
            self.dump_age = 0.0;
        }
        self.dump_age += dt;
        let whistle_hz = lerp(1900.0, 8200.0, self.spool.powf(0.8));
        let whistle = spec.turbo * 0.05 * self.spool * self.spool;
        let sigh_hz = lerp(4600.0, 1500.0, clamp01(self.dump_age * 3.0));
        self.whistle_band.tune(
            if self.dump_age < 0.6 {
                sigh_hz
            } else {
                whistle_hz
            },
            if self.dump_age < 0.6 { 1.1 } else { 6.0 },
        );
        let sigh = spec.turbo * 0.55 * self.dump * (-self.dump_age / 0.16).exp();
        let flutter_hz = lerp(34.0, 22.0, clamp01(self.dump_age * 3.0));

        let blower_hz = rpm / 60.0 * 2.0 * 3.0 * 1.35;
        let blower = spec.blower * 0.16 * lerp(0.25, 1.0, pull) * rev.powf(0.7) * c.spark;
        let gear_hz = c.speed.abs() * 8.6 + 1.0;
        let gears = spec.gears * 0.05 * smoothstep(4.0, 60.0, c.speed.abs()) * lerp(0.4, 1.0, pull);
        let hiss = 0.05 * c.boost + 0.02 * smoothstep(0.8, 1.0, c.heat);

        let wanted_gain = self.levels.gain(rev, pull) * smoothstep(0.02, 0.25, c.spark);
        let gain_step = (wanted_gain - self.gain) / n as f32;
        let per_sample = 1.0 / SR;
        let mut puffs = spec.firing;
        if puffs.is_empty() {
            puffs = &[(0.0, 0)];
        }

        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            self.cycle += step;
            loop {
                if self.next >= puffs.len() {
                    if self.cycle < 1.0 {
                        break;
                    }
                    self.cycle -= 1.0;
                    self.next = 0;
                }
                let (at, bank) = puffs[self.next];
                if self.cycle < at {
                    break;
                }
                let late = clamp01((self.cycle - at) / step.max(1e-9));
                self.fire(bank, late, strength, rev);
                self.next += 1;
            }

            let (slow, fast, norm) = self.puff;
            let mut out = [0.0f32; 2];
            for (b, y) in self.banks.iter_mut().zip(&mut out) {
                b.slow *= slow;
                b.fast *= fast;
                b.pop *= pop_fall;
                let flow = (b.slow - b.fast) * norm;
                let hot = self.noise.white();
                let x = flow + hot * (gas * flow + 1.4 * b.pop);
                *y = b.tail.tick(b.header.tick(x));
            }
            let sum = out[0] * spec.banks[0] + out[1] * spec.banks[1];
            let quiet = self.muffler.low(sum);
            let mut y = lerp(quiet, sum, open);
            // A little bias makes the overdrive lopsided, like pressure waves in a pipe.
            y = (soft(y * drive + 0.18) - 0.178) / drive.sqrt();

            self.breath *= self.breath_fall;
            let air = self.noise.white();
            let gulp = self.breath * (0.55 + 0.45 * air);
            y += breathing * (self.intake.band(gulp) + 0.35 * self.intake_high.band(gulp));

            if spec.clatter > 0.0 {
                let mut tick = 0.0;
                for mode in &mut self.knock {
                    tick += mode.tick(self.knock_in);
                }
                self.knock_in = 0.0;
                y += tick * 0.055 * spec.clatter;
            }
            if c.damage > 0.3 {
                y += 0.05 * self.rattle.iter_mut().map(|m| m.tick(0.0)).sum::<f32>();
            }
            for (filter, formant) in self.formants.iter_mut().zip(&spec.formants) {
                y = filter.bell(y, formant.2);
            }

            if spec.turbo > 0.0 {
                self.whine[0] = (self.whine[0] + whistle_hz * per_sample).fract();
                let band = self.whistle_band.band(air);
                self.whine[1] = (self.whine[1] + flutter_hz * per_sample).fract();
                let flap = 0.55 + 0.45 * sine(self.whine[1]);
                y += whistle * (0.55 * sine(self.whine[0]) + 1.5 * band) + sigh * flap * band;
            }
            if spec.blower > 0.0 {
                self.whine[2] = (self.whine[2] + blower_hz * per_sample).fract();
                let p = self.whine[2];
                let tone = sine(p) + 0.55 * sine(2.0 * p + 0.2) + 0.32 * sine(3.0 * p + 0.6);
                y += blower * tone * (0.8 + 0.2 * air + 0.25 * (out[0] + out[1]).clamp(-1.0, 1.0));
            }
            if gears > 1e-4 {
                self.whine[3] = (self.whine[3] + gear_hz * per_sample).fract();
                let p = self.whine[3];
                y += gears * (sine(p) + 0.5 * sine(2.0 * p) + 0.25 * sine(3.0 * p));
            }
            y += hiss * self.gas_band.high(air);
            let y = self.rumble_cut.high(y);
            self.gain += gain_step;
            *m = y * self.gain;
            *s = 0.5 * (out[0] - out[1]) * self.gain;
        }
        self.tidy();
    }
}

impl CombustionEngine {
    fn tidy(&mut self) {
        for filter in self
            .formants
            .iter_mut()
            .chain([&mut self.muffler, &mut self.intake, &mut self.intake_high])
            .chain([&mut self.rumble_cut, &mut self.gas_band])
        {
            filter.settle();
        }
        for mode in self.knock.iter_mut().chain(&mut self.rattle) {
            mode.settle();
        }
        for bank in &mut self.banks {
            bank.slow += 1e-20;
            bank.fast += 1e-20;
        }
    }
}

/// Moves every knob towards its target: quick enough to feel direct, slow enough not to step.
pub fn glide(now: &mut EngineControls, target: &EngineControls, n: usize) {
    let quick = ease(0.030, n);
    let slow = ease(0.12, n);
    now.rpm += (target.rpm - now.rpm) * quick;
    now.load += (target.load - now.load) * quick;
    now.boost += (target.boost - now.boost) * ease(0.06, n);
    now.heat += (target.heat - now.heat) * slow;
    now.damage += (target.damage - now.damage) * slow;
    let die = if target.spark < now.spark { 0.30 } else { 0.14 };
    now.spark += (target.spark - now.spark) * ease(die, n);
    now.speed += (target.speed - now.speed) * quick;
    now.servo += (target.servo - now.servo) * ease(0.02, n);
}
