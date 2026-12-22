//! Tyres on the ground: rolling, joints, crumbs, scrubbing and squealing.

use super::floors::{Band, Floor, FloorSound, Tyre, TyreSound};
use super::{Controls, Instrument};
use crate::dsp::live::{Drift, Mode, Noise, Svf, ease, fall, settle, sine};
use crate::dsp::{SR, clamp01, lerp, smoothstep};

/// How the wheels of one vehicle meet the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundControls {
    /// Rolling speed in units/s, never negative.
    pub speed: f32,
    /// How much the tyres slide, 0..1.
    pub slip: f32,
    /// Share of the vehicle's weight on the ground: 0 in the air, more than 1 in a landing.
    pub press: f32,
    pub floor: Floor,
    /// 0 = buggy, 1 = tank.
    pub weight: f32,
    /// Axle distance in units: the rear axle meets every joint a little later.
    pub wheelbase: f32,
    /// Share of the tyres that are flat.
    pub flat: f32,
    /// Tracks only: speed difference between the sides, units/s.
    pub turn: f32,
}

impl Default for GroundControls {
    fn default() -> Self {
        Self {
            speed: 0.0,
            slip: 0.0,
            press: 1.0,
            floor: Floor::Hardwood,
            weight: 0.3,
            wheelbase: 3.5,
            flat: 0.0,
            turn: 0.0,
        }
    }
}

/// The floor under the wheels right now. Changing floors glides from one row of the table to the
/// next in a few hundredths of a second, which is how long a car takes to cross the edge.
#[derive(Clone, Copy, Debug)]
pub struct Underfoot {
    pub body: [f32; 3],
    pub hum: [f32; 3],
    pub hiss: [f32; 3],
    pub scrub: [f32; 3],
    pub seam_gain: f32,
    pub seam_hz: f32,
    pub grit: [f32; 3],
    pub squeal: [f32; 2],
}

impl Underfoot {
    pub fn on(floor: &FloorSound) -> Self {
        let row = |b: Band| [b.0, b.1, b.2];
        Self {
            body: row(floor.body),
            hum: row(floor.hum),
            hiss: row(floor.hiss),
            scrub: row(floor.scrub),
            seam_gain: floor.seam.1,
            seam_hz: floor.seam.2,
            grit: [floor.grit.0, floor.grit.1, floor.grit.2],
            squeal: [floor.squeal.0, floor.squeal.1],
        }
    }

    pub fn glide(&mut self, floor: &FloorSound, a: f32) {
        let goal = Self::on(floor);
        let pairs = [
            (&mut self.body, goal.body),
            (&mut self.hum, goal.hum),
            (&mut self.hiss, goal.hiss),
            (&mut self.scrub, goal.scrub),
            (&mut self.grit, goal.grit),
        ];
        for (now, goal) in pairs {
            for (x, g) in now.iter_mut().zip(goal) {
                *x += (g - *x) * a;
            }
        }
        self.seam_gain += (goal.seam_gain - self.seam_gain) * a;
        self.seam_hz += (goal.seam_hz - self.seam_hz) * a;
        for (x, g) in self.squeal.iter_mut().zip(goal.squeal) {
            *x += (g - *x) * a;
        }
    }
}

pub struct Ground {
    tyre: TyreSound,
    target: GroundControls,
    now: GroundControls,
    under: Underfoot,
    fresh: bool,
    noise: Noise,
    drift: [Drift; 3],
    body: Svf,
    hum: Svf,
    hiss: Svf,
    scrub: Svf,
    grit: Svf,
    chatter: Svf,
    knob: f32,
    /// Way driven since the last joint, and the way left until the rear axle meets it.
    way: f32,
    rear_in: f32,
    joint: [Mode; 3],
    flat_turn: f32,
    flat_thump: [Mode; 2],
    /// Phases of the squealing front and rear tyres.
    squeal: [f32; 2],
    voices: [f32; 2],
    crumb: f32,
    /// Share of the rolling and of the sliding noise that is made here, 0 where a recording plays.
    made: [f32; 2],
    make: [f32; 2],
}

/// Speed at which rolling noise reaches its table loudness, units/s.
pub const FULL_SPEED: f32 = 70.0;

/// Slip at which a tyre begins to be heard, and at which it is as loud as it gets.
pub const SLIDES: (f32, f32) = (0.32, 1.0);

/// Share of the way to a new slip after `n` samples. Tyres bite and let go many times a second; to the
/// ear that is one slide, so it goes on for a moment.
pub fn slip_ease(more: bool, n: usize) -> f32 {
    ease(if more { 0.07 } else { 0.32 }, n)
}

impl Ground {
    pub fn new(tyre: Tyre, seed: u32) -> Self {
        Self {
            tyre: tyre.sound(),
            target: GroundControls::default(),
            now: GroundControls::default(),
            under: Underfoot::on(Floor::Hardwood.sound()),
            fresh: true,
            noise: Noise::new(seed),
            drift: [
                Drift::new(seed ^ 0x19),
                Drift::new(seed ^ 0x2b),
                Drift::new(seed ^ 0x3d),
            ],
            body: Svf::new(100.0, 1.0),
            hum: Svf::new(400.0, 1.0),
            hiss: Svf::new(2500.0, 0.7),
            scrub: Svf::new(1100.0, 0.8),
            grit: Svf::new(2500.0, 1.2),
            chatter: Svf::new(46.0, 0.7),
            knob: 0.0,
            way: 0.0,
            rear_in: -1.0,
            joint: [
                Mode::new(190.0, 0.014),
                Mode::new(480.0, 0.007),
                Mode::new(1300.0, 0.004),
            ],
            flat_turn: 0.0,
            flat_thump: [Mode::new(105.0, 0.018), Mode::new(310.0, 0.010)],
            squeal: [0.0, 0.37],
            voices: [0.0; 2],
            crumb: 0.0,
            made: [1.0; 2],
            make: [1.0; 2],
        }
    }

    /// Somebody else plays the rolling or the sliding noise of this floor.
    pub fn leave_out(&mut self, rolling: bool, sliding: bool) {
        self.make = [rolling, sliding].map(|out| if out { 0.0 } else { 1.0 });
    }
}

impl Instrument for Ground {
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
        let quick = ease(0.025, n);
        self.now.speed += (t.speed - self.now.speed) * quick;
        self.now.slip += (t.slip - self.now.slip) * slip_ease(t.slip > self.now.slip, n);
        self.now.press += (t.press - self.now.press) * ease(0.018, n);
        self.now.flat += (t.flat - self.now.flat) * quick;
        self.now.weight = t.weight;
        self.now.wheelbase = t.wheelbase;
        let floor = t.floor.sound();
        self.under.glide(floor, ease(0.045, n));
        for (made, make) in self.made.iter_mut().zip(self.make) {
            *made += (make - *made) * ease(0.045, n);
        }
        let c = self.now;
        let u = self.under;

        let pace = c.speed / FULL_SPEED;
        let heavy = lerp(1.22, 0.68, c.weight);
        let press = c.press.clamp(0.0, 2.0).sqrt();
        let size = lerp(0.62, 1.7, c.weight);
        let roll = self.tyre.roll * pace.powf(1.25).min(1.8) * press * size * 0.42 * self.made[0];
        let slide = smoothstep(SLIDES.0, SLIDES.1, c.slip) * smoothstep(3.0, 26.0, c.speed) * press;
        // Rolling noise gets brighter with speed.
        let lift = lerp(0.72, 1.18, clamp01(pace));
        self.body.tune(u.body[0] * heavy, u.body[1]);
        self.hum.tune(u.hum[0] * heavy * lift, u.hum[1]);
        self.hiss.tune(u.hiss[0] * lift, u.hiss[1]);
        self.scrub.tune(
            u.scrub[0] * lerp(0.8, 1.25, clamp01(pace)) * lerp(1.15, 0.8, c.weight),
            u.scrub[1],
        );
        self.grit.tune(u.grit[2], 1.1);
        let scrub = self.tyre.scrub * u.scrub[2] * slide * 0.75 * self.made[1];

        // Squeal: two axles, not quite in tune, pitch wandering with grip and speed.
        let howl = self.tyre.squeal
            * u.squeal[0]
            * smoothstep(0.38, 0.85, c.slip)
            * smoothstep(9.0, 34.0, c.speed)
            * press
            * 0.20
            * self.made[1];
        let wander = [self.drift[0].advance(5.5, n), self.drift[1].advance(4.1, n)];
        let pitch = u.squeal[1] * lerp(1.18, 0.78, c.weight) * lerp(0.88, 1.12, clamp01(pace));
        let steps = [
            pitch * (1.0 + 0.055 * wander[0] - 0.05 * c.slip) / SR,
            pitch * 1.17 * (1.0 + 0.065 * wander[1] - 0.05 * c.slip) / SR,
        ];
        let uneven = 0.7 + 0.3 * self.drift[2].advance(9.0, n);

        let step = c.speed / SR;
        let knob_step = step / self.tyre.knobs.0;
        // Knobs hum as long as they are slower than the ear blurs them.
        let chop = self.tyre.knobs.1 * smoothstep(1.0, 8.0, c.speed);
        let spacing = floor.seam.0;
        let joint = u.seam_gain * press * size * smoothstep(1.5, 30.0, c.speed) * 0.9;
        for (mode, (ratio, tau)) in
            self.joint
                .iter_mut()
                .zip([(1.0, 0.014), (2.53, 0.007), (6.4, 0.0035)])
        {
            mode.tune(u.seam_hz * heavy * ratio, tau);
        }
        let crumbs = u.grit[0] * step;
        let crumb_fall = fall(0.0011);
        let flat_step = step / 4.1;

        for (m, s) in mid.iter_mut().zip(side.iter_mut()) {
            let white = self.noise.white();
            self.knob = (self.knob + knob_step).fract();
            let tread = 1.0 + chop * sine(self.knob);
            let low = u.body[2] * self.body.band(white) * 2.2;
            let rest = u.hum[2] * self.hum.band(white) + u.hiss[2] * self.hiss.band(white);
            let mut y = roll * (low + rest * tread * 1.5);

            let mut knock = 0.0;
            if spacing > 0.0 {
                self.way += step;
                if self.way >= spacing {
                    // Also right after a change of floor, when the old way was longer.
                    self.way = (self.way - spacing).min(spacing * 0.5);
                    self.rear_in = c.wheelbase;
                    knock = 0.75 + 0.25 * self.noise.unit();
                }
                if self.rear_in >= 0.0 {
                    self.rear_in -= step;
                    if self.rear_in < 0.0 {
                        knock += 0.65 + 0.35 * self.noise.unit();
                    }
                }
                knock *= joint;
            }
            let [a, b, d] = &mut self.joint;
            y += a.tick(knock) + 0.55 * b.tick(knock) + 0.3 * d.tick(knock);
            if crumbs > 0.0 && self.noise.chance(crumbs) {
                self.crumb = 0.4 + 0.6 * self.noise.unit();
            }
            self.crumb *= crumb_fall;
            y += u.grit[1] * press * self.grit.band(self.crumb * white) * 0.9;

            if slide > 1e-3 {
                y += scrub * self.scrub.band(self.noise.white());
            }
            let mut wide = 0.0;
            if howl > 1e-4 {
                let chatter = uneven + 0.9 * self.chatter.low(white);
                for ((phase, step), out) in self.squeal.iter_mut().zip(steps).zip(&mut self.voices)
                {
                    *phase = (*phase + step).fract();
                    let p = *phase + 0.012 * white;
                    *out = sine(p)
                        + 0.55 * sine(2.0 * p + 0.1)
                        + 0.42 * sine(3.0 * p + 0.35)
                        + 0.2 * sine(4.0 * p + 0.2)
                        + 0.12 * sine(5.0 * p);
                }
                y += howl * chatter * (self.voices[0] + 0.7 * self.voices[1]);
                wide = 0.4 * howl * chatter * (self.voices[0] - self.voices[1]);
            }
            if c.flat > 0.01 {
                self.flat_turn += flat_step;
                let mut slap = 0.0;
                if self.flat_turn >= 1.0 {
                    self.flat_turn -= 1.0;
                    slap = 0.7 * c.flat.sqrt() * press * smoothstep(2.0, 25.0, c.speed);
                }
                y += self.flat_thump[0].tick(slap) + 0.7 * self.flat_thump[1].tick(slap);
            }
            *m = y;
            *s = wide;
        }
        for filter in [
            &mut self.body,
            &mut self.hum,
            &mut self.hiss,
            &mut self.scrub,
            &mut self.grit,
            &mut self.chatter,
        ] {
            filter.settle();
        }
        for mode in self.joint.iter_mut().chain(&mut self.flat_thump) {
            mode.settle();
        }
        settle(&mut self.crumb);
    }
}
