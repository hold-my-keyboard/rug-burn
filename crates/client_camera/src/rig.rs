//! Where the camera looks and what it circles around: the part with character.
//!
//! Two ways of looking share one yaw and pitch. While the player moves the mouse or the right
//! stick, the view is fixed to the room and the car turns underneath it. Left alone, the view swings
//! in behind the car and *chases* it: the car leads into turns, the view leans towards where a
//! drifting or flying car is going, tilts with ramps and looks down at the landing.
//!
//! Yaw and pitch belong to the *aim line*, which the guns and the crosshair go by. The eye sits a
//! little higher than straight behind it, and the picture looks a little further down, so that the
//! driver sees the road: [`CameraRig::arm`] and [`CameraRig::lens`] add that.
//!
//! Nothing in here touches the world, so all of it can be tested with numbers.

use super::framing::{Framing, Taste};
use super::math::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Steepest look down and up, in radians.
pub const PITCH_DOWN: f32 = -1.25;
pub const PITCH_UP: f32 = 1.0;
/// The picture and the arm go further down than the aim line, but never past straight down.
const STEEPEST: f32 = -1.5;
/// The eye sinks behind the car up to this pitch of its arm over the ground; looking further up only
/// turns the view.
const ORBIT_UP: f32 = 0.02;
const ORBIT_KNEE: f32 = 0.08;
/// Rate at which the camera learns how steep the ground is.
const SLOPE_RATE: f32 = 5.0;

/// Speed in units/s from which the view swings back behind the car on its own.
const SWING_SPEED: f32 = 4.0;
/// Seconds the swing takes to get up to speed.
const SWING_TIME: f32 = 0.9;
/// Spring rate at the start of the swing.
const SWING_RATE: f32 = 2.4;
/// Share of the car's turning speed the view knows about. The rest is how far the car leads.
const TURN_FEED: f32 = 0.45;
/// The car never leads by more than this many radians.
const TURN_LEASH: f32 = 0.42;
/// While the player aims the leash is so long that it does nothing; it shortens at this rate.
const LOOSE_LEASH: f32 = 60.0;
const LEASH_RATE: f32 = 4.0;
/// The view turns as fast as the car up to the first speed and never faster than the second one,
/// radians per second. A car that spins does so in the picture: nobody can read a room that whirls.
const TURN_SPEEDS: (f32, f32) = (2.6, 3.6);
/// What the view owes to the car after a spin is made up for at this rate.
const CATCH_UP: f32 = 2.6;
/// How fast the view turns towards where the car slides. A crash changes that from one tick to the
/// next, and the view must not jump with it.
const DRIFT_RATE: f32 = 5.0;

/// How far the view leans from the nose towards the direction of travel: sliding on the ground,
/// flying, and for shells that slide sideways on purpose.
const DRIFT_LOOK: f32 = 0.55;
const FLIGHT_LOOK: f32 = 0.85;
const STRAFE_LOOK: f32 = 0.15;
/// How fast the view returns to the nose after a look around in the air, 1/s, and how close is there.
const RETURN_RATE: f32 = 14.0;
const RETURNED: f32 = 0.06;
/// Speeds in units/s between which the view begins to lean there: on the ground, and in the air
/// towards the landing.
const DRIFT_SPEEDS: (f32, f32) = (6.0, 17.0);
const FLIGHT_SPEEDS: (f32, f32) = (7.0, 24.0);
/// Seconds in the air after which a hop counts as a jump.
const JUMP_TIME: f32 = 0.20;
/// Share of a slope the view tilts with, and of the flight path in the air.
const SLOPE_TILT: f32 = 0.72;
const FLIGHT_TILT: f32 = 0.42;
const TILT_RATE: f32 = 3.6;
/// Looks down this much more, radians, when it hangs over the car because of a wall behind it.
const SQUEEZE_TILT: f32 = 0.14;
/// Share of a banked track the view rolls with, and the most it rolls, radians.
const BANK_ROLL: f32 = 0.16;
const BANK_LIMIT: f32 = 0.07;

/// Spring rates of the point the camera circles: along the ground and up and down.
const ANCHOR_RATE: f32 = 8.5;
const RISE_RATE: f32 = 9.0;
const RISE_FEED: f32 = 0.65;
/// The car gets away from the camera by at most this share of the distance.
const ANCHOR_LEASH: f32 = 0.28;
/// Rate of the changes of distance with speed, and of the framing with the car and the settings.
const REACH_RATE: f32 = 3.6;
/// A new picture starts this many times too far away and moves in.
const START_STRETCH: f32 = 1.35;
/// A jump further than this in one frame is a respawn, not a movement.
const TELEPORT: f32 = 14.0;

/// Circling the remains of a car, or the winner: radians per second, pitch, and the rate at which
/// the camera gets there from wherever it was.
const CIRCLE_SPEED: f32 = 0.30;
pub const CIRCLE_PITCH: f32 = -0.27;
const CIRCLE_RATE: f32 = 2.4;
/// Fastest turn to bring somebody into view behind the remains, radians per second.
const SEARCH_SPEED: f32 = 1.6;
/// Whoever is nearer to the remains than this is in the picture from any side.
const SEARCH_ROOM: f32 = 6.0;
/// The remains fly and tumble, and get away from the middle of the picture by at most this share of
/// the distance.
const CIRCLE_LEASH: f32 = 0.25;

/// What the camera follows, as it is on screen this frame.
#[derive(Clone, Copy, Debug)]
pub struct Subject {
    pub entity: Entity,
    pub shell: Shell,
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    /// Seconds since a wheel last touched the ground.
    pub air_time: f32,
    pub boosting: bool,
    /// The person at this computer steers it through the air by looking.
    pub guided: bool,
    pub top_speed: f32,
    /// It tows a sentry.
    pub trailer: bool,
    /// How the player likes to sit behind it.
    pub taste: Taste,
}

impl Subject {
    /// Where the camera sits around it.
    pub fn framing(&self) -> Framing {
        Framing::of(self.shell.spec(), self.trailer, self.taste)
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// Speed as a share of the top speed.
    pub fn speed_share(&self) -> f32 {
        self.velocity.length() / self.top_speed.max(1.0)
    }

    fn flying(&self) -> bool {
        self.air_time > JUMP_TIME
    }
}

/// What the player asks of the view, apart from turning it (see [`CameraRig::aim_by`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// The trigger is down. A view that was aimed by hand then stays where it is.
    pub holding: bool,
    /// Look behind the car.
    pub back: bool,
    /// Look around without steering a car in the air.
    pub free: bool,
    /// Seconds without a movement before the view swings back behind the car.
    pub patience: f32,
}

/// From the pivot to the eye, for an arm with this yaw and pitch. Looking up steeply does not push
/// the eye into ground that rises by `slope` radians along the view.
pub fn orbit(yaw: f32, pitch: f32, slope: f32) -> Vec3 {
    let limit = slope + ORBIT_UP;
    let over = (pitch - limit).max(0.0);
    -direction(yaw, pitch.min(limit) + soft_limit(over, ORBIT_KNEE))
}

/// The state of the camera. Everything public is a result that others may read.
#[derive(Resource, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct CameraRig {
    /// The aim line in world space, radians, before shake. Yaw 0 looks along `-Z`, positive
    /// turns left; positive pitch looks up.
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// The eye sits higher around the pivot than straight behind the aim line, by this angle.
    pub lift: f32,
    /// The picture looks further down than the aim line, by this angle.
    pub dip: f32,
    /// Position of the lens, before shake.
    pub eye: Vec3,
    /// The point the camera circles, just over the roof.
    pub pivot: Vec3,
    /// How steeply the ground rises along the view, radians, smoothed.
    pub slope: f32,
    /// 0 = the player aims by hand, 1 = the camera chases the car.
    pub chase: f32,
    /// Seconds since the player last moved the view.
    pub idle: f32,
    /// This frame does not continue the last one: a respawn, a look back, a change of view.
    pub cut: bool,
    /// The view does not steer the car in the air: the driver has let go of it, or the view is on its
    /// way back to the nose.
    pub free: bool,
    /// Pitch of the view behind a car on level ground. Looking like that, a flying car is level too.
    pub rest: f32,
    /// 0 = room enough behind the car, 1 = a wall at its bumper has pushed the lens up over the
    /// roof. The arm finds out, the view then looks down on the car.
    pub squeeze: f32,

    subject: Option<Entity>,
    loose: bool,
    back: bool,
    before_back: Option<(f32, f32)>,
    turn: Spring<f32>,
    tilt: Spring<f32>,
    bank: Spring<f32>,
    anchor: Spring<Vec2>,
    rise: Spring<f32>,
    reach: Spring<f32>,
    leash: f32,
    lean: Vec3,
    /// Speed of the circle around a wreck, radians/s, and how much steeper than usual it looks down.
    swing: f32,
    steeper: f32,
    heading: f32,
    /// How far the view looks to the side, into a slide.
    drift: f32,
    last_goal: f32,
    /// Where the view would point if there were no limit to its speed.
    led: f32,
    last_anchor: Vec3,
    /// Where the car was drawn in the last update.
    followed: Vec3,
}

impl CameraRig {
    /// Direction the player aims along, before shake. It meets the picture above its middle.
    pub fn view(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }

    /// How the lens is turned, before shake.
    pub fn rotation(&self) -> Quat {
        self.lens(self.yaw, self.pitch)
    }

    /// How the lens is turned when the aim line has this yaw and pitch.
    pub fn lens(&self, yaw: f32, pitch: f32) -> Quat {
        let down = (pitch - self.dip).max(STEEPEST);
        Quat::from_euler(EulerRot::YXZ, yaw, down, self.roll)
    }

    /// From the pivot to the eye when the aim line has this yaw and pitch.
    pub fn arm(&self, yaw: f32, pitch: f32) -> Vec3 {
        orbit(yaw, (pitch - self.lift).max(STEEPEST), self.slope)
    }

    /// Distance the camera would like to have, before the furniture has its say.
    pub fn reach(&self) -> f32 {
        self.reach.value
    }

    /// Along the aim line from the lens to the car. What is nearer is not worth aiming at.
    pub fn length(&self) -> f32 {
        (self.pivot - self.eye).dot(self.view()).max(0.0)
    }

    /// Where the lens is when the car it follows is at `position`. The simulation runs a little
    /// ahead of the picture, and the gun aims in the simulation.
    pub fn eye_from(&self, position: Vec3) -> Vec3 {
        position + (self.eye - self.followed)
    }

    /// Forgets the past: the next picture starts at its goal instead of moving there.
    pub fn release(&mut self) {
        self.subject = None;
        self.loose = true;
    }

    /// Turns the view by hand: radians, x to the left, y up.
    pub fn aim_by(&mut self, turn: Vec2) {
        self.yaw = wrap(self.yaw + turn.x);
        self.pitch = (self.pitch + turn.y).clamp(PITCH_DOWN, PITCH_UP);
        self.turn = Spring::at(self.yaw);
        self.led = self.yaw;
        self.tilt = Spring::at(self.pitch);
        self.leash = LOOSE_LEASH;
        self.chase = 0.0;
        self.idle = 0.0;
    }

    /// In the air the view belongs to the hands alone, because the car follows it. After a look around it
    /// returns to the nose, or the car would turn to whatever was shot at last.
    fn fly(&mut self, subject: &Subject, look: &Look, dt: f32) {
        let (yaw, pitch) = (self.yaw, self.pitch);
        self.aim_by(Vec2::ZERO);
        if look.free || look.back {
            self.free = true;
        } else if self.free {
            let nose = subject.forward();
            let off = Vec2::new(
                wrap(yaw_of(nose) - yaw),
                nose.y.clamp(-1.0, 1.0).asin().clamp(PITCH_DOWN, PITCH_UP) + self.rest - pitch,
            );
            self.aim_by(off * ease(RETURN_RATE, dt));
            self.free = off.length() > RETURNED;
        }
    }

    /// Moves on by one frame.
    pub fn update(&mut self, subject: &Subject, look: &Look, dt: f32) {
        let frame = subject.framing();
        let anchor = self.anchor_goal(subject, &frame, dt);
        let jump = TELEPORT + subject.velocity.length() * dt * 2.0;
        self.cut = self.subject != Some(subject.entity) || anchor.distance(self.last_anchor) > jump;
        if self.cut {
            self.start(subject, &frame);
        }
        if look.back != self.back {
            self.turn_around(subject, &frame, look.back);
        }
        self.rest = frame.pitch;
        if subject.guided {
            self.fly(subject, look, dt);
        } else {
            self.free = false;
        }

        let goal = self.yaw_goal(subject, ease(DRIFT_RATE, dt));
        let turned = wrap(goal - self.last_goal);
        self.last_goal = goal;
        // Firing keeps a view that was aimed by hand, but not one that follows the car anyway.
        let held = look.holding && self.chase < 0.5;
        self.idle = if held { 0.0 } else { self.idle + dt };
        let moving = subject.velocity.length() > SWING_SPEED || self.chase > 0.0;
        if self.idle > look.patience && moving {
            self.chase = (self.chase + dt / SWING_TIME).min(1.0);
        }
        if self.chase > 0.0 {
            let rate = SWING_RATE + (frame.turn_rate - SWING_RATE) * smooth(0.0, 1.0, self.chase);
            // The nearest of all the equal angles, so the view never takes the long way round.
            let near = self.turn.value + wrap(goal - self.turn.value);
            self.turn.trail(near - turned, near, rate, TURN_FEED, dt);
            self.leash += (TURN_LEASH - self.leash) * ease(LEASH_RATE, dt);
            let led = near - soft_limit(near - self.turn.value, self.leash);
            self.turn_to(led, dt);
            self.tilt
                .settle(self.pitch_goal(subject, &frame), TILT_RATE, dt);
            self.pitch = self.tilt.value.clamp(PITCH_DOWN, PITCH_UP);
        }
        self.bank
            .settle(self.roll_goal(subject) * self.chase, TILT_RATE, dt);
        self.roll = self.bank.value;
        self.slope += (self.slope_goal(subject) - self.slope) * ease(SLOPE_RATE, dt);
        self.lift += (frame.lift - self.lift) * ease(REACH_RATE, dt);
        self.dip += (frame.dip - self.dip) * ease(REACH_RATE, dt);

        let boost = f32::from(u8::from(subject.boosting));
        let reach = frame.distance_at(subject.speed_share(), boost);
        self.reach.settle(reach, REACH_RATE, dt);

        let (from, to) = (self.last_anchor, anchor);
        self.anchor.follow(from.xz(), to.xz(), ANCHOR_RATE, dt);
        self.rise.trail(from.y, to.y, RISE_RATE, RISE_FEED, dt);
        self.last_anchor = anchor;
        self.followed = subject.position;
        let trailing = Vec3::new(self.anchor.value.x, self.rise.value, self.anchor.value.y);
        self.pivot = to + soft_limit_vec(trailing - to, frame.distance * ANCHOR_LEASH);
    }

    /// Moves on by one frame around a point, slowly, from wherever the camera is now. With `behind`
    /// it turns until that place is in the picture beyond the point, and stops there. Nobody aims
    /// here: the point is in the middle of the picture.
    pub fn circle(&mut self, centre: Vec3, distance: f32, behind: Option<Vec3>, dt: f32) {
        let behind = behind
            .map(|place| place - centre)
            .filter(|way| way.xz().length() > SEARCH_ROOM)
            .map(yaw_of);
        self.cut = self.loose;
        if self.loose {
            *self = Self {
                cut: true,
                yaw: behind.unwrap_or(self.yaw),
                pitch: CIRCLE_PITCH,
                tilt: Spring::at(CIRCLE_PITCH),
                anchor: Spring::at(centre.xz()),
                rise: Spring::at(centre.y),
                reach: Spring::at(distance),
                ..default()
            };
        }
        if self.cut || self.subject.is_some() {
            self.last_anchor = centre;
        }
        // Whatever is followed next starts anew.
        self.subject = None;
        let speed = behind.map_or(CIRCLE_SPEED, |yaw| {
            soft_limit(wrap(yaw - self.yaw) * CIRCLE_RATE, SEARCH_SPEED)
        });
        self.swing += (speed - self.swing) * ease(CIRCLE_RATE * 2.0, dt);
        self.yaw = wrap(self.yaw + self.swing * dt);
        self.tilt
            .settle(CIRCLE_PITCH + self.steeper, CIRCLE_RATE, dt);
        self.pitch = self.tilt.value.clamp(PITCH_DOWN, PITCH_UP);
        self.bank.settle(0.0, TILT_RATE, dt);
        self.roll = self.bank.value;
        self.slope += (0.0 - self.slope) * ease(SLOPE_RATE, dt);
        self.lift -= self.lift * ease(CIRCLE_RATE, dt);
        self.dip -= self.dip * ease(CIRCLE_RATE, dt);
        self.reach.settle(distance, CIRCLE_RATE, dt);
        let (from, rate) = (self.last_anchor, CIRCLE_RATE * 2.0);
        self.anchor.follow(from.xz(), centre.xz(), rate, dt);
        self.rise.follow(from.y, centre.y, rate, dt);
        self.last_anchor = centre;
        let trailing = Vec3::new(self.anchor.value.x, self.rise.value, self.anchor.value.y);
        self.pivot = centre + soft_limit_vec(trailing - centre, distance * CIRCLE_LEASH);
    }

    /// Cuts to another side of the circle, and looks down from there at `pitch` from now on.
    pub fn circle_from(&mut self, yaw: f32, pitch: f32) {
        self.yaw = wrap(yaw);
        self.pitch = pitch.clamp(PITCH_DOWN, PITCH_UP);
        self.tilt = Spring::at(self.pitch);
        self.steeper = self.pitch - CIRCLE_PITCH;
        self.lift = 0.0;
        self.dip = 0.0;
        self.swing = 0.0;
        self.cut = true;
    }

    /// Right behind the subject, at rest.
    fn start(&mut self, subject: &Subject, frame: &Framing) {
        let kept = *self;
        *self = Self {
            cut: true,
            subject: Some(subject.entity),
            leash: TURN_LEASH,
            chase: 1.0,
            idle: 100.0,
            lean: Vec3::Y,
            heading: yaw_of(subject.forward()),
            lift: frame.lift,
            dip: frame.dip,
            back: kept.back,
            eye: kept.eye,
            ..default()
        };
        let anchor = subject.position + Vec3::Y * frame.height;
        self.last_anchor = anchor;
        self.anchor = Spring {
            value: anchor.xz(),
            velocity: subject.velocity.xz(),
        };
        self.rise = Spring {
            value: anchor.y,
            velocity: subject.velocity.y,
        };
        self.reach = Spring::at(frame.distance_at(subject.speed_share(), 0.0) * START_STRETCH);
        self.face_goal(subject, frame);
        self.slope = self.slope_goal(subject);
    }

    /// Puts the view where the chase wants it, without a movement.
    fn face_goal(&mut self, subject: &Subject, frame: &Framing) {
        self.last_goal = self.yaw_goal(subject, 1.0);
        self.yaw = wrap(self.last_goal);
        self.led = self.yaw;
        self.turn = Spring::at(self.yaw);
        self.pitch = self.pitch_goal(subject, frame);
        self.tilt = Spring::at(self.pitch);
        self.chase = 1.0;
        self.leash = TURN_LEASH;
        self.idle = 100.0;
    }

    /// Looking back and forward again are cuts: a fast half turn only makes people dizzy.
    fn turn_around(&mut self, subject: &Subject, frame: &Framing, back: bool) {
        let aimed = (self.chase < 0.5).then_some((self.yaw, self.pitch));
        self.back = back;
        self.cut = true;
        self.face_goal(subject, frame);
        if back {
            self.before_back = aimed;
        } else if let Some((yaw, pitch)) = self.before_back.take() {
            self.yaw = yaw;
            self.pitch = pitch;
            self.aim_by(Vec2::ZERO);
        }
    }

    /// Point over the roof. Half of the height follows the tilt of the car, so that the way to the
    /// eye stays clear of the roof on ramps and banked track without copying every bump.
    fn anchor_goal(&mut self, subject: &Subject, frame: &Framing, dt: f32) -> Vec3 {
        let up = if subject.flying() {
            Vec3::Y
        } else {
            subject.rotation * Vec3::Y
        };
        if self.subject != Some(subject.entity) {
            self.lean = up;
        }
        self.lean += (up - self.lean) * ease(6.0, dt);
        let half = 0.5 * self.lean.y.clamp(0.0, 1.0);
        let axis = Vec3::Y.lerp(self.lean, half).normalize_or(Vec3::Y);
        subject.position + axis * frame.height
    }

    /// Turns the view towards `led`, which moves on by itself, at no more than a bearable speed.
    fn turn_to(&mut self, led: f32, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let moved = wrap(led - self.led);
        self.led = wrap(led);
        // Nothing, unless the view had to stay behind. Half a turn away both ways are as good:
        // the sine keeps it from changing its mind there.
        let owed = wrap(led - self.yaw - moved).sin();
        let speed = (moved + owed * ease(CATCH_UP, dt)) / dt;
        let (calm, fastest) = TURN_SPEEDS;
        let over = (speed.abs() - calm).max(0.0);
        let bearable = speed.abs().min(calm) + soft_limit(over, fastest - calm);
        self.yaw = wrap(self.yaw + bearable.copysign(speed) * dt);
    }

    /// Behind the car, turned towards where it really goes. `eased` is how much of a change in the
    /// slide counts already, 0 to 1.
    fn yaw_goal(&mut self, subject: &Subject, eased: f32) -> f32 {
        let forward = subject.forward();
        // A car standing on its nose has no heading: keep the last one.
        if forward.xz().length() > 0.3 {
            self.heading = yaw_of(forward);
        }
        let speed = subject.velocity.xz().length();
        let slip = wrap(yaw_of(subject.velocity) - self.heading);
        // Reversing and spinning out are not directions to look into.
        let certain = smooth(DRIFT_SPEEDS.0, DRIFT_SPEEDS.1, speed)
            * (1.0 - smooth(1.15, FRAC_PI_2 + 0.3, slip.abs()));
        let share = match subject.shell.spec().drive {
            _ if subject.flying() => FLIGHT_LOOK,
            DriveKind::Mecanum | DriveKind::Hover => STRAFE_LOOK,
            _ => DRIFT_LOOK,
        };
        self.drift += (slip * share * certain - self.drift) * eased;
        let goal = self.heading + self.drift;
        wrap(if self.back { goal + PI } else { goal })
    }

    fn pitch_goal(&self, subject: &Subject, frame: &Framing) -> f32 {
        let tilt = if subject.flying() {
            let speed = smooth(FLIGHT_SPEEDS.0, FLIGHT_SPEEDS.1, subject.velocity.length());
            pitch_of(subject.velocity) * FLIGHT_TILT * speed
        } else {
            // A car that tumbles or stands on its nose is not on a slope.
            let upright = smooth(0.35, 0.75, (subject.rotation * Vec3::Y).y);
            pitch_of(subject.forward()) * SLOPE_TILT * upright
        };
        let tilt = tilt.clamp(-0.7, 0.6);
        let resting = frame.pitch - SQUEEZE_TILT * self.squeeze;
        resting + if self.back { -tilt } else { tilt }
    }

    /// Slope of the ground under the car along the view.
    fn slope_goal(&self, subject: &Subject) -> f32 {
        let up = subject.rotation * Vec3::Y;
        if subject.guided {
            // High above the ground the eye may go below the car, or a climbing car would leave the picture.
            return PITCH_UP;
        }
        if subject.flying() || up.y < 0.35 {
            return 0.0;
        }
        let along = direction(self.yaw, 0.0);
        (-up.dot(along) / up.y).atan()
    }

    /// A little of the bank of the track.
    fn roll_goal(&self, subject: &Subject) -> f32 {
        let up = subject.rotation * Vec3::Y;
        if subject.flying() || up.y < 0.3 {
            return 0.0;
        }
        let side = subject.forward().cross(Vec3::Y).normalize_or(Vec3::X);
        let bank = -up.dot(side).clamp(-1.0, 1.0).asin();
        let bank = if self.back { -bank } else { bank };
        soft_limit(bank * BANK_ROLL, BANK_LIMIT)
    }
}

#[cfg(test)]
mod tests;
