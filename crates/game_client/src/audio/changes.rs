//! What changes at a vehicle from one frame to the next: a gear goes in, the boost lights, the fork
//! lets go, the floor turns wet.

use super::cars::{Heard, HeardItem, engine_of, floor_under};
use super::stage::{Shot, Stage};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::Rng;
use sound_gen::live::EngineId;

/// Seconds the exhaust stays hot enough to bang after the throttle closed.
const HOT: f32 = 0.35;
/// Share of the moments a hot exhaust really bangs. The motors crackle by themselves.
const BANGS: f32 = 0.25;
/// Seconds a turbo needs to build pressure, and the pressure from which on it sneezes when the
/// throttle closes.
const SPOOL: f32 = 0.7;
const SNEEZE: f32 = 0.45;
/// Heat at which the player is warned, and the heat below which the next warning is news again. Who
/// fires in short bursts stays around the first one all the time.
const WARM: (f32, f32) = (0.8, 0.45);
/// Speeds in units/s between which a truck counts as having been driven and as standing.
const DRIVEN: (f32, f32) = (14.0, 1.2);
/// Slower than this through a puddle nothing splashes.
const SPLASH: f32 = 10.0;
/// Difference in speed between two tracks that makes them squeal, and how often, per second.
const SQUEAL: (f32, f32) = (16.0, 0.5);
/// Slip at which rubber tears loose with a bark, and below which it has a grip again.
const LETS_GO: (f32, f32) = (0.5, 0.25);
/// Seconds between two barks, the slowest car that barks, and how loud a bark is, in dB.
const BARKS: (f32, f32, f32) = (0.55, 9.0, 11.0);
/// Sparks per second at a car whose electronics are out.
const SPARKS: f32 = 5.0;

/// The state of a vehicle, as far as its changes are heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    engine: Option<EngineId>,
    own: bool,
    shifting: bool,
    pull: f32,
    rpm: f32,
    speed: f32,
    /// One track faster than the other, units/s.
    turn: f32,
    boosting: bool,
    heat: f32,
    /// The player knows that the weapon is hot.
    warned: bool,
    overheated: bool,
    dead: bool,
    burning: bool,
    shielded: bool,
    overcharged: bool,
    carrying: bool,
    /// Seconds until the next hop, and left of a flip. Both jump up when it happens.
    hop: f32,
    flip: f32,
    floor: Option<GroundSurface>,
    /// How hot the exhaust is, and whether the brakes have been needed since the last stop.
    exhaust: f32,
    rolled: bool,
    /// Pressure of the turbo, 0..1.
    spool: f32,
    /// How much rubber slides over wood, whether it has torn loose, and seconds since it last barked.
    slip: f32,
    loose: bool,
    quiet: f32,
}

/// Motors with a turbo that is heard on its own.
fn has_turbo(engine: EngineId) -> bool {
    matches!(
        engine,
        EngineId::TurboSix | EngineId::OffroadDiesel | EngineId::HaulerSix
    )
}

impl Moment {
    fn of(car: &HeardItem) -> Self {
        let (state, status, motor) = (car.state, car.status, car.motor());
        Self {
            engine: Some(engine_of(car.vehicle.shell)),
            own: car.local,
            shifting: motor.shift > 0.0,
            pull: motor.load,
            rpm: motor.rpm(),
            speed: state.speed.abs(),
            turn: car.track_difference(),
            boosting: state.boosting,
            heat: state.heat,
            warned: false,
            overheated: state.overheated,
            dead: status.emp > 0.0,
            burning: status.burning > 0.0,
            shielded: status.shielded > 0.0,
            overcharged: status.overcharge > 0.0,
            carrying: state.carrying,
            hop: state.hop,
            flip: state.flip,
            floor: floor_under(car),
            exhaust: 0.0,
            rolled: false,
            spool: 0.0,
            // Only the player's own, and only on wood: on a rug rubber rubs, on stunt track it knocks.
            slip: if car.local
                && car.on_rubber()
                && floor_under(car) == Some(GroundSurface::Hardwood)
            {
                state.skid
            } else {
                0.0
            },
            loose: false,
            quiet: 0.0,
        }
    }

    /// Compares with the frame before and says what is heard: sound, loudness in dB, version.
    fn since(
        &mut self,
        was: &Self,
        dt: f32,
        rng: &mut Rng,
        play: &mut dyn FnMut(Sfx, f32, Option<usize>),
    ) {
        let began = |f: fn(&Self) -> bool| !f(was) && f(self);
        let ended = |f: fn(&Self) -> bool| f(was) && !f(self);
        let motor = self.engine.map(|e| e as usize);
        let fuel = self.engine.is_some_and(EngineId::burns_fuel);
        let rig = matches!(self.engine, Some(EngineId::HaulerSix | EngineId::CabOverV8));

        if began(|m| m.shifting) && fuel {
            play(Sfx::GearShift, 0.0, None);
        }
        let mut exhaust = (was.exhaust - dt / HOT).max(self.pull * self.rpm);
        if fuel && exhaust > 0.45 && was.pull > 0.15 && self.pull <= 0.15 {
            exhaust = 0.0;
            if rng.chance(BANGS) {
                play(Sfx::Backfire, rng.range(-11.0, -4.0), None);
            }
        }
        let mut spool = was.spool;
        if self.engine.is_some_and(has_turbo) {
            let closed = was.pull > 0.3 && self.pull <= 0.15;
            if spool > SNEEZE && (closed || began(|m| m.shifting)) {
                play(Sfx::BlowOff, 8.0 * (spool - 1.0), None);
                spool = 0.0;
            } else if self.own && spool < 0.2 && was.pull < 0.6 && self.pull >= 0.6 {
                play(Sfx::TurboSpool, 0.0, None);
            }
            spool += (self.pull * self.rpm - spool) * (1.0 - (-dt / SPOOL).exp());
        }
        let mut rolled = was.rolled || self.speed > DRIVEN.0;
        if rolled && self.speed < DRIVEN.1 {
            rolled = false;
            if rig {
                play(Sfx::AirBrake, 0.0, None);
            }
        }

        if began(|m| m.boosting) {
            play(Sfx::BoostStart, 0.0, None);
        }
        if ended(|m| m.boosting) {
            play(Sfx::BoostEnd, 0.0, None);
        }
        if self.hop > was.hop + dt {
            play(Sfx::Hop, 0.0, None);
        }
        if self.flip > was.flip + dt {
            play(Sfx::Flip, 0.0, None);
        }
        // The claw of the hovering loader is heard in `cues`: it can also miss.
        let fork = self.engine != Some(EngineId::HoverFans);
        if fork && began(|m| m.carrying) {
            play(Sfx::LiftGrab, 0.0, None);
        }
        if fork && ended(|m| m.carrying) {
            play(Sfx::LiftThrow, 0.0, None);
        }

        if began(|m| m.overheated) {
            play(Sfx::WeaponOverheat, 0.0, None);
        }
        let mut warned = was.warned && self.heat > WARM.1;
        if self.own && !warned && self.heat >= WARM.0 {
            warned = true;
            play(Sfx::HeatWarning, 0.0, None);
        }
        if began(|m| m.dead) {
            play(Sfx::EngineStop, 0.0, motor);
        }
        if ended(|m| m.dead) {
            play(Sfx::EngineStart, 0.0, motor);
        }
        if self.dead && rng.chance(SPARKS * dt) {
            play(Sfx::EmpSpark, rng.range(-9.0, 0.0), None);
        }
        if ended(|m| m.burning) {
            play(Sfx::FireOut, 0.0, None);
        }
        if ended(|m| m.shielded) {
            play(Sfx::ShieldEnd, 0.0, None);
        }
        if ended(|m| m.overcharged) {
            play(Sfx::OverchargeEnd, 0.0, None);
        }

        if self.floor != was.floor && self.speed > SPLASH {
            if self.floor == Some(GroundSurface::Soda) {
                play(Sfx::Splash, 0.0, None);
            } else if self.floor == Some(GroundSurface::Oil) {
                play(Sfx::Splash, -6.0, None);
            }
        }
        if was.floor == Some(GroundSurface::Glue) && self.floor != was.floor {
            play(Sfx::Unstick, 0.0, None);
        }
        if self.turn > SQUEAL.0 && rng.chance(SQUEAL.1 * dt) {
            play(Sfx::TrackSqueal, rng.range(-6.0, 0.0), None);
        }

        // Tyres bite, let go and bite again: one bark says it better than minutes of rushing.
        let mut loose = was.loose && self.slip > LETS_GO.1;
        let mut quiet = was.quiet + dt;
        if !loose && self.slip > LETS_GO.0 {
            loose = true;
            if quiet > BARKS.0 && self.speed > BARKS.1 {
                quiet = 0.0;
                play(Sfx::Squeak, BARKS.2 + rng.range(-3.0, 0.0), None);
            }
        }

        self.loose = loose;
        self.quiet = quiet;
        self.warned = warned;
        self.exhaust = exhaust;
        self.rolled = rolled;
        self.spool = spool;
    }
}

/// Everybody else's changes are this much quieter than the player's, in dB.
const OTHERS: f32 = -3.0;

pub fn changes(
    time: Res<Time>,
    cars: Query<Heard>,
    mut stage: ResMut<Stage>,
    mut before: Local<HashMap<SlotId, Moment>>,
    mut chance: Local<Option<Rng>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let rng = chance.get_or_insert_with(|| Rng::named("changes", 0));
    before.retain(|slot, _| cars.iter().any(|car| car.vehicle.slot == *slot));
    for car in &cars {
        let mut now = Moment::of(&car);
        let was = before.insert(car.vehicle.slot, now).unwrap_or(now);
        let level = if car.local { 0.0 } else { OTHERS };
        let place = car.place();
        now.since(&was, dt, rng, &mut |sfx, loud, take| {
            let shot = Shot::new(sfx, place).level(loud + level);
            stage.play(Shot { take, ..shot });
        });
        before.insert(car.vehicle.slot, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(was: Moment, mut is: Moment, seconds: f32) -> Vec<Sfx> {
        let mut sounds = Vec::new();
        let (mut was, mut rng) = (was, Rng::new(5));
        for _ in 0..(seconds * 60.0) as usize {
            is.since(&was, 1.0 / 60.0, &mut rng, &mut |s, _, _| sounds.push(s));
            was = is;
        }
        sounds
    }

    fn truck() -> Moment {
        Moment {
            engine: Some(EngineId::HaulerSix),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_changes_nothing_sounds() {
        assert!(heard(truck(), truck(), 2.0).is_empty());
    }

    #[test]
    fn a_truck_that_stops_hisses_once() {
        let rolling = Moment {
            speed: 30.0,
            rolled: true,
            ..truck()
        };
        assert_eq!(heard(rolling, truck(), 1.0), [Sfx::AirBrake]);
        let buggy = |m: Moment| Moment {
            engine: Some(EngineId::RcBrushless),
            ..m
        };
        assert!(heard(buggy(rolling), buggy(truck()), 1.0).is_empty());
    }

    #[test]
    fn boost_and_fork_are_heard_at_both_ends() {
        let busy = Moment {
            boosting: true,
            carrying: true,
            ..truck()
        };
        assert_eq!(heard(truck(), busy, 0.5), [Sfx::BoostStart, Sfx::LiftGrab]);
        assert_eq!(heard(busy, truck(), 0.5), [Sfx::BoostEnd, Sfx::LiftThrow]);
    }

    #[test]
    fn a_claw_is_no_fork() {
        let skiff = Moment {
            engine: Some(EngineId::HoverFans),
            ..Default::default()
        };
        let caught = Moment {
            carrying: true,
            ..skiff
        };
        assert!(heard(skiff, caught, 0.2).is_empty());
        assert!(heard(caught, skiff, 0.2).is_empty());
    }

    #[test]
    fn tyres_bark_when_they_let_go_and_not_all_the_time() {
        let grips = Moment {
            speed: 40.0,
            quiet: 1.0,
            ..truck()
        };
        let slides = Moment { slip: 0.8, ..grips };
        assert_eq!(heard(grips, slides, 2.0), [Sfx::Squeak]);
        // Slow enough and nobody hears it.
        let creeps = |m: Moment| Moment { speed: 3.0, ..m };
        assert!(heard(creeps(grips), creeps(slides), 1.0).is_empty());
        // Ten bites a second are one slide.
        let (mut rng, mut was, mut barks) = (Rng::new(6), grips, 0);
        for step in 0..180 {
            let mut now = if step / 3 % 2 == 0 { slides } else { grips };
            now.since(&was, 1.0 / 60.0, &mut rng, &mut |_, _, _| barks += 1);
            was = now;
        }
        assert!((3..=6).contains(&barks), "{barks} barks in 3 s");
    }

    #[test]
    fn a_hop_is_heard_when_it_happens() {
        let hopped = Moment {
            hop: 1.5,
            ..truck()
        };
        assert_eq!(heard(truck(), hopped, 0.5), [Sfx::Hop]);
        // The wait for the next one is silent.
        assert!(heard(hopped, truck(), 0.5).is_empty());
    }

    #[test]
    fn a_weapon_that_is_kept_hot_warns_once() {
        let mut rng = Rng::new(4);
        let mut was = truck();
        let mut warnings = 0;
        for step in 0..900 {
            // Bursts around the mark, with a pause in the middle.
            let heat = if (400..500).contains(&step) {
                0.1
            } else {
                0.8 + 0.1 * (step as f32 * 0.3).sin()
            };
            let mut is = Moment {
                own: true,
                heat,
                ..truck()
            };
            is.since(&was, 1.0 / 60.0, &mut rng, &mut |s, _, _| {
                warnings += u32::from(s == Sfx::HeatWarning);
            });
            was = is;
        }
        assert_eq!(warnings, 2);
    }

    #[test]
    fn dead_electronics_stop_the_motor_and_spark() {
        let dead = Moment {
            dead: true,
            ..truck()
        };
        let sounds = heard(truck(), dead, 2.0);
        assert_eq!(sounds[0], Sfx::EngineStop);
        let sparks = sounds.iter().filter(|s| **s == Sfx::EmpSpark).count();
        assert!((4..=18).contains(&sparks), "{sparks}");
    }

    #[test]
    fn a_turbo_sneezes_when_the_throttle_closes() {
        let pulling = Moment {
            pull: 1.0,
            rpm: 0.9,
            spool: 0.8,
            ..truck()
        };
        assert!(heard(pulling, truck(), 0.2).contains(&Sfx::BlowOff));
        let v8 = |m: Moment| Moment {
            engine: Some(EngineId::MuscleV8),
            ..m
        };
        assert!(!heard(v8(pulling), v8(truck()), 0.2).contains(&Sfx::BlowOff));
    }

    #[test]
    fn only_a_hot_exhaust_bangs() {
        let pulling = Moment {
            pull: 1.0,
            rpm: 0.9,
            exhaust: 0.9,
            ..truck()
        };
        let mut rng = Rng::new(2);
        let bangs = (0..200)
            .filter(|_| {
                let mut bang = false;
                truck().since(&pulling, 1.0 / 60.0, &mut rng, &mut |s, _, _| {
                    bang |= s == Sfx::Backfire;
                });
                bang
            })
            .count();
        assert!((30..=75).contains(&bangs), "{bangs} of 200");
        assert!(!heard(truck(), truck(), 1.0).contains(&Sfx::Backfire));
    }
}
