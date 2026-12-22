//! Tank tracks: every link that is laid down strikes the ground and the sprocket.
//!
//! The two sides run at their own speed, so a turning tank rattles in two rhythms, and dry pins
//! screech when it pivots.

use super::ground::{GroundControls, Underfoot};
use super::{Controls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, ease, sine};
use crate::dsp::{SR, clamp01, lerp, smoothstep};

/// Length of one track link in units.
const LINK: f32 = 0.62;
/// Brings the tracks to the loudness of the tyres next to an engine.
const LEVEL: f32 = 0.42;
/// Ringing of a cast link and of the plates around it: Hz, seconds, loudness.
const LINK_MODES: [(f32, f32, f32); 6] = [
    (174.0, 0.030, 0.75),
    (412.0, 0.024, 0.80),
    (735.0, 0.020, 0.70),
    (1210.0, 0.016, 0.55),
    (1985.0, 0.011, 0.38),
    (3140.0, 0.007, 0.22),
];

struct Side {
    way: f32,
    modes: [Mode; 6],
    /// Links are not all alike: loudness of the next few, repeating with the length of the track.
    links: [f32; 23],
    link: usize,
    screech: f32,
    screech_hz: f32,
    screech_gain: f32,
    wander: Drift,
}

pub struct Tracks {
    target: GroundControls,
    now: GroundControls,
    under: Underfoot,
    fresh: bool,
    noise: Noise,
    sides: [Side; 2],
    rumble: Svf,
    gravel: Svf,
    scrub: Svf,
}

impl Tracks {
    pub fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        let mut side = |i: u32| Side {
            way: noise.unit(),
            modes: LINK_MODES
                .map(|(hz, tau, _)| Mode::new(hz * lerp(0.93, 1.07, noise.unit()), tau)),
            links: std::array::from_fn(|_| lerp(0.45, 1.0, noise.unit())),
            link: 0,
            screech: 0.0,
            screech_hz: 1500.0,
            screech_gain: 0.0,
            wander: Drift::new(seed ^ (0x91 + i)),
        };
        Self {
            target: GroundControls::default(),
            now: GroundControls::default(),
            under: Underfoot::on(super::Floor::Hardwood.sound()),
            fresh: true,
            sides: [side(0), side(1)],
            rumble: Svf::new(70.0, 1.0),
            gravel: Svf::new(500.0, 0.8),
            scrub: Svf::new(900.0, 0.7),
            noise,
        }
    }
}

impl Instrument for Tracks {
    fn control(&mut self, controls: &Controls) {
        if let Controls::Ground(c) = controls {
            if self.fresh {
                self.now = *c;
                self.under = Underfoot::on(c.floor.sound());
                self.fresh = false;
            }
            self.target = *c;
        }
    }

    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        let n = mid.len();
        let t = self.target;
        let quick = ease(0.04, n);
        self.now.speed += (t.speed - self.now.speed) * quick;
        self.now.turn += (t.turn - self.now.turn) * quick;
        self.now.slip += (t.slip - self.now.slip) * quick;
        self.now.press += (t.press - self.now.press) * ease(0.02, n);
        self.under.glide(t.floor.sound(), ease(0.05, n));
        let c = self.now;
        let u = self.under;
        let press = c.press.clamp(0.0, 2.0).sqrt();
        // Soft ground swallows the clank but not the rattle on the sprockets.
        let hard = clamp01(0.35 + 0.65 * u.body[2]);
        let speeds = [c.speed - 0.5 * c.turn, c.speed + 0.5 * c.turn];
        let mean = (speeds[0].abs() + speeds[1].abs()) * 0.5;
        let pace = clamp01(mean / 42.0);
        self.rumble.tune(lerp(48.0, 92.0, pace), 1.1);
        self.gravel.tune(lerp(300.0, 720.0, pace), 0.8);
        self.scrub.tune(u.scrub[0] * 0.8, 0.7);
        let rumble = 1.5 * pace.powf(0.8) * press * hard;
        let gravel = 0.42 * pace * press * u.hum[2];
        let pivot = smoothstep(6.0, 40.0, c.turn.abs());
        let scrub = 0.32 * (pivot + c.slip).min(1.2) * press * u.scrub[2];

        let loud = LEVEL * lerp(0.5, 1.0, pace);

        let mut plan = [(0.0f32, 0.0f32); 2];
        for ((s, speed), plan) in self.sides.iter_mut().zip(speeds).zip(&mut plan) {
            let v = speed.abs();
            // Many links per second: each one quieter, or fast driving would drown everything.
            let rate = v / LINK;
            let each = press * hard * smoothstep(0.4, 9.0, v) * (1.0 / (1.0 + rate / 26.0)).sqrt();
            // Dry pins: a screech now and then, more often when turning.
            let wander = s.wander.advance(1.7, n);
            let want = smoothstep(0.25, 0.8, wander) * smoothstep(1.0, 8.0, v) * (0.25 + pivot);
            s.screech_gain += (want - s.screech_gain) * ease(0.05, n);
            s.screech_hz =
                lerp(1150.0, 1900.0, clamp01(wander)) * lerp(0.9, 1.15, clamp01(v / 40.0));
            *plan = (v / LINK / SR, each);
        }

        for (m, w) in mid.iter_mut().zip(side.iter_mut()) {
            let white = self.noise.white();
            let mut out = [0.0f32; 2];
            for ((s, (step, each)), y) in self.sides.iter_mut().zip(plan).zip(&mut out) {
                s.way += step;
                let mut strike = 0.0;
                if s.way >= 1.0 {
                    s.way -= 1.0;
                    s.link = (s.link + 1) % s.links.len();
                    strike = each * s.links[s.link] * (0.85 + 0.15 * white);
                }
                let mut ring = 0.0;
                for (mode, (_, _, gain)) in s.modes.iter_mut().zip(LINK_MODES) {
                    ring += gain * mode.tick(strike);
                }
                *y = ring * 0.8;
                if s.screech_gain > 1e-3 {
                    s.screech = (s.screech + s.screech_hz * (1.0 + 0.02 * white) / SR).fract();
                    let p = s.screech;
                    *y += 0.045
                        * s.screech_gain
                        * (sine(p) + 0.6 * sine(2.0 * p + 0.2) + 0.4 * sine(3.0 * p + 0.1));
                }
            }
            let bed = rumble * self.rumble.band(white)
                + gravel * self.gravel.band(white)
                + scrub * self.scrub.band(white);
            *m = loud * (out[0] + out[1] + bed);
            *w = loud * 0.55 * (out[0] - out[1]);
        }
        for filter in [&mut self.rumble, &mut self.gravel, &mut self.scrub] {
            filter.settle();
        }
        for mode in self.sides.iter_mut().flat_map(|s| &mut s.modes) {
            mode.settle();
        }
    }
}
