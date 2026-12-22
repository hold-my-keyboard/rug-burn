//! How each class drives: the tuning table behind the controller.
//!
//! The shell table says what a body is (size, weight, wheels); this says how its tyres, springs and
//! helpers behave. The six rows are meant to feel like six different games:
//!
//! * Buggy: grips hard, turns on a coin, lives in the air. It rarely lets go.
//! * Muscle: loose at the back. It breaks away under power and on the handbrake, and holds the angle.
//! * Crawler: soft and tall. Rolls over things instead of stopping for them.
//! * Big rig: a lot of weight and weak brakes. It leans, it ploughs, it does not stop.
//! * Tank: sits on its tracks, turns on the spot and shrugs.
//! * Loader: strafes on roller wheels or glides on air, and always faces where it wants.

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

/// The invisible hand on the steering wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    /// Slide angle in radians held with the stick into the turn.
    pub angle: f32,
    /// How strongly the angle is held, 1/s².
    pub hold: f32,
    /// How much of the slide the front wheels steer against by themselves, 0..1.
    pub counter: f32,
    /// Turn in rad/s² the handbrake adds to swing the back out.
    pub kick: f32,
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
    /// How fast the steering follows the stick in and out, 1/s.
    pub steer_rate: [f32; 2],
    pub drift: Drift,
    pub air: Air,
    /// Multiplier on the turning inertia of the body box.
    pub swing: f32,
    /// Push into the ground at top speed, in g.
    pub downforce: f32,
    /// How far the wheels are helped up a step, in units on top of what they roll over by
    /// themselves.
    pub climb: f32,
    /// Upward speed of the class action of light shells, 0 = this class cannot hop.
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
        front: axle(1.10, 1.1, tyre(0.13, 0.17, 0.90, 1.0, 0.45)),
        rear: axle(1.13, 1.1, tyre(0.13, 0.18, 0.86, 1.0, 0.45)),
        load_exponent: 0.92,
        damping: [0.45, 0.75],
        roll_bar: [0.25, 0.25],
        lean: 0.30,
        squat: 0.30,
        wheel_weight: 0.10,
        wheelspin: 1.15,
        locked_rear: false,
        brake: 130.0,
        coast: 9.0,
        steer_rate: [9.0, 13.0],
        drift: Drift {
            angle: 0.42,
            hold: 60.0,
            counter: 0.6,
            kick: 26.0,
            glide: 0.70,
        },
        air: Air {
            control: 11.0,
            level: 34.0,
            float: 0.22,
        },
        swing: 0.8,
        downforce: 0.35,
        climb: 1.3,
        hop: 24.0,
        gearbox: Gearbox::Electric,
    },
    // Muscle
    Handling {
        front: axle(1.05, 1.0, tyre(0.12, 0.15, 0.86, 1.2, 0.45)),
        rear: axle(0.88, 1.35, tyre(0.15, 0.15, 0.72, 1.6, 0.50)),
        load_exponent: 0.86,
        damping: [0.40, 0.70],
        roll_bar: [0.30, 0.45],
        lean: 0.42,
        squat: 0.55,
        wheel_weight: 0.13,
        wheelspin: 1.35,
        locked_rear: true,
        brake: 105.0,
        coast: 9.0,
        steer_rate: [6.5, 10.0],
        drift: Drift {
            angle: 0.72,
            hold: 48.0,
            counter: 0.9,
            kick: 20.0,
            glide: 0.85,
        },
        air: Air {
            control: 5.0,
            level: 24.0,
            float: 0.05,
        },
        swing: 0.95,
        downforce: 0.35,
        climb: 1.0,
        hop: 13.0,
        gearbox: Gearbox::Geared(5),
    },
    // Crawler
    Handling {
        front: axle(0.95, 1.25, tyre(0.16, 0.22, 0.92, 0.8, 0.70)),
        rear: axle(0.97, 1.25, tyre(0.16, 0.22, 0.92, 0.8, 0.70)),
        load_exponent: 0.94,
        damping: [0.45, 0.70],
        roll_bar: [0.10, 0.10],
        lean: 0.32,
        squat: 0.45,
        wheel_weight: 0.20,
        wheelspin: 1.1,
        locked_rear: false,
        brake: 90.0,
        coast: 14.0,
        steer_rate: [4.6, 7.0],
        drift: Drift {
            angle: 0.32,
            hold: 30.0,
            counter: 0.3,
            kick: 10.0,
            glide: 0.65,
        },
        air: Air {
            control: 3.0,
            level: 14.0,
            float: 0.0,
        },
        swing: 1.0,
        downforce: 0.10,
        climb: 2.6,
        hop: 0.0,
        gearbox: Gearbox::Geared(3),
    },
    // Big rig
    Handling {
        front: axle(0.72, 0.8, tyre(0.12, 0.19, 0.84, 1.0, 0.60)),
        rear: axle(0.80, 0.8, tyre(0.13, 0.17, 0.82, 1.0, 0.60)),
        load_exponent: 0.88,
        damping: [0.50, 0.80],
        roll_bar: [0.60, 0.60],
        lean: 0.30,
        squat: 0.40,
        wheel_weight: 0.16,
        wheelspin: 1.1,
        locked_rear: false,
        brake: 38.0,
        coast: 4.0,
        steer_rate: [3.0, 4.5],
        drift: Drift {
            angle: 0.25,
            hold: 16.0,
            counter: 0.2,
            kick: 7.0,
            glide: 0.45,
        },
        air: Air {
            control: 1.0,
            level: 8.0,
            float: -0.10,
        },
        swing: 1.1,
        downforce: 0.10,
        climb: 1.5,
        hop: 0.0,
        gearbox: Gearbox::Geared(6),
    },
    // Tank
    Handling {
        front: axle(0.85, 1.0, tyre(0.18, 0.26, 0.95, 0.8, 0.60)),
        rear: axle(0.85, 1.0, tyre(0.18, 0.26, 0.95, 0.8, 0.60)),
        load_exponent: 0.96,
        damping: [0.65, 0.90],
        roll_bar: [0.20, 0.20],
        lean: 0.35,
        squat: 0.55,
        wheel_weight: 0.22,
        wheelspin: 1.05,
        locked_rear: false,
        brake: 95.0,
        coast: 30.0,
        steer_rate: [5.0, 8.0],
        drift: Drift {
            angle: 0.0,
            hold: 0.0,
            counter: 0.0,
            kick: 0.0,
            glide: 0.60,
        },
        air: Air {
            control: 0.5,
            level: 7.0,
            float: -0.15,
        },
        swing: 1.0,
        downforce: 0.0,
        climb: 2.0,
        hop: 0.0,
        gearbox: Gearbox::Geared(2),
    },
    // Loader
    Handling {
        front: axle(0.90, 1.0, tyre(0.14, 0.16, 0.92, 0.9, 0.45)),
        rear: axle(0.90, 1.0, tyre(0.14, 0.16, 0.92, 0.9, 0.45)),
        load_exponent: 0.94,
        damping: [0.50, 0.80],
        roll_bar: [0.30, 0.30],
        lean: 0.35,
        squat: 0.40,
        wheel_weight: 0.12,
        wheelspin: 1.05,
        locked_rear: false,
        brake: 95.0,
        coast: 40.0,
        steer_rate: [7.0, 11.0],
        drift: Drift {
            angle: 0.0,
            hold: 0.0,
            counter: 0.0,
            kick: 0.0,
            glide: 0.60,
        },
        air: Air {
            control: 4.0,
            level: 18.0,
            float: 0.05,
        },
        swing: 0.9,
        downforce: 0.10,
        climb: 1.2,
        hop: 0.0,
        gearbox: Gearbox::Electric,
    },
];

/// The air cushion under a hover shell: a wide, lazy "tyre" that lets it glide around corners.
pub static CUSHION: Axle = axle(1.25, 1.4, tyre(0.60, 0.70, 0.98, 0.5, 1.20));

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
