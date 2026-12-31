//! How each class drives: the tuning table behind the controller.
//!
//! The shell table says what a body is (size, weight, wheels); this says how its tyres, springs and
//! helpers behave. The six rows are meant to feel like six different games:
//!
//! * Buggy: grips hard and turns on a coin. It rarely lets go.
//! * Muscle: long nose, loose tail. On the handbrake it swings out and holds the angle.
//! * Crawler: soft and tall. Rolls over things instead of stopping for them.
//! * Big rig: a lot of weight and weak brakes. It leans, it ploughs, it does not stop.
//! * Tank: sits on its tracks, turns on the spot and shrugs.
//! * Loader: strafes on roller wheels or glides on air, and always faces where it wants.
//!
//! What they share: they go where they are pointed. The steering asks for a turn the tyres can hold, the
//! body follows it, and only the handbrake lets the tail go. Weight, momentum and how long the steering
//! takes are what sets them apart, not how hard they are to keep on the road.

use super::tyre::TyreShape;
use crate::shells::VehicleClass;

/// One axle's tyres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axle {
    /// Multiplier on the shell's grip across the wheel, for cornering.
    pub grip: f32,
    /// The same along the wheel, for driving and braking.
    pub bite: f32,
    pub tyre: TyreShape,
}

/// How the motor steps through its speeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gearbox {
    /// One ratio: the note rises with speed.
    Electric,
    /// This many gears.
    Geared(u8),
}

/// What the handbrake does. Without it nobody slides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    /// Slide angle in radians at which the tail stops coming round.
    pub angle: f32,
    /// How much of the slide the front wheels steer against by themselves, 0..1.
    pub counter: f32,
    /// How fast the car turns at full stick in rad/s: the tight turn.
    pub tight: f32,
    /// Share of the speed a slide would cost that is given back on the throttle, 0..1.
    pub glide: f32,
}

/// Behaviour without ground contact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Pitch and yaw the driver can ask for, rad/s².
    pub control: f32,
    /// How strongly the car turns its wheels towards the ground, 1/s².
    pub level: f32,
    /// Share of gravity a jumping car does not feel. Negative drops like a brick.
    pub float: f32,
    /// Push while the jump key is held, units/s².
    pub lift: f32,
    /// Push of the boost in flight, in weights of the car in the air. Above 1 it climbs.
    pub rocket: f32,
    /// How fast the nose turns in flight, rad/s.
    pub turn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handling {
    pub front: Axle,
    pub rear: Axle,
    /// Grip grows with load to this power: below 1, weight moving to the outside costs grip.
    pub load_exponent: f32,
    /// Damping in bump and rebound, as shares of critical.
    pub damping: [f32; 2],
    /// Anti-roll bars at the front and rear, as shares of the wheel spring.
    pub roll_bar: [f32; 2],
    /// How much cornering makes the body lean, and driving and braking make it pitch:
    /// 1 = as physics says, 0 = stays flat. Full lean would tip cars that grip this well.
    pub lean: f32,
    pub squat: f32,
    /// Weight of the spinning parts, as a share of what the wheel carries.
    pub wheel_weight: f32,
    /// How far the motor may overpower the tyres: 1 = never spins a wheel.
    pub wheelspin: f32,
    /// Both rear wheels turn together, which makes sliding under power easy.
    pub locked_rear: bool,
    /// Braking and coasting in units/s².
    pub brake: f32,
    pub coast: f32,
    /// How fast the steering follows the stick in and out, 1/s. A key is down or up; this is what makes a
    /// tap a small correction and a held key a full turn.
    pub steer_rate: [f32; 2],
    /// How fast the car turns at full stick in rad/s, rolling slowly and at top speed. The tyres and the
    /// steering lock may allow less, see [`turn_rate`](super::turn_rate).
    pub turn: [f32; 2],
    pub drift: Drift,
    pub air: Air,
    /// Multiplier on the turning inertia of the body box.
    pub swing: f32,
    /// Push into the ground at top speed, in g. The springs know about it, so the body stays at its
    /// height; what it changes is how well the tyres hold and how soon a car takes off over a crest.
    pub downforce: f32,
    /// How far the wheels are helped up a step, in units on top of what they roll over by
    /// themselves.
    pub climb: f32,
    /// Upward speed of a jump, units/s.
    pub hop: f32,
    pub gearbox: Gearbox,
}

const fn tyre(peak_ratio: f32, peak_slope: f32, slide: f32, fall: f32, relax: f32) -> TyreShape {
    TyreShape {
        peak_ratio,
        peak_slope,
        slide,
        fall,
        relax,
    }
}

const fn axle(grip: f32, bite: f32, tyre: TyreShape) -> Axle {
    Axle { grip, bite, tyre }
}

impl Handling {
    pub fn of(class: VehicleClass) -> &'static Self {
        &HANDLING[class as usize]
    }

    pub fn axle(&self, rear: bool) -> &Axle {
        if rear { &self.rear } else { &self.front }
    }
}

/// Indexed by `VehicleClass as usize`.
static HANDLING: [Handling; 6] = [
    // Buggy
    Handling {
        front: axle(1.10, 1.1, tyre(0.13, 0.17, 0.92, 0.8, 0.45)),
        rear: axle(1.14, 1.1, tyre(0.13, 0.18, 0.90, 0.8, 0.45)),
        load_exponent: 0.92,
        damping: [0.6, 0.9],
        roll_bar: [0.25, 0.25],
        lean: 0.3,
        squat: 0.3,
        wheel_weight: 0.1,
        wheelspin: 1.08,
        locked_rear: false,
        brake: 78.0,
        coast: 7.0,
        steer_rate: [5.5, 8.0],
        turn: [2.7, 1.8],
        drift: Drift {
            angle: 0.36,
            counter: 0.5,
            tight: 3.5,
            glide: 0.75,
        },
        air: Air {
            control: 6.0,
            level: 22.0,
            float: -0.05,
            lift: 58.0,
            rocket: 1.9,
            turn: 5.0,
        },
        swing: 0.8,
        downforce: 0.8,
        climb: 1.3,
        hop: 18.0,
        gearbox: Gearbox::Electric,
    },
    // Muscle
    Handling {
        front: axle(1.05, 1.0, tyre(0.12, 0.15, 0.88, 1.0, 0.45)),
        rear: axle(1.00, 1.25, tyre(0.15, 0.16, 0.80, 1.1, 0.50)),
        load_exponent: 0.88,
        damping: [0.58, 0.9],
        roll_bar: [0.3, 0.45],
        lean: 0.42,
        squat: 0.55,
        wheel_weight: 0.13,
        wheelspin: 1.18,
        locked_rear: true,
        brake: 64.0,
        coast: 6.5,
        steer_rate: [4.6, 7.0],
        turn: [2.4, 1.65],
        drift: Drift {
            angle: 0.72,
            counter: 0.9,
            tight: 3.3,
            glide: 0.85,
        },
        air: Air {
            control: 3.5,
            level: 16.0,
            float: -0.12,
            lift: 56.0,
            rocket: 2.0,
            turn: 4.4,
        },
        swing: 0.95,
        downforce: 0.8,
        climb: 1.2,
        hop: 14.0,
        gearbox: Gearbox::Geared(5),
    },
    // Crawler
    Handling {
        front: axle(0.95, 1.25, tyre(0.16, 0.22, 0.93, 0.7, 0.70)),
        rear: axle(0.97, 1.25, tyre(0.16, 0.22, 0.93, 0.7, 0.70)),
        load_exponent: 0.94,
        damping: [0.62, 0.92],
        roll_bar: [0.14, 0.14],
        lean: 0.3,
        squat: 0.42,
        wheel_weight: 0.2,
        wheelspin: 1.06,
        locked_rear: false,
        brake: 58.0,
        coast: 9.0,
        steer_rate: [3.9, 6.0],
        turn: [2.2, 1.6],
        drift: Drift {
            angle: 0.3,
            counter: 0.4,
            tight: 3.0,
            glide: 0.7,
        },
        air: Air {
            control: 2.0,
            level: 11.0,
            float: -0.15,
            lift: 50.0,
            rocket: 1.8,
            turn: 3.6,
        },
        swing: 1.0,
        downforce: 0.5,
        climb: 2.6,
        hop: 15.0,
        gearbox: Gearbox::Geared(3),
    },
    // Big rig
    Handling {
        front: axle(0.80, 0.8, tyre(0.12, 0.19, 0.86, 1.0, 0.60)),
        rear: axle(0.86, 0.8, tyre(0.13, 0.17, 0.84, 1.0, 0.60)),
        load_exponent: 0.9,
        damping: [0.62, 0.92],
        roll_bar: [0.6, 0.6],
        lean: 0.28,
        squat: 0.38,
        wheel_weight: 0.16,
        wheelspin: 1.05,
        locked_rear: false,
        brake: 26.0,
        coast: 3.0,
        steer_rate: [2.8, 4.2],
        turn: [1.65, 1.2],
        drift: Drift {
            angle: 0.24,
            counter: 0.3,
            tight: 2.3,
            glide: 0.55,
        },
        air: Air {
            control: 0.8,
            level: 7.0,
            float: -0.25,
            lift: 48.0,
            rocket: 1.7,
            turn: 3.0,
        },
        swing: 1.1,
        downforce: 0.4,
        climb: 1.5,
        hop: 14.0,
        gearbox: Gearbox::Geared(6),
    },
    // Tank
    Handling {
        front: axle(0.85, 1.0, tyre(0.18, 0.26, 0.95, 0.8, 0.60)),
        rear: axle(0.85, 1.0, tyre(0.18, 0.26, 0.95, 0.8, 0.60)),
        load_exponent: 0.96,
        damping: [0.7, 0.95],
        roll_bar: [0.2, 0.2],
        lean: 0.32,
        squat: 0.5,
        wheel_weight: 0.22,
        wheelspin: 1.05,
        locked_rear: false,
        brake: 62.0,
        coast: 19.0,
        steer_rate: [3.8, 6.0],
        turn: [1.8, 1.6],
        drift: Drift {
            angle: 0.0,
            counter: 0.0,
            tight: 0.0,
            glide: 0.6,
        },
        air: Air {
            control: 0.4,
            level: 6.0,
            float: -0.25,
            lift: 44.0,
            rocket: 1.75,
            turn: 2.7,
        },
        swing: 1.0,
        downforce: 0.3,
        climb: 2.0,
        hop: 16.0,
        gearbox: Gearbox::Geared(2),
    },
    // Loader
    Handling {
        front: axle(0.90, 1.0, tyre(0.14, 0.16, 0.93, 0.8, 0.45)),
        rear: axle(0.90, 1.0, tyre(0.14, 0.16, 0.93, 0.8, 0.45)),
        load_exponent: 0.94,
        damping: [0.62, 0.9],
        roll_bar: [0.3, 0.3],
        lean: 0.32,
        squat: 0.38,
        wheel_weight: 0.12,
        wheelspin: 1.05,
        locked_rear: false,
        brake: 62.0,
        coast: 24.0,
        steer_rate: [5.0, 8.0],
        turn: [2.2, 1.8],
        drift: Drift {
            angle: 0.0,
            counter: 0.0,
            tight: 0.0,
            glide: 0.6,
        },
        air: Air {
            control: 2.5,
            level: 12.0,
            float: -0.1,
            lift: 54.0,
            rocket: 1.8,
            turn: 4.0,
        },
        swing: 0.9,
        downforce: 0.4,
        climb: 1.2,
        hop: 15.0,
        gearbox: Gearbox::Electric,
    },
];

/// The air cushion under a hover shell: a wide, lazy "tyre" that lets it glide around corners.
pub static CUSHION: Axle = axle(1.25, 1.4, tyre(0.32, 0.26, 0.98, 0.5, 0.70));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_follows_the_class_order_and_makes_sense() {
        assert_eq!(HANDLING.len(), VehicleClass::ALL.len());
        for class in VehicleClass::ALL {
            let h = Handling::of(class);
            for a in [h.front, h.rear] {
                assert!(a.tyre.peak_ratio > 0.0 && a.tyre.peak_slope > 0.0 && a.tyre.relax > 0.0);
                assert!(a.tyre.slide > 0.4 && a.tyre.slide < 1.0);
            }
            assert!((0.0..=1.0).contains(&h.lean) && (0.0..=1.0).contains(&h.squat));
            // Tame at speed, and the handbrake is the way to turn faster.
            assert!(h.turn[0] > h.turn[1] && h.turn[1] > 1.0, "{class:?}");
            assert!(h.drift.angle == 0.0 || h.drift.tight > h.turn[0] * 1.2);
        }
        assert_eq!(
            Handling::of(VehicleClass::Tank).drift.angle,
            0.0,
            "tanks do not drift"
        );
    }

    #[test]
    fn the_muscle_car_is_the_one_that_lets_go_at_the_back() {
        let muscle = Handling::of(VehicleClass::Muscle);
        for class in VehicleClass::ALL {
            let other = Handling::of(class);
            assert!(muscle.rear.grip / muscle.front.grip <= other.rear.grip / other.front.grip);
            assert!(muscle.rear.tyre.slide <= other.rear.tyre.slide);
            assert!(muscle.drift.angle >= other.drift.angle);
        }
    }
}
