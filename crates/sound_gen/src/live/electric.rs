//! Electric drives: RC motors, the forklift's traction motor, hover fans.
//!
//! What you hear of an electric motor is not the shaft but its multiples: the pull of the magnets
//! (which grows with load), the brushes, and above all the gears meshing. The tones are locked to one
//! shaft angle, so they rise and fall together like the real thing.

use super::combustion::{Formant, glide};
use super::levels::LevelGrid;
use super::{Controls, EngineControls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, sine, soft};
use crate::dsp::{SR, clamp01, lerp, smoothstep};

/// One tone of the motor: multiple of the shaft speed (in steps of 0.05), loudness, and how much of it
/// needs load.
pub type Partial = (f32, f32, f32);

/// The shaft angle is counted over this many turns, so that tones between the whole multiples (the
/// sidebands of a gear) also come round without a jump.
const LAP: f64 = 20.0;

/// The character of one electric drive.
#[derive(Debug)]
pub struct Electric {
    /// Turns per second standing still (fans never stop) and flat out.
    pub rest_hz: f32,
    pub top_hz: f32,
    pub partials: &'static [Partial],
    /// Second motor, this much out of tune. 0 = only one.
    pub twin: f32,
    /// Shaft turns per turn of the wheels: a gear that is not quite round swells at that rate.
    pub reduction: f32,
    pub wobble: f32,
    /// Hash of the brushes.
    pub brush: f32,
    /// Speed controller singing while it pushes hard at low speed.
    pub pwm_hz: f32,
    pub pwm: f32,
    /// Moving air: loudness, centre at full speed in Hz.
    pub air: f32,
    pub air_hz: f32,
    /// Rubber skirt flapping on the ground, Hz. 0 = none.
    pub skirt_hz: f32,
    pub formants: [Formant; 3],
    pub grit: f32,
    /// The steering servo's zip.
    pub servo: f32,
}

pub struct ElectricDrive {
    spec: &'static Electric,
    levels: LevelGrid,
    target: EngineControls,
    now: EngineControls,
    fresh: bool,
    shaft: [f64; 2],
    wheel: f32,
    pwm: f32,
    servo: f32,
    skirt: f32,
    noise: Noise,
    drift: [Drift; 3],
    brush: Svf,
    air_low: Svf,
    air_high: Svf,
    formants: [Svf; 3],
    cut: Svf,
    tick: Mode,
    gain: f32,
}

impl ElectricDrive {
    pub fn new(spec: &'static Electric, levels: LevelGrid, seed: u32) -> Self {
        Self {
            spec,
            levels,
            target: EngineControls::default(),
            now: EngineControls::default(),
            fresh: true,
            shaft: [0.0; 2],
            wheel: 0.0,
            pwm: 0.0,
            servo: 0.0,
            skirt: 0.0,
            noise: Noise::new(seed),
            drift: [
                Drift::new(seed ^ 0x33),
                Drift::new(seed ^ 0x77),
                Drift::new(seed ^ 0xe1),
            ],
            brush: Svf::new(4000.0, 1.2),
            air_low: Svf::new(400.0, 0.6),
            air_high: Svf::new(1800.0, 0.6),
            formants: spec.formants.map(|(hz, q, _)| Svf::new(hz, q)),
            cut: Svf::new(60.0, 0.7),
            tick: Mode::new(1850.0, 0.006),
            gain: 0.0,
        }
    }
}

impl Instrument for ElectricDrive {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Engine(c) = controls {
            if self.fresh {
                self.now = *c;
                self.fresh = false;
            }
            self.target = *c;
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let spec = self.spec;
        let n = mid.len();
        glide(&mut self.now, &self.target, n);
        let c = self.now;
        let rev = clamp01(c.rpm);
        let pull = clamp01(c.load + 0.5 * c.boost);

        // Without power the shaft runs down with a falling whine; broken electronics make it stutter.
        let stutter = 1.0
            + 0.10 * smoothstep(0.35, 1.0, c.damage) * self.drift[0].advance(19.0, n)
            + 0.05 * (1.0 - c.spark) * self.drift[2].advance(31.0, n);
        let shaft_hz = lerp(spec.rest_hz, spec.top_hz, rev)
            * lerp(0.12, 1.0, c.spark)
            * stutter
            * (1.0 + 0.07 * c.boost);
        let turns = (shaft_hz / SR) as f64;
        let twin_turns = turns * f64::from(1.0 + spec.twin);
        let wheel_step = shaft_hz / spec.reduction.max(1.0) / SR;
        let slow_swell = 0.12 * self.drift[1].advance(3.1, n);

        // Loudness of every tone for this block; tones near the top of hearing fade out.
        let mut weights = [0.0f32; 12];
        for (w, (order, gain, loaded)) in weights.iter_mut().zip(spec.partials) {
            let top = 1.0 - smoothstep(13_000.0, 19_000.0, order * shaft_hz);
            let start = smoothstep(35.0, 150.0, order * shaft_hz);
            *w = gain * lerp(1.0, pull, *loaded) * top * start;
        }
        let used = spec.partials.len().min(weights.len());

        self.brush.tune((shaft_hz * 9.0).clamp(1800.0, 7500.0), 0.9);
        let brush = spec.brush * lerp(0.3, 1.0, pull) * smoothstep(0.01, 0.25, rev) * c.spark;
        let air_share = (shaft_hz / spec.top_hz).clamp(0.0, 1.3);
        let air = spec.air * air_share.powf(1.5);
        self.air_low
            .tune(spec.air_hz * lerp(0.35, 1.0, air_share), 0.55);
        self.air_high
            .tune(spec.air_hz * 3.4 * lerp(0.4, 1.0, air_share), 0.5);
        let pwm = spec.pwm * pull * (1.0 - smoothstep(0.05, 0.4, rev)) * c.spark;
        let pwm_step = spec.pwm_hz / SR;
        let servo = spec.servo * smoothstep(0.08, 0.9, c.servo) * c.spark;
        let servo_step = lerp(620.0, 1150.0, clamp01(c.servo)) / SR;
        let skirt_step = spec.skirt_hz * lerp(0.8, 1.25, rev) / SR;
        let drive = 1.0 + spec.grit * pull;
        let crackle = 0.0008 * (1.0 - c.spark) + 0.0003 * smoothstep(0.45, 1.0, c.damage);
        let over = 0.35 * c.boost;

        let loud = self.levels.gain(rev, pull) * lerp(0.25, 1.0, c.spark);
        let gain_step = (loud - self.gain) / n as f32;

        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            self.shaft[0] = lap(self.shaft[0] + turns);
            self.wheel = (self.wheel + wheel_step).fract();
            let swell = 1.0 + spec.wobble * sine(self.wheel) + slow_swell;
            let mut tone = 0.0;
            let at = self.shaft[0] as f32;
            for (w, (order, _, _)) in weights[..used].iter().zip(spec.partials) {
                tone += w * sine(at * order + 0.13 * order);
            }
            let mut width = 0.0;
            if spec.twin != 0.0 {
                self.shaft[1] = lap(self.shaft[1] + twin_turns);
                let at = self.shaft[1] as f32;
                let mut other = 0.0;
                for (w, (order, _, _)) in weights[..used].iter().zip(spec.partials) {
                    other += w * sine(at * order + 0.31 * order);
                }
                width = 0.4 * (tone - other);
                tone = 0.6 * (tone + other);
            }
            let white = self.noise.white();
            let commutator = sine(self.shaft[0] as f32 * 6.0);
            let sparks = commutator * commutator * commutator * commutator;
            let hash = self.brush.band(white) * (0.25 + sparks);
            let mut y = tone * swell + brush * hash;
            // Overdrive: the boost drags the magnets into saturation.
            y += over * tone * (0.6 + 0.4 * white);
            y = soft(y * drive) / drive.sqrt();
            if air > 1e-4 {
                self.skirt = (self.skirt + skirt_step).fract();
                let flap = if skirt_step > 0.0 {
                    0.72 + 0.28 * sine(self.skirt) * sine(self.skirt * 2.0 + 0.2)
                } else {
                    1.0
                };
                let wash = self.air_low.band(white) + 0.5 * self.air_high.band(white);
                y += air * wash * flap;
                width += air * 0.35 * (self.noise.white() * 0.4 - wash * 0.2);
            }
            if pwm > 1e-4 {
                self.pwm = (self.pwm + pwm_step).fract();
                y += pwm * (sine(self.pwm) + 0.4 * sine(2.0 * self.pwm + 0.1));
            }
            if servo > 1e-4 {
                self.servo = (self.servo + servo_step).fract();
                let p = self.servo;
                y += servo * (sine(p) + 0.7 * sine(3.0 * p) + 0.4 * sine(5.0 * p) + 0.3 * white);
            }
            if crackle > 0.0 {
                let kick = if self.noise.chance(crackle) {
                    0.9 * white
                } else {
                    0.0
                };
                y += self.tick.tick(kick);
            }
            for (filter, formant) in self.formants.iter_mut().zip(&spec.formants) {
                y = filter.bell(y, formant.2);
            }
            let y = self.cut.high(y);
            self.gain += gain_step;
            *m = y * self.gain;
            *s = width * self.gain;
        }
        for filter in self
            .formants
            .iter_mut()
            .chain([&mut self.brush, &mut self.air_low, &mut self.air_high])
            .chain([&mut self.cut])
        {
            filter.settle();
        }
        self.tick.settle();
    }
}

fn lap(turns: f64) -> f64 {
    if turns >= LAP { turns - LAP } else { turns }
}
