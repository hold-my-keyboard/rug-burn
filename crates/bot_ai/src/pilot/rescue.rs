//! Getting unstuck. When the car tries to move and does not, it goes through a list of tricks, each
//! stronger than the last.

use super::Wish;
use crate::field::Car;
use crate::roads::Mobility;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::Handling;

/// Moving less than this far...
const PROGRESS: f32 = 3.5;
/// ...within this many seconds counts as stuck.
const PATIENCE: f32 = 0.95;
/// A car that gains at least this much speed, in units/s², is not stuck, only slow to start.
const GAINING: f32 = 2.5;
/// Seconds of good driving after which past trouble is forgotten.
const FORGIVEN: f32 = 4.0;
/// Tricks tried before the way itself gets the blame.
const TRIES: u8 = 3;

#[derive(Clone, Copy, Debug)]
struct Escape {
    left: f32,
    age: f32,
    throttle: f32,
    steer: f32,
    boost: bool,
    /// Jump: light cars by themselves, everybody else with the key that turns cars over.
    hop: bool,
}

/// Steering per radian when backing up along a road.
const TAIL_GAIN: f32 = 2.0;
/// Seconds the key is held down for a jump. Longer would ask to be put back on the road.
const TAP: f32 = 0.15;
/// Slower than this with half of its wheels in the air, a car hangs over an edge. After so many
/// seconds it backs straight off, after as many again it asks for the jump that turns cars over and
/// tries the other way.
const HANGING_PACE: f32 = 2.5;
const BACK_OFF: f32 = 2.0;
/// Turning on the spot is no standstill, but only for this long.
const PIVOTING: f32 = 2.5;

/// The action key makes light cars hop. In others it digs, or lets go of a trailer.
fn can_hop(me: &Car) -> bool {
    Handling::of(me.class()).hop > 0.0
}

#[derive(Clone, Debug, Default)]
pub struct Rescue {
    anchor: Vec3,
    waited: f32,
    /// Speed a tick ago, without sign.
    pace: f32,
    since_trouble: f32,
    tries: u8,
    blame: bool,
    escape: Option<Escape>,
    /// Seconds without ground under the wheels and without falling.
    hanging: f32,
    /// Seconds leaning on something.
    leaning: f32,
    /// Seconds with half of the wheels over an edge.
    propped: f32,
    /// Seconds of turning on the spot.
    pivoting: f32,
}

impl Rescue {
    pub fn stuck_for(&self) -> f32 {
        if self.escape.is_some() {
            PATIENCE
        } else {
            self.waited
        }
    }

    pub fn gave_up(&mut self) -> bool {
        std::mem::take(&mut self.blame)
    }

    /// Nothing ahead is open: do not wait the full time.
    pub fn hurry(&mut self) {
        self.waited += TICK * 1.5;
    }

    /// Returns whether an escape move has taken over the controls. `careful` is set next to edges
    /// and on narrow roads: how far the tail points away from the way back, in radians.
    pub fn update(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        mobility: &Mobility,
        wish: &Wish,
        bearing: f32,
        freer: f32,
        careful: Option<f32>,
        input: &mut DriveInput,
    ) -> bool {
        self.hanging = 0.0;
        let pace = me.velocity.length();
        let gaining = pace > self.pace + GAINING * TICK;
        self.pace = pace;
        if self.anchor.distance(me.position) > PROGRESS {
            self.anchor = me.position;
            self.waited = 0.0;
        }
        self.since_trouble += TICK;
        if self.since_trouble > FORGIVEN {
            self.tries = 0;
        }
        // Lying against a wall with a wheel on the ground keeps the car from righting itself.
        self.leaning = if me.up().y < 0.55 {
            self.leaning + TICK
        } else {
            0.0
        };
        if self.leaning > 0.8 {
            input.flip = true;
            input.steer = if (self.leaning * 1.5).fract() < 0.5 {
                1.0
            } else {
                -1.0
            };
            input.throttle = if (self.leaning * 0.8).fract() < 0.5 {
                1.0
            } else {
                -1.0
            };
            return true;
        }

        // With half of its wheels over an edge no steering helps a car.
        let half = usize::from(motion.grounded) * 2 <= me.shell.spec().wheels.len();
        self.propped = if half && pace < HANGING_PACE {
            self.propped + TICK
        } else {
            (self.propped - TICK * 2.0).max(0.0)
        };
        if self.propped > BACK_OFF {
            let round = (self.propped - BACK_OFF) % (2.0 * BACK_OFF);
            input.steer = 0.0;
            input.throttle = if round < BACK_OFF { -1.0 } else { 1.0 };
            input.flip = (BACK_OFF..BACK_OFF + TAP).contains(&round);
            self.escape = None;
            return true;
        }

        if let Some(escape) = &mut self.escape {
            escape.left -= TICK;
            escape.age += TICK;
            input.throttle = escape.throttle;
            input.steer = escape.steer;
            if matches!(mobility.drive, DriveKind::Mecanum | DriveKind::Hover) {
                input.strafe = freer;
                input.steer = 0.0;
            }
            if let Some(tail) = careful {
                // The road is as wide as the car: straight back the way it came, no swinging.
                input.steer = if escape.throttle < 0.0 {
                    (-tail * TAIL_GAIN).clamp(-1.0, 1.0)
                } else {
                    (bearing * TAIL_GAIN).clamp(-1.0, 1.0)
                };
                input.strafe = 0.0;
            }
            input.boost = escape.boost && careful.is_none();
            if escape.hop && escape.age < TAP {
                input.action = can_hop(me);
                input.flip = true;
            }
            // Free again before the time is up?
            let moved = self.anchor.distance(me.position) > mobility.length * 1.6;
            // Or no use: wheels that only spin will not do better in another second.
            let futile = escape.age > 0.5 && pace < 1.0;
            if escape.left <= 0.0 || moved || futile {
                self.escape = None;
                self.anchor = me.position;
                self.waited = if futile { PATIENCE * 0.8 } else { 0.0 };
            }
            return true;
        }

        let trying = wish.speed > 5.0 && motion.speed.abs() <= 14.0;
        let turning = matches!(
            mobility.drive,
            DriveKind::Tracked | DriveKind::Mecanum | DriveKind::Hover
        ) && me.spin.dot(me.up()).abs() > 0.5
            && bearing.abs() > 0.4;
        self.pivoting = if turning { self.pivoting + TICK } else { 0.0 };
        if !trying || turning && self.pivoting < PIVOTING || me.stunned {
            self.waited = (self.waited - TICK * 2.0).max(0.0);
            return false;
        }
        // Spinning wheels on a rug still count a little, or a car could rock there for ever.
        self.waited += if gaining { TICK * 0.3 } else { TICK };
        if self.waited < PATIENCE {
            return false;
        }
        self.escape = Some(self.next_trick(bearing, freer));
        self.since_trouble = 0.0;
        self.anchor = me.position;
        self.waited = 0.0;
        true
    }

    fn next_trick(&mut self, bearing: f32, freer: f32) -> Escape {
        let trick = self.tries;
        self.tries = self.tries.saturating_add(1);
        if self.tries.is_multiple_of(TRIES) {
            self.blame = true;
        }
        // Backing up with the wheels turned away swings the nose towards where it should go.
        let away = if bearing.abs() > 0.15 {
            -bearing.signum()
        } else {
            -freer
        };
        let back = |left, steer| Escape {
            left,
            age: 0.0,
            throttle: -1.0,
            steer,
            boost: false,
            hop: false,
        };
        match trick % 6 {
            0 => back(0.75, away),
            1 => back(1.2, -away),
            2 => Escape {
                left: 0.8,
                age: 0.0,
                throttle: 1.0,
                steer: freer,
                boost: true,
                hop: true,
            },
            3 => back(1.8, 0.0),
            4 => Escape {
                left: 1.0,
                age: 0.0,
                throttle: 1.0,
                steer: -freer,
                boost: true,
                hop: true,
            },
            _ => back(1.5, freer),
        }
    }

    /// All wheels off the ground but not falling: the belly rests on an edge or on another car.
    pub fn hang(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        wish: &Wish,
        freer: f32,
        input: &mut DriveInput,
    ) {
        if me.velocity.length() > 6.0 {
            self.hanging = 0.0;
            return;
        }
        self.hanging += TICK;
        if self.hanging < 0.4 {
            return;
        }
        // Rock it: forwards and backwards, boosting now and then.
        let phase = (motion.air_time * 0.7).fract();
        input.throttle = if phase < 0.5 { 1.0 } else { -1.0 };
        input.steer = freer;
        input.strafe = freer;
        input.boost = phase < 0.4 && wish.speed > 0.0;
        input.action = phase < 0.1 && can_hop(me);
        input.flip = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::{car, mobility};

    #[test]
    fn a_tank_over_an_edge_backs_off_and_then_asks_for_a_jump() {
        let me = car(Shell::Thimble, Vec3::ZERO);
        let half = VehicleState {
            grounded: (me.shell.spec().wheels.len() / 2) as u8,
            ..default()
        };
        let m = mobility(Shell::Thimble);
        let wish = Wish::stand(Vec3::ZERO);
        let mut rescue = Rescue::default();
        let (mut backed, mut jumped) = (0, 0);
        for _ in 0..(5.0 * TICK_HZ) as usize {
            let mut input = DriveInput::default();
            rescue.update(&me, &half, &m, &wish, 0.0, 1.0, None, &mut input);
            backed += u32::from(input.throttle < -0.5);
            jumped += u32::from(input.flip);
        }
        assert!(backed > 90, "backed off for {backed} ticks");
        assert!(
            (1..=12).contains(&jumped),
            "held the key for {jumped} ticks"
        );
    }

    #[test]
    fn only_light_cars_hop() {
        assert!(can_hop(&car(Shell::Dustmite, Vec3::ZERO)));
        assert!(!can_hop(&car(Shell::Longhaul, Vec3::ZERO)));
    }
}
