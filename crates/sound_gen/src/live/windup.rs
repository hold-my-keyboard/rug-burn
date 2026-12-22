//! A wind-up motor: a spring that pushes tin gears past an escapement, tick by tick.

use super::combustion::glide;
use super::levels::LevelGrid;
use super::{Controls, EngineControls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, fall, settle, sine};
use crate::dsp::{SR, clamp01, lerp, smoothstep};

/// Ticks per second standing (the spring is held, only the governor breathes) and flat out.
const TICKS: (f32, f32) = (7.0, 88.0);
/// What the tin box answers: Hz, seconds, loudness.
const TIN: [(f32, f32, f32); 5] = [
    (318.0, 0.022, 0.55),
    (742.0, 0.016, 0.80),
    (1530.0, 0.011, 0.75),
    (2790.0, 0.007, 0.55),
    (4660.0, 0.004, 0.35),
];
/// Teeth of the last two gears that pass during one tick.
const TEETH: (f32, f32) = (6.0, 17.0);

pub struct WindUp {
    levels: LevelGrid,
    target: EngineControls,
    now: EngineControls,
    fresh: bool,
    noise: Noise,
    drift: Drift,
    beat: f32,
    /// Every other tick is a tock.
    tock: bool,
    gears: [f32; 2],
    tin: [Mode; 5],
    whir: Svf,
    spring: Svf,
    rub: f32,
    cut: Svf,
    gain: f32,
}

impl WindUp {
    pub fn new(levels: LevelGrid, seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        Self {
            levels,
            target: EngineControls::default(),
            now: EngineControls::default(),
            fresh: true,
            drift: Drift::new(seed ^ 0x44),
            beat: noise.unit(),
            tock: false,
            gears: [0.0; 2],
            tin: TIN.map(|(hz, tau, _)| Mode::new(hz * lerp(0.95, 1.05, noise.unit()), tau)),
            whir: Svf::new(1900.0, 0.8),
            spring: Svf::new(205.0, 2.2),
            rub: 0.0,
            cut: Svf::new(70.0, 0.7),
            gain: 0.0,
            noise,
        }
    }
}

impl Instrument for WindUp {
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
        let n = mid.len();
        glide(&mut self.now, &self.target, n);
        let c = self.now;
        let rev = clamp01(c.rpm);
        let pull = clamp01(c.load + 0.5 * c.boost);
        let limp = 0.05 * smoothstep(0.4, 1.0, c.damage) * self.drift.advance(8.0, n);
        let rate =
            lerp(TICKS.0, TICKS.1, rev) * lerp(0.05, 1.0, c.spark) * (1.0 + limp + 0.1 * c.boost);
        let step = rate / SR;
        // Fast ticks run together, so each one is weaker.
        let strike = lerp(1.0, 0.42, rev) * lerp(0.7, 1.1, pull);
        let whir = 0.55 * rev.powf(1.2) * lerp(0.5, 1.0, pull);
        let teeth = 0.13 * smoothstep(0.05, 0.6, rev) * lerp(0.6, 1.0, pull);
        self.whir.tune(lerp(1100.0, 3300.0, rev), 0.8);
        let rub_fall = fall(0.0035);
        let loud = self.levels.gain(rev, pull) * lerp(0.2, 1.0, c.spark);
        let gain_step = (loud - self.gain) / n as f32;

        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            let white = self.noise.white();
            self.beat += step;
            let mut kick = 0.0;
            if self.beat >= 1.0 {
                self.beat -= 1.0;
                self.tock = !self.tock;
                kick =
                    strike * if self.tock { 0.72 } else { 1.0 } * lerp(0.8, 1.1, self.noise.unit());
                self.rub = 1.0;
            }
            self.rub *= rub_fall;
            let mut y = 0.0;
            for ((mode, (_, _, gain)), odd) in
                self.tin.iter_mut().zip(TIN).zip([1.0, -1.0].iter().cycle())
            {
                // The tock strikes the other side of the box.
                let side = if self.tock { *odd } else { 1.0 };
                y += gain * mode.tick(kick * side);
            }
            for (phase, teeth) in self.gears.iter_mut().zip([TEETH.0, TEETH.1]) {
                *phase = (*phase + step * teeth).fract();
            }
            y += teeth * (sine(self.gears[0]) + 0.6 * sine(self.gears[1]) * (0.6 + 0.4 * self.rub));
            y += whir * self.whir.band(white) * (0.35 + 0.65 * self.rub);
            // The spring hums along with every push.
            y += 0.5 * self.spring.band(0.4 * white * self.rub + 2.0 * kick);
            let y = self.cut.high(y);
            self.gain += gain_step;
            *m = y * self.gain;
            *s = 0.0;
        }
        for filter in [&mut self.whir, &mut self.spring, &mut self.cut] {
            filter.settle();
        }
        for mode in &mut self.tin {
            mode.settle();
        }
        settle(&mut self.rub);
    }
}
