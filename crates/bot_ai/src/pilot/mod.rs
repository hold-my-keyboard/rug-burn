//! Hands and feet: turns "go there, this fast" into throttle, steering, strafing and boost, dodging
//! whatever is in the way.

mod avoid;
mod controls;
mod rescue;

pub use avoid::{Feelers, Obstacle};

use crate::field::{Car, Field};
use crate::roads::Mobility;
use crate::skill::SkillProfile;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::Handling;
use rescue::Rescue;

/// When boost may be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoostWish {
    #[default]
    No,
    /// On a long clear straight.
    Handy,
    /// Now, for a jump, a ram or to get away.
    Now,
}

/// What the driver wants the car to do this tick.
#[derive(Clone, Copy, Debug)]
pub struct Wish {
    /// Point to drive at.
    pub point: Vec3,
    /// Speed to go at, 0 = stand still.
    pub speed: f32,
    /// Do not get slower than this if it can be helped.
    pub least: f32,
    /// World direction the nose should point at, for shells that can turn without driving there.
    pub face: Option<Vec3>,
    /// Committed: no swerving and no fear of edges.
    pub straight: bool,
    /// Drive backwards to the point.
    pub reverse: bool,
    pub boost: BoostWish,
    /// The one car that may be hit.
    pub prey: Option<SlotId>,
    /// Use the class action this tick.
    pub action: bool,
    /// Half the free width of the road, and where it came from: the safe way back.
    pub room: f32,
    pub from: Option<Vec3>,
}

/// A road with less space than this beside the car is no place for handbrake turns.
const TIGHT: f32 = 5.0;

impl Wish {
    pub fn stand(at: Vec3) -> Self {
        Self {
            point: at,
            speed: 0.0,
            least: 0.0,
            face: None,
            straight: false,
            reverse: false,
            boost: BoostWish::No,
            prey: None,
            action: false,
            room: 20.0,
            from: None,
        }
    }

    pub fn go(point: Vec3, speed: f32) -> Self {
        Self {
            point,
            speed,
            ..Self::stand(point)
        }
    }
}

/// What the driver remembers about driving.
#[derive(Clone, Debug, Default)]
pub struct Pilot {
    pub feelers: Feelers,
    rescue: Rescue,
    turnaround: controls::Turnaround,
}

impl Pilot {
    /// Seconds the car has been trying to move without getting anywhere.
    pub fn stuck_for(&self) -> f32 {
        self.rescue.stuck_for()
    }

    /// The car needed several tries to get free: the way it wanted to go is no good.
    pub fn gave_up(&mut self) -> bool {
        self.rescue.gave_up()
    }

    /// Everything the pilot needs for one tick. Writes only the driving part of the input.
    pub fn drive(
        &mut self,
        me: &Car,
        motion: &VehicleState,
        mobility: &Mobility,
        wish: &Wish,
        obstacles: &[Obstacle],
        skill: &SkillProfile,
        field: &Field,
        space: &Space,
        input: &mut DriveInput,
    ) {
        input.throttle = 0.0;
        input.steer = 0.0;
        input.strafe = 0.0;
        input.handbrake = false;
        input.boost = false;
        input.jump = false;
        input.pitch = 0.0;
        input.flip = motion.stuck_time > 0.3;
        input.action = wish.action;

        if !me.grounded {
            controls::fly(me, wish, input);
            // Hanging on an edge with all wheels in the air is not flying.
            self.rescue
                .hang(me, motion, wish, self.feelers.freer_side(), input);
            return;
        }

        let to_point = me.rotation.inverse() * (wish.point - me.position);
        let mut bearing = to_point.x.atan2(-to_point.z);
        let mut speed = wish.speed;
        self.feelers
            .feel(me, motion.speed, mobility, wish, obstacles, field, space);
        if speed > 0.0 && !wish.straight && !wish.reverse {
            let path = self
                .feelers
                .choose(bearing, to_point.length(), motion.speed, mobility);
            bearing = path.bearing;
            speed = speed.min(path.speed);
            if path.boxed_in {
                self.rescue.hurry();
            }
        }

        let careful = wish.room < mobility.width * 0.5 + TIGHT || self.feelers.cliff();
        // Where the tail has to go to get back onto safe ground.
        let retreat = wish
            .from
            .filter(|from| careful && from.distance(me.position) > mobility.length)
            .map(|from| {
                let back = me.rotation.inverse() * (me.position - from);
                back.x.atan2(-back.z)
            });
        let escaping = self.rescue.update(
            me,
            motion,
            mobility,
            wish,
            bearing,
            self.feelers.freer_side(),
            careful.then(|| retreat.unwrap_or(0.0)),
            input,
        );
        if escaping {
            self.turnaround = controls::Turnaround::default();
            return;
        }
        let order = controls::Order {
            bearing,
            distance: to_point.length(),
            speed,
            least: wish.least,
            reverse: wish.reverse,
            // Nobody turns on the spot next to an edge: the tail would swing over it.
            face: wish.face.filter(|_| !careful || speed > 0.5),
            careful,
        };
        controls::apply(
            me,
            motion,
            mobility,
            &order,
            &mut self.turnaround,
            self.feelers.behind(),
            input,
        );
        let handy = !careful;
        input.boost = self.wants_boost(motion, mobility, wish, bearing, speed, handy, skill);
        if self.should_hop(me, motion, mobility, obstacles, skill) {
            input.jump = true;
        }
    }

    /// Light cars jump over what lies in front of them: mines, puddles, a low wall of blocks.
    fn should_hop(
        &self,
        me: &Car,
        motion: &VehicleState,
        mobility: &Mobility,
        obstacles: &[Obstacle],
        skill: &SkillProfile,
    ) -> bool {
        let up = Handling::of(mobility.class).hop;
        if !rescue::can_hop(me)
            || motion.hop > 0.0
            || motion.speed < 12.0
            || skill.hazard_sense < 0.5
        {
            return false;
        }
        let flat = me.velocity.with_y(0.0);
        let speed = flat.length().max(1.0);
        let course = flat / speed;
        // Seconds and distance in the air.
        let flight = 2.0 * up / mobility.fall();
        let leap = speed * flight;
        obstacles.iter().any(|obstacle| {
            let offset = (obstacle.position - me.position).with_y(0.0);
            let along = offset.dot(course);
            let aside = (offset - course * along).length();
            let edge = along - obstacle.radius;
            obstacle.low
                && aside < obstacle.radius + mobility.width * 0.5
                // Off the ground shortly before it, down again behind it.
                && (0.0..speed * 0.12 + 2.0).contains(&edge)
                && leap > edge + obstacle.radius * 2.0
        })
    }

    fn wants_boost(
        &self,
        motion: &VehicleState,
        mobility: &Mobility,
        wish: &Wish,
        bearing: f32,
        speed: f32,
        handy: bool,
        skill: &SkillProfile,
    ) -> bool {
        if motion.overheated || self.turnaround.backing || wish.reverse {
            return false;
        }
        match wish.boost {
            BoostWish::No => false,
            BoostWish::Now => bearing.abs() < 0.5,
            BoostWish::Handy => {
                // Good drivers keep a reserve for emergencies.
                let reserve = 0.25 + 0.35 * skill.boost;
                let going = motion.boosting && motion.boost > 0.08;
                handy
                    && bearing.abs() < 0.12
                    && speed > mobility.top_speed * 0.85
                    && motion.speed > mobility.top_speed * 0.35
                    && self.feelers.clear_ahead() > 0.92
                    && motion.heat < 0.6
                    && (motion.boost > reserve + 0.3 || going && motion.boost > reserve)
            }
        }
    }
}
