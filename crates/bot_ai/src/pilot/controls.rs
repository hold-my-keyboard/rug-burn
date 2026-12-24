//! Steering and pedals for each kind of drive.

use super::Wish;
use crate::field::Car;
use crate::roads::Mobility;
use bevy::prelude::*;
use core_sim::prelude::*;
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

/// Steering per radian of course error, on top of what the arc to the point asks for, and how much
/// turning already under way counts against it.
const STEER_GAIN: f32 = 0.6;
const STEER_DAMPING: f32 = 0.10;
/// Drivers cut the arc a little.
const ARC_GAIN: f32 = 1.05;
/// Steering per radian when driving backwards.
const TAIL_GAIN: f32 = 2.4;
/// Beyond this angle a wheeled car backs up to turn around, if it is slow.
const BEHIND: f32 = 2.0;
/// The same for a point that is ahead but inside the turning circle.
const TOO_TIGHT: f32 = 1.2;
/// Backing up ends when the nose points this well, or after some seconds.
const TURNED: f32 = 0.85;
const BACKING_LIMIT: f32 = 2.8;
/// Seconds of driving forwards before backing up again: no rocking on the spot.
const BACKING_REST: f32 = 1.1;
/// The same after backing up led nowhere: a wall, or too weak a reverse gear for a deep rug.
const NO_WAY_BACK: f32 = 5.0;
/// Speed error at which the pedal is fully down, units/s.
const PEDAL: f32 = 3.5;
/// Above the wanted speed by this much the brakes come on.
const BRAKE_FROM: f32 = 3.0;
/// The tight turn, handbrake and gas together, is for places that nothing else gets round: the point
/// is this far to the side, only a circle of this share of the normal one leads there, and the car
/// is neither crawling nor flat out.
const TIGHT_TURN: f32 = 1.3;
const TIGHTER: f32 = 0.6;
const TIGHT_SPEED: Range<f32> = 14.0..50.0;

#[derive(Clone, Copy, Debug)]
pub struct Order {
    /// Direction to go, radians from the nose, right is positive.
    pub bearing: f32,
    /// Distance to the point being steered at.
    pub distance: f32,
    pub speed: f32,
    pub least: f32,
    pub reverse: bool,
    pub face: Option<Vec3>,
    /// Next to an edge or on a narrow road: no showing off.
    pub careful: bool,
}

/// A turn in three moves. Once begun it is carried through, or a long car would rock on the spot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turnaround {
    pub backing: bool,
    /// Seconds spent backing up, or below zero: seconds until that may happen again.
    clock: f32,
}

impl Turnaround {
    /// Decides whether to go backwards this tick. `room` is the free distance behind the car,
    /// `speed` its speed along the nose.
    fn update(&mut self, wanted: bool, turned: bool, room: f32, speed: f32) -> bool {
        self.clock += TICK;
        if self.backing {
            let futile = self.clock > 0.8 && speed > -1.0;
            if turned || futile || self.clock > BACKING_LIMIT || room < 1.5 {
                self.backing = false;
                self.clock = if futile { -NO_WAY_BACK } else { -BACKING_REST };
            }
        } else {
            self.clock = self.clock.min(0.0);
            if wanted && self.clock >= 0.0 && room > 4.0 {
                self.backing = true;
                self.clock = 0.0;
            }
        }
        self.backing
    }
}

/// `room` is the free distance behind the car.
pub fn apply(
    me: &Car,
    motion: &VehicleState,
    mobility: &Mobility,
    order: &Order,
    turnaround: &mut Turnaround,
    room: f32,
    input: &mut DriveInput,
) {
    match mobility.drive {
        DriveKind::Wheeled => wheeled(me, motion, mobility, order, turnaround, room, input),
        DriveKind::Tracked => tracked(me, motion, order, input),
        DriveKind::Mecanum | DriveKind::Hover => sliding(me, mobility, order, input),
    }
}

/// Turning rate around the car's own up axis, positive to the right.
fn turn_rate(me: &Car) -> f32 {
    -me.spin.dot(me.up())
}

fn pedal(speed: f32, wanted: f32) -> f32 {
    let missing = wanted - speed;
    if missing < -BRAKE_FROM {
        // Brakes: harder the more there is to lose.
        return (missing / (PEDAL * 2.0)).clamp(-1.0, -0.25);
    }
    // Rolling out costs nothing; the pedal only comes back below the wanted speed.
    ((missing + 1.0) / PEDAL).clamp(0.0, 1.0)
}

fn wheeled(
    me: &Car,
    motion: &VehicleState,
    mobility: &Mobility,
    order: &Order,
    turnaround: &mut Turnaround,
    room: f32,
    input: &mut DriveInput,
) {
    let speed = motion.speed;
    if order.speed <= 0.5 {
        *turnaround = Turnaround::default();
        input.throttle = if speed.abs() > 2.0 {
            -speed.signum()
        } else {
            0.0
        };
        input.handbrake = speed.abs() < 7.0;
        return;
    }
    let bearing = order.bearing;
    if order.reverse {
        // Steered at the point like a trailer: the tail goes where the wheels point.
        let tail = bearing - std::f32::consts::PI * bearing.signum();
        input.steer = (-tail * TAIL_GAIN).clamp(-1.0, 1.0);
        input.throttle = -pedal(-speed, order.speed);
        return;
    }

    // A point inside the turning circle cannot be reached going forward.
    let circle = mobility.turn_radius(speed.abs().max(5.0));
    let inside =
        order.distance < 2.0 * circle * bearing.abs().sin() * 0.92 && bearing.abs() > TOO_TIGHT;
    let wanted = (inside || bearing.abs() > BEHIND) && speed < 10.0;
    if turnaround.update(wanted, bearing.abs() < TURNED, room, speed) {
        input.steer = -bearing.signum();
        input.throttle = -1.0;
        return;
    }

    // The circle through the car and the point. Full lock is the tightest circle the tyres hold at
    // this speed, so the share of it that is needed is a matter of the two radii.
    let arc = order.distance.clamp(5.0, 40.0) / (2.0 * bearing.abs().sin().max(0.02));
    let share = if bearing.abs() > FRAC_PI_2 {
        1.0
    } else {
        mobility.turn_radius(speed) / arc
    };
    input.steer = (bearing.signum() * share * ARC_GAIN + bearing * STEER_GAIN
        - turn_rate(me) * STEER_DAMPING)
        .clamp(-1.0, 1.0);
    // How fast that circle can be driven.
    let bend = if bearing.abs() > 0.1 {
        mobility.bend_speed(arc.max(circle * 0.8)).max(8.0)
    } else {
        f32::INFINITY
    };
    let wanted = order.speed.min(bend).max(order.least);
    input.throttle = pedal(speed, wanted);

    // Around a hairpin the tail comes round on the handbrake, with the foot on the gas.
    let agile = matches!(
        mobility.class,
        VehicleClass::Buggy | VehicleClass::Muscle | VehicleClass::Crawler
    );
    let needs = if bearing.abs() > FRAC_PI_2 {
        order.distance * 0.5
    } else {
        arc
    };
    if agile
        && !order.careful
        && bearing.abs() > TIGHT_TURN
        && needs < circle * TIGHTER
        && TIGHT_SPEED.contains(&speed)
    {
        input.handbrake = true;
        input.throttle = 1.0;
        input.steer = bearing.signum();
    }
}

fn tracked(me: &Car, motion: &VehicleState, order: &Order, input: &mut DriveInput) {
    let standing = order.speed <= 0.5;
    // A narrow road has no room to turn a long hull round: out again the way it came.
    let backwards = order.reverse || order.careful && order.bearing.abs() > BEHIND;
    let bearing = if standing {
        // Standing tanks turn their armour to the threat.
        match order.face {
            Some(face) => bearing_of(me, face),
            None => 0.0,
        }
    } else if backwards {
        order.bearing - std::f32::consts::PI * order.bearing.signum()
    } else {
        order.bearing
    };
    input.steer = (bearing * 2.2 - turn_rate(me) * 0.22).clamp(-1.0, 1.0);
    if standing {
        input.throttle = (-motion.speed / 4.0).clamp(-1.0, 1.0);
        if motion.speed.abs() < 1.0 {
            input.throttle = 0.0;
        }
        return;
    }
    // Turn first, then go: a tank that drives while turning describes a huge circle.
    let aligned = ((1.15 - bearing.abs()) / 0.75).clamp(0.0, 1.0);
    let wanted = (order.speed * aligned).max(order.least);
    input.throttle = if backwards {
        -pedal(-motion.speed, wanted)
    } else {
        pedal(motion.speed, wanted)
    };
}

/// Roller wheels and air cushions: driving and turning have nothing to do with each other.
fn sliding(me: &Car, mobility: &Mobility, order: &Order, input: &mut DriveInput) {
    let local_velocity = me.rotation.inverse() * me.velocity;
    let ahead = -local_velocity.z;
    let aside = local_velocity.x;
    let bearing = order.bearing;
    let facing = match order.face {
        Some(face) => bearing_of(me, face),
        // The point to stand at is no direction to look in.
        None if order.speed <= 0.5 => 0.0,
        None if order.reverse => bearing - std::f32::consts::PI * bearing.signum(),
        None => bearing,
    };
    input.steer = (facing * 2.0 - turn_rate(me) * 0.35).clamp(-1.0, 1.0);

    let wanted = Vec2::new(bearing.sin(), bearing.cos()) * order.speed;
    // Sideways these shells do about 60 % of their top speed.
    let side_speed = mobility.top_speed * 0.62;
    input.strafe = ((wanted.x + (wanted.x - aside) * 0.8) / side_speed).clamp(-1.0, 1.0);
    let missing = wanted.y - ahead;
    input.throttle = if wanted.y > ahead {
        (missing / PEDAL).clamp(0.0, 1.0)
    } else {
        (missing / (PEDAL * 2.0)).clamp(-1.0, 0.0)
    };
    if order.speed <= 0.5 {
        input.strafe = (-aside / 6.0).clamp(-1.0, 1.0);
        input.throttle = (-ahead / 6.0).clamp(-1.0, 1.0);
    }
}

fn bearing_of(me: &Car, direction: Vec3) -> f32 {
    let local = me.rotation.inverse() * direction;
    local.x.atan2(-local.z)
}

/// In the air: cars level themselves, the driver only turns the nose to where the car is flying.
pub fn fly(me: &Car, wish: &Wish, input: &mut DriveInput) {
    // Wheels that already turn do not grab when they touch down.
    input.throttle = if wish.speed > 0.0 && !wish.reverse {
        1.0
    } else {
        0.0
    };
    let course = if me.velocity.with_y(0.0).length() > 6.0 {
        me.velocity
    } else {
        wish.point - me.position
    };
    input.steer = (bearing_of(me, course.with_y(0.0)) * 1.5 - turn_rate(me) * 0.4).clamp(-1.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::{car, mobility};

    /// What a driver who stands still presses to go somewhere.
    fn pedals(shell: Shell, bearing: f32, speed: f32, careful: bool) -> DriveInput {
        let order = Order {
            bearing,
            distance: 30.0,
            speed,
            least: 0.0,
            reverse: false,
            face: None,
            careful,
        };
        pressed(shell, 0.0, &order)
    }

    /// The same at a speed.
    fn pressed(shell: Shell, speed: f32, order: &Order) -> DriveInput {
        let motion = VehicleState { speed, ..default() };
        let mut input = DriveInput::default();
        apply(
            &car(shell, Vec3::ZERO),
            &motion,
            &mobility(shell),
            order,
            &mut Turnaround::default(),
            50.0,
            &mut input,
        );
        input
    }

    #[test]
    fn the_handbrake_is_for_very_tight_turns_only() {
        let turn = |bearing, distance, careful| {
            let order = Order {
                bearing,
                distance,
                speed: 40.0,
                least: 0.0,
                reverse: false,
                face: None,
                careful,
            };
            pressed(Shell::Nightshift, 35.0, &order)
        };
        assert!(!turn(0.9, 25.0, false).handbrake, "a normal corner");
        assert!(
            !turn(3.0, 90.0, false).handbrake,
            "there is room to turn round"
        );
        let hairpin = turn(2.4, 14.0, false);
        assert!(hairpin.handbrake && hairpin.throttle > 0.9 && hairpin.steer > 0.9);
        assert!(!turn(2.4, 14.0, true).handbrake, "next to an edge");
    }

    #[test]
    fn a_tank_backs_out_of_a_narrow_road() {
        let narrow = pedals(Shell::Thimble, 3.0, 30.0, true);
        assert!(narrow.throttle < -0.5, "{narrow:?}");
        assert!(narrow.steer.abs() < 0.6, "{narrow:?}");
        // With room around it, it turns on the spot.
        let open = pedals(Shell::Thimble, 3.0, 30.0, false);
        assert!(open.steer > 0.9 && open.throttle < 0.3, "{open:?}");
    }

    #[test]
    fn a_standing_loader_does_not_spin() {
        for shell in [Shell::Forkful, Shell::Skiff] {
            let still = pedals(shell, std::f32::consts::PI, 0.0, false);
            assert_eq!((still.steer, still.throttle), (0.0, 0.0), "{shell:?}");
        }
    }

    #[test]
    fn a_turn_in_three_moves_does_not_rock_on_the_spot() {
        let mut turn = Turnaround::default();
        let mut changes = 0;
        let mut before = false;
        // The point stays behind the car for ten seconds, whatever the car does.
        for _ in 0..600 {
            let now = turn.update(true, false, 50.0, -8.0);
            changes += u32::from(now != before);
            before = now;
        }
        assert!((3..=8).contains(&changes), "{changes} changes of direction");
        assert!(!turn.update(true, true, 50.0, -8.0));
        // Never into a wall.
        let mut turn = Turnaround::default();
        assert!(!turn.update(true, false, 1.0, 0.0));
        // Wheels that only spin are no way back.
        let backing = (0..240)
            .filter(|_| turn.update(true, false, 50.0, 0.0))
            .count();
        assert!((30..70).contains(&backing), "tried for {backing} ticks");
    }
}
