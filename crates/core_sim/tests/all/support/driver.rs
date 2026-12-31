//! Simple drivers for the balance duels. Each class fights the way it is meant to: light cars
//! circle, trucks and crawlers make ramming runs, tanks turn their armour to the enemy, loaders
//! slide sideways. They aim like people: a little late and never quite right.

use bevy::prelude::*;
use core_sim::combat::aim;
use core_sim::prelude::*;
use core_sim::rng::SimRng;
use std::collections::VecDeque;
use std::f32::consts::PI;

/// Half the size of the room the duels take place in.
pub const ROOM: f32 = 200.0;
/// Seconds between something happening and the driver reacting to it.
const REACTION: f32 = 0.17;
/// How far off the aim wanders, radians (one standard deviation), and how much more for every
/// radian per second at which the target crosses the view.
const AIM_ERROR: f32 = 0.016;
const AIM_LAG: f32 = 0.045;
/// How quickly the aim wanders, per second.
const AIM_DRIFT: f32 = 2.5;

/// What a driver knows about a car.
#[derive(Clone, Debug)]
pub struct Seen {
    pub shell: Shell,
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub mass: f32,
    pub state: VehicleState,
    pub primary: PrimaryState,
    pub item: SecondaryState,
    pub status: Status,
    pub turret: Turret,
}

impl Seen {
    fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    fn center(&self) -> Vec3 {
        self.position + self.rotation * Vec3::Y * self.shell.spec().size.y * 0.5
    }

    /// Angle to a point in the ground plane: 0 ahead, positive to the right.
    fn bearing(&self, point: Vec3) -> f32 {
        let local = self.rotation.inverse() * (point - self.position);
        local.x.atan2(-local.z)
    }
}

pub struct Driver {
    loadout: Loadout,
    rng: SimRng,
    memory: VecDeque<(Vec3, Vec3)>,
    error: Vec2,
    /// Which way round it circles: 1 or -1.
    side: f32,
    turn_at: f32,
    /// Ramming runs: driving away to get up speed again.
    leaving: bool,
    cooling: bool,
}

impl Driver {
    pub fn new(loadout: Loadout, seed: u64) -> Self {
        let mut rng = SimRng::seeded(seed);
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let turn_at = rng.range(2.0, 6.0);
        Self {
            loadout,
            rng,
            memory: VecDeque::new(),
            error: Vec2::ZERO,
            side,
            turn_at,
            leaving: false,
            cooling: false,
        }
    }

    pub fn decide(&mut self, me: &Seen, foe: &Seen, time: f32) -> DriveInput {
        let mut input = DriveInput::default();
        self.memory.push_back((foe.center(), foe.velocity));
        while self.memory.len() > (REACTION * TICK_HZ as f32) as usize {
            self.memory.pop_front();
        }
        // What it saw a moment ago, carried on in its head.
        let (center, velocity) = self.memory[0];
        let late = self.memory.len() as f32 / TICK_HZ as f32;
        let center = center + velocity * late;

        self.aim(me, center, velocity, &mut input);
        self.shoot(me, center, &mut input);
        self.use_item(me, foe, center, &mut input);
        self.steer(me, foe, center, velocity, time, &mut input);
        input
    }

    fn aim(&mut self, me: &Seen, center: Vec3, velocity: Vec3, input: &mut DriveInput) {
        let step = AIM_DRIFT / TICK_HZ as f32;
        let kick = Vec2::new(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0));
        // A random walk that is pulled back, with a standard deviation of 1.
        self.error += -self.error * step + kick * (6.0 * step).sqrt();
        let offset = center - me.position;
        let crossing = (velocity - me.velocity).cross(offset).length() / offset.length_squared();
        let off = self.error * (AIM_ERROR + AIM_LAG * crossing);
        let (muzzle, _) = core_sim::combat::muzzle(
            &Vehicle {
                slot: SlotId(0),
                shell: me.shell,
            },
            &me.turret,
            me.position,
            me.rotation,
        );
        let gun = self.loadout.primary;
        let point = aim::aim_point(
            gun,
            me.shell,
            aim::charge_for(offset.length()),
            muzzle,
            center,
            velocity,
        );
        input.look_along(point - muzzle);
        input.aim_yaw += off.x;
        input.aim_pitch += off.y * 0.3;
    }

    fn shoot(&mut self, me: &Seen, center: Vec3, input: &mut DriveInput) {
        let gun = self.loadout.primary;
        let distance = me.position.distance(center);
        let barrel = me.rotation * me.turret.local_rotation() * Vec3::NEG_Z;
        let off = barrel.angle_between(input.aim());
        self.cooling = me.state.overheated || me.state.heat > if self.cooling { 0.55 } else { 0.9 };
        let reach = aim::effective_range(gun, me.shell);
        let (reach, cone) = match gun {
            PrimaryWeapon::Torch => (reach + 3.0, 0.25),
            PrimaryWeapon::NailGatling => (reach * 0.8, 0.12),
            PrimaryWeapon::SawLauncher => (110.0, 0.08),
            _ => (reach.min(200.0), 0.05),
        };
        let ready = distance < reach && off < cone;
        input.fire_primary = if gun.charges() {
            // Hold until it is full, let go when it points at something.
            let wanted = if gun == PrimaryWeapon::SawLauncher {
                aim::charge_for(distance).max(0.01)
            } else {
                1.0
            };
            let full = me.primary.charge >= wanted;
            !self.cooling && !(full && ready)
        } else {
            ready && !self.cooling
        };
    }

    fn use_item(&mut self, me: &Seen, foe: &Seen, center: Vec3, input: &mut DriveInput) {
        let distance = me.position.distance(center);
        let bearing = me.bearing(center).abs();
        let behind = bearing > 2.3;
        input.fire_secondary = match self.loadout.secondary {
            SecondaryWeapon::HomingMissiles => me.item.lock_progress >= 1.0,
            SecondaryWeapon::CapMines => behind && distance < 60.0,
            SecondaryWeapon::GlueDispenser | SecondaryWeapon::OilDispenser => {
                behind && distance < 40.0
            }
            SecondaryWeapon::EmpShock => distance < 24.0 && foe.status.emp_guard <= 0.0,
            SecondaryWeapon::RamPlow => distance < 14.0 && bearing < 0.35,
            SecondaryWeapon::SentryTrailer => distance < 90.0,
        };
    }

    fn steer(
        &mut self,
        me: &Seen,
        foe: &Seen,
        center: Vec3,
        velocity: Vec3,
        time: f32,
        input: &mut DriveInput,
    ) {
        if time > self.turn_at {
            self.side = -self.side;
            self.turn_at = time + self.rng.range(2.5, 7.0);
        }
        // Somebody whose rack is locked on: time to boost out of the way.
        let chased = foe.item.lock_progress >= 1.0;
        let distance = me.position.distance(center);
        let mut want = aim::best_distance(self.loadout.primary);
        let rams = |class| matches!(class, VehicleClass::BigRig | VehicleClass::Crawler);
        // Ramming something heavier only hurts the one who rams.
        let class = match me.shell.class() {
            class if rams(class) && me.mass < foe.mass * 1.1 => VehicleClass::Muscle,
            class => class,
        };
        match class {
            VehicleClass::Buggy | VehicleClass::Muscle => {
                if rams(foe.shell.class()) && foe.mass > me.mass * 1.3 {
                    // Stay out of the way of the bumper.
                    want = want.max(62.0);
                }
                let goal = self.around(me, center, want);
                drive_to(me, goal, input);
                input.boost = chased || distance > want + 60.0;
            }
            VehicleClass::BigRig | VehicleClass::Crawler => {
                self.ram_runs(me, center, velocity, input);
            }
            VehicleClass::Tank => {
                let bearing = me.bearing(center);
                input.steer = (bearing * 2.0).clamp(-1.0, 1.0);
                let light = me.mass / foe.mass >= 2.5;
                if light && distance < 45.0 {
                    // Close enough to run it over.
                    input.throttle = bearing.cos().max(0.0);
                    input.boost = bearing.abs() < 0.25;
                } else if distance > want + 20.0 {
                    input.throttle = bearing.cos().max(0.0);
                } else if distance < want - 30.0 {
                    input.throttle = -0.6;
                }
            }
            VehicleClass::Loader => {
                let bearing = me.bearing(center);
                input.steer = (bearing * 2.0).clamp(-1.0, 1.0);
                input.throttle = ((distance - want) / 20.0).clamp(-1.0, 1.0);
                input.strafe = self.side;
                input.boost = chased;
            }
        }
        self.mind_the_walls(me, input);
    }

    /// A point further along a circle around the enemy.
    fn around(&self, me: &Seen, center: Vec3, radius: f32) -> Vec3 {
        let out = (me.position - center).with_y(0.0).normalize_or(Vec3::X);
        center + Quat::from_rotation_y(0.7 * self.side) * out * radius
    }

    fn ram_runs(&mut self, me: &Seen, center: Vec3, velocity: Vec3, input: &mut DriveInput) {
        let distance = me.position.distance(center);
        let speed = me.velocity.length().max(20.0);
        let point = center + velocity * (distance / speed).min(1.2);
        let bearing = me.bearing(point);
        if self.leaving {
            self.leaving = distance < 75.0;
        } else {
            self.leaving = distance < 40.0 && bearing.abs() > 1.4;
        }
        if self.leaving {
            let away = (me.position - center)
                .with_y(0.0)
                .normalize_or(me.forward());
            drive_to(me, me.position + away * 60.0, input);
        } else {
            drive_to(me, point, input);
            input.boost = bearing.abs() < 0.2 && distance < 100.0;
        }
    }

    fn mind_the_walls(&self, me: &Seen, input: &mut DriveInput) {
        let ahead = me.position + me.velocity * 0.8;
        let outside = ahead.x.abs().max(ahead.z.abs()) > ROOM - 25.0;
        if !outside {
            return;
        }
        let back = -me.position.with_y(0.0) * 0.5;
        if matches!(me.shell.class(), VehicleClass::Loader | VehicleClass::Tank) {
            let local = me.rotation.inverse() * (back - me.position).normalize_or(Vec3::NEG_Z);
            input.throttle = -local.z;
            input.strafe = local.x;
        } else {
            drive_to(me, back, input);
            input.boost = false;
        }
    }
}

/// Points the nose at a goal and drives there, slower in tight turns.
fn drive_to(me: &Seen, goal: Vec3, input: &mut DriveInput) {
    let bearing = me.bearing(goal);
    input.steer = (bearing * 1.8).clamp(-1.0, 1.0);
    input.throttle = if bearing.abs() > PI * 0.4 { 0.65 } else { 1.0 };
    input.handbrake = bearing.abs() > 1.7 && me.velocity.length() > 45.0;
}
