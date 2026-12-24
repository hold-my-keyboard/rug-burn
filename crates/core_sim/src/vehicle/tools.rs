//! The tools of the loaders, worked with the class action.
//!
//! * **Forkful** scoops up what stands in front of its fork (a block, a marble, a light car) and
//!   throws it with the next press.
//! * **Skiff** shoots a claw where the driver looks and reels in for as long as the button is held:
//!   it drags light things along, and swings itself around heavy ones and the furniture.
//!
//! Clients work the tool of their own car too, so that it answers at once. If the server saw it
//! differently, the cargo is not where it should be and is let go.

use super::{DriveInput, Simulated, SlotId, Vehicle, VehicleState};
use crate::arena::PropId;
use crate::combat::{DamageSource, DealDamage, Flung, Status, mark_flung};
use crate::fx::{FxCue, ToolAct};
use crate::layers::Layer;
use crate::schedule::SimRole;
use crate::shells::Shell;
use crate::space::Space;
use crate::stats::VehicleStats;
use crate::units::{GRAVITY, TICK};
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// What a loader has on its fork or at the end of its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
pub enum Cargo {
    #[default]
    Nothing,
    Prop(PropId),
    Car(SlotId),
    /// The claw holds on to something that does not move.
    Room,
}

/// A loader's tool. See also [`VehicleState::lift`] and [`VehicleState::carrying`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
pub struct Tool {
    pub cargo: Cargo,
    /// Where the claw is, or the cargo on the fork, in the world. Only while `cargo` is something.
    pub hook: Vec3,
    /// Way out of the wall the claw bit into, zero for anything but a wall.
    pub face: Vec3,
    /// Length of the claw's line in units.
    pub line: f32,
    /// Seconds since the tool was started; below zero, seconds until it works again.
    pub time: f32,
    /// The button was down in the last tick.
    pub pressed: bool,
}

/// How a car hangs on somebody's tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Fork,
    Line,
}

/// The cars that somebody holds in this tick, found anew before the cars drive. Their tyres have little
/// to say, and nothing presses them to the ground.
#[derive(Resource, Default)]
pub struct Held(EntityHashMap<Hold>);

impl Held {
    pub fn of(&self, car: Entity) -> Option<Hold> {
        self.0.get(&car).copied()
    }
}

/// The heaviest thing a loader can lift or drag to itself, as a share of its own weight.
const LIFTS: f32 = 0.95;

/// Fork: seconds up and down, height of the tines at the bottom and how far they rise, and where the
/// mast stands.
const FORK_UP: f32 = 0.20;
const FORK_DOWN: f32 = 0.45;
const FORK_LOW: f32 = 0.30;
const FORK_TRAVEL: f32 = 1.5;
const MAST: f32 = -2.2;
/// The space in front of the mast that a scoop sweeps: centre and half size.
const SCOOP: [Vec3; 2] = [Vec3::new(0.0, 1.0, -4.5), Vec3::new(1.7, 1.2, 2.2)];
/// Seconds of the swing in which it can catch something, and until the next try.
const SCOOP_TIME: f32 = 0.28;
const SCOOP_REST: f32 = 0.35;
/// A car wriggles free after this many seconds, and three times as fast with its boost.
const CARRY_CAR: f32 = 2.6;
/// How hard the cargo is held in place: 1/s, and the most it is pulled, units/s².
const HOLD: f32 = 16.0;
const HOLD_PULL: f32 = 640.0;
/// Cargo this far off its place has slipped off: on the server, and on a client, where other people's
/// cars are drawn where they were a moment ago.
const SLIPPED: [f32; 2] = [5.0, 20.0];
/// Share of the cargo's weight and pull that the loader feels.
const BURDEN: f32 = 0.6;
/// Throwing: speed of something weightless, angle above the fork, rest, and what it costs a car.
const THROW: f32 = 68.0;
const THROW_ANGLE: f32 = 0.46;
const THROW_REST: f32 = 0.6;
const THROW_DAMAGE: f32 = 6.0;

/// Claw: where the line leaves the boom, how far it reaches, and how much it may miss by.
const BOOM: Vec3 = Vec3::new(0.0, 1.4, -4.4);
const REACH: f32 = 62.0;
const SIGHT: f32 = 75.0;
const CLAW: f32 = 0.9;
/// The line shortens by this much per second, down to this length.
const REEL: f32 = 32.0;
const SHORT: f32 = 4.0;
/// How hard it pulls, units/s² of the loader, and the closing speed it aims for at most.
const PULL: f32 = 270.0;
const PULL_SPEED: f32 = 52.0;
/// Seconds until the claw lets go of a car and of anything else, and until it can be shot again.
const CLAW_CAR: f32 = 2.4;
const CLAW_REST_OF_IT: f32 = 5.0;
const CLAW_REST: f32 = 0.7;
const CLAW_MISS: f32 = 0.45;
/// Close to where the claw bit into the furniture it lets go with a jump that carries the loader this
/// far above that point, and this fast towards it.
const VAULT: f32 = 3.5;
const VAULT_SPEED: f32 = 13.0;
const VAULT_DISTANCE: f32 = 6.5;
/// On the way up it is kept this far in front of the wall, or it would end up below the shelf.
const WALL_GAP: f32 = 5.2;
/// The claw's bite.
const CLAW_DAMAGE: f32 = 3.0;

type Loader<'a> = (
    (Entity, &'a Vehicle, &'a VehicleStats, &'a DriveInput),
    &'a Status,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a AngularVelocity,
    &'a mut VehicleState,
);

type Thing<'a> = (
    Entity,
    Option<&'a PropId>,
    Option<(&'a Vehicle, &'a DriveInput, &'a VehicleStats)>,
    &'a RigidBody,
    &'a Collider,
    &'a ComputedMass,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
);

/// A push that the tools worked out.
#[derive(Clone, Copy, Debug)]
pub struct Tug {
    body: Entity,
    impulse: Vec3,
    /// Where it acts; the middle when empty.
    at: Option<Vec3>,
    spin: Option<Vec3>,
}

impl Tug {
    fn on(body: Entity, impulse: Vec3) -> Self {
        Self {
            body,
            impulse,
            at: None,
            spin: None,
        }
    }
}

/// Something that can be grabbed.
#[derive(Clone, Copy, Debug)]
struct Grabbed {
    entity: Entity,
    cargo: Cargo,
    mass: f32,
    at: Vec3,
    turn: Quat,
    velocity: Vec3,
    /// Struggles with its boost.
    struggles: bool,
    /// Middle of its collider, from its origin.
    middle: Vec3,
}

/// The nearest way to square something up with the fork: turned by whole quarters. Cars stay upright.
fn squared_up(turn: Quat, upright: bool) -> Quat {
    let main = |v: Vec3| {
        let a = v.abs();
        if a.x >= a.y && a.x >= a.z {
            Vec3::X * v.x.signum()
        } else if a.y >= a.z {
            Vec3::Y * v.y.signum()
        } else {
            Vec3::Z * v.z.signum()
        }
    };
    let turn = Mat3::from_quat(turn);
    let y = if upright { Vec3::Y } else { main(turn.y_axis) };
    let x = main(turn.x_axis.reject_from(y));
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// Everything the tools do in one tick, for one loader.
struct Hands<'a> {
    entity: Entity,
    slot: SlotId,
    stats: &'a VehicleStats,
    at: Vec3,
    turn: Quat,
    velocity: Vec3,
    spin: Vec3,
    middle: Vec3,
}

impl Hands<'_> {
    /// Holds the cargo on the tines. Returns how far it is off its place.
    fn carry(&self, cargo: &Grabbed, shape: &Collider, lift: f32, tugs: &mut Vec<Tug>) -> f32 {
        let upright = matches!(cargo.cargo, Cargo::Car(_));
        let rest = squared_up(self.turn.inverse() * cargo.turn, upright);
        let size = shape.aabb(Vec3::ZERO, rest, 0.0);
        let seat = Vec3::new(
            -(size.min.x + size.max.x) / 2.0,
            FORK_LOW + lift * FORK_TRAVEL - size.min.y,
            MAST - size.max.z,
        );
        let place = self.at + self.turn * seat;
        let off = place - cargo.at;
        // The nodding of the loader is left out: the cargo would answer it, and both would shake.
        let up = self.turn * Vec3::Y;
        let turning = up * self.spin.dot(up);
        let wish = self.velocity
            + turning.cross(place - self.middle)
            + (off * HOLD).clamp_length_max(60.0);
        let change = (wish - cargo.velocity).clamp_length_max(HOLD_PULL * TICK);
        let impulse = (change + Vec3::Y * GRAVITY * TICK) * cargo.mass;
        let twist = self.turn * rest * cargo.turn.inverse();
        let twist = if twist.w < 0.0 { -twist } else { twist };
        tugs.push(Tug {
            spin: Some(turning + twist.to_scaled_axis() * 10.0),
            ..Tug::on(cargo.entity, impulse)
        });
        // The weight sits over the front axle, where it cannot tip the loader over.
        tugs.push(Tug {
            at: Some(self.at + self.turn * Vec3::new(0.0, 0.8, -1.2)),
            ..Tug::on(self.entity, -impulse * BURDEN)
        });
        off.length()
    }

    /// Speed that a throw adds to something of this weight.
    fn throw(&self, mass: f32) -> Vec3 {
        let speed = THROW * self.stats.mass / (self.stats.mass + mass);
        let (up, ahead) = THROW_ANGLE.sin_cos();
        self.turn * Vec3::new(0.0, up, -ahead) * speed
    }

    /// Change of speed that carries the loader above an edge right in front of it.
    fn vault(&self, tool: &Tool) -> Vec3 {
        let up = (2.0 * GRAVITY * (tool.hook.y - self.at.y + VAULT)).sqrt();
        Vec3::Y * (up - self.velocity.y)
    }

    /// Change of speed over the edge, once the belly is above it.
    fn come_over(&self, tool: &Tool) -> Vec3 {
        let gap = (self.at - tool.hook).dot(tool.face);
        let missing = VAULT_SPEED + self.velocity.dot(tool.face);
        let above = self.at.y > tool.hook.y - 0.2;
        if above && gap > -4.0 && missing > 0.0 {
            -tool.face * missing.min(PULL * TICK)
        } else {
            Vec3::ZERO
        }
    }

    /// Change of speed that keeps the loader in front of the wall it is climbing.
    fn keep_off(&self, tool: &Tool) -> Vec3 {
        let gap = (self.at - tool.hook).dot(tool.face);
        let wanted = ((WALL_GAP - gap) * 8.0).min(40.0);
        let missing = wanted - self.velocity.dot(tool.face);
        let climbs = tool.face != Vec3::ZERO && self.at.y < tool.hook.y;
        if climbs && gap < WALL_GAP * 1.6 && missing > 0.0 {
            tool.face * missing.min(PULL * TICK * 1.5)
        } else {
            Vec3::ZERO
        }
    }

    /// Pulls on the line. `other` is what it is tied to, if that can move.
    fn reel(&self, hook: Vec3, line: f32, other: Option<&Grabbed>, tugs: &mut Vec<Tug>) {
        let tip = self.at + self.turn * BOOM;
        let way = hook - tip;
        let distance = way.length();
        let over = distance - line;
        if over <= 0.0 || distance < 0.1 {
            return;
        }
        let along = way / distance;
        let theirs = other.map_or(Vec3::ZERO, |o| o.velocity);
        let apart = (theirs - self.velocity).dot(along);
        let missing = apart + (over * 10.0).min(PULL_SPEED);
        if missing <= 0.0 {
            return;
        }
        let mine = self.stats.mass;
        let mass = other.map_or(mine, |o| mine * o.mass / (mine + o.mass));
        let impulse = along * (missing * mass).min(PULL * mine * TICK);
        tugs.push(Tug::on(self.entity, impulse));
        if let Some(other) = other {
            tugs.push(Tug::on(other.entity, -impulse));
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "a system")]
pub fn work_tools(
    mut commands: Commands,
    role: Res<SimRole>,
    space: Space,
    crash_boxes: Query<&ColliderOf>,
    simulated: Query<(), With<Simulated>>,
    mut bodies: ParamSet<(
        (
            Query<Loader, With<Simulated>>,
            Query<Thing, Or<(With<PropId>, With<Vehicle>)>>,
        ),
        Query<Forces>,
    )>,
    mut flung: Query<&mut Flung>,
    mut damage: MessageWriter<DealDamage>,
    mut fx: MessageWriter<FxCue>,
    mut on_hold: ResMut<Held>,
    mut tugs: Local<Vec<Tug>>,
) {
    let authority = *role == SimRole::Authority;
    on_hold.0.clear();
    let (mut loaders, things) = bodies.p0();
    for ((entity, vehicle, stats, input), status, at, turn, velocity, spin, mut state) in
        &mut loaders
    {
        let fork = match vehicle.shell {
            Shell::Forkful => true,
            Shell::Skiff => false,
            _ => continue,
        };
        let me = Hands {
            entity,
            slot: vehicle.slot,
            stats,
            at: at.0,
            turn: turn.0,
            velocity: velocity.0,
            spin: spin.0,
            middle: at.0 + turn.0 * vehicle.spec().center_of_mass,
        };
        let grabbed = |t: Thing| -> Option<Grabbed> {
            let (thing, prop, car, body, shape, mass, at, turn, velocity) = t;
            let cargo = match (prop, car) {
                (Some(id), _) => Cargo::Prop(*id),
                (None, Some((vehicle, ..))) => Cargo::Car(vehicle.slot),
                _ => return None,
            };
            // On a client other people's cars are kinematic. They can be grabbed all the same.
            let loose = body.is_dynamic() || (car.is_some() && !authority);
            if thing == entity || !loose {
                return None;
            }
            let size = shape.aabb(Vec3::ZERO, turn.0, 0.0);
            Some(Grabbed {
                entity: thing,
                cargo,
                mass: car.map_or(mass.value(), |(_, _, stats)| stats.mass),
                at: at.0,
                turn: turn.0,
                velocity: velocity.0,
                struggles: car.is_some_and(|(_, input, _)| input.boost),
                middle: (size.min + size.max) / 2.0,
            })
        };
        let look_up = |part: Entity| {
            let body = crash_boxes.get(part).map_or(part, |of| of.body);
            things.get(body).ok().and_then(grabbed)
        };
        let held = match state.tool.cargo {
            Cargo::Nothing | Cargo::Room => None,
            wanted => things
                .iter()
                .find(|(_, prop, car, ..)| match wanted {
                    Cargo::Prop(id) => *prop == Some(&id),
                    Cargo::Car(slot) => car.is_some_and(|(v, _, _)| v.slot == slot),
                    Cargo::Nothing | Cargo::Room => false,
                })
                .and_then(grabbed),
        };

        let works = status.emp <= 0.0;
        let down = input.action && works;
        let press = down && !state.tool.pressed;
        let mut tool = state.tool;
        tool.pressed = down;
        let mut say = |act: ToolAct, point: Vec3| {
            if authority {
                fx.write(FxCue::Tool {
                    slot: me.slot,
                    act,
                    point,
                });
            }
        };
        let mut hurt = |target: &Grabbed, amount: f32, point: Vec3| {
            if authority && matches!(target.cargo, Cargo::Car(_)) {
                damage.write(DealDamage {
                    target: target.entity,
                    from: Some(me.slot),
                    source: DamageSource::Ram,
                    amount,
                    point,
                    direction: me.turn * Vec3::NEG_Z,
                });
            }
        };
        let let_go = |tool: &mut Tool, rest: f32| {
            tool.cargo = Cargo::Nothing;
            tool.time = -rest;
        };
        if tool.time < 0.0 {
            tool.time = (tool.time + TICK).min(0.0);
        } else if tool.time > 0.0 {
            tool.time += TICK;
        }

        if fork {
            if tool.cargo == Cargo::Nothing {
                if press && tool.time == 0.0 {
                    tool.time = TICK;
                    say(ToolAct::Swing, me.at);
                }
                if tool.time > SCOOP_TIME {
                    tool.time = -SCOOP_REST;
                }
                if tool.time > 0.0 {
                    let [middle, half] = SCOOP;
                    let zone = Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0);
                    let filter = SpatialQueryFilter::from_mask([Layer::Prop, Layer::CrashBox]);
                    let place = me.at + me.turn * middle;
                    let caught = space
                        .shape_intersections(&zone, place, me.turn, &filter)
                        .into_iter()
                        .filter_map(look_up)
                        .filter(|t| t.mass <= LIFTS * stats.mass)
                        .min_by(|a, b| {
                            let far = |t: &Grabbed| (t.at + t.middle).distance_squared(place);
                            far(a).total_cmp(&far(b))
                        });
                    if let Some(caught) = caught {
                        tool.cargo = caught.cargo;
                        tool.time = TICK;
                        tool.hook = caught.at + caught.middle;
                        say(ToolAct::Grab, tool.hook);
                        hurt(&caught, THROW_DAMAGE * 0.5, tool.hook);
                    }
                }
            } else if let Some(cargo) = held
                && let Ok((_, _, _, _, shape, ..)) = things.get(cargo.entity)
            {
                tool.hook = cargo.at + cargo.middle;
                if cargo.struggles {
                    tool.time += TICK * 2.0;
                }
                let off = me.carry(&cargo, shape, state.lift, &mut tugs);
                if press {
                    let change = me.throw(cargo.mass);
                    tugs.push(Tug {
                        spin: Some(me.spin - me.turn * Vec3::X * 2.5),
                        ..Tug::on(cargo.entity, change * cargo.mass)
                    });
                    tugs.push(Tug::on(entity, -change * cargo.mass * 0.4));
                    say(ToolAct::Throw, tool.hook);
                    hurt(&cargo, THROW_DAMAGE, tool.hook);
                    if authority && matches!(cargo.cargo, Cargo::Prop(_)) {
                        mark_flung(&mut commands, &mut flung, cargo.entity, me.slot);
                    }
                    let_go(&mut tool, THROW_REST);
                } else if !works
                    || (off > SLIPPED[usize::from(!authority)] && tool.time > 0.4)
                    || (matches!(cargo.cargo, Cargo::Car(_)) && tool.time > CARRY_CAR)
                {
                    say(ToolAct::LetGo, tool.hook);
                    let_go(&mut tool, THROW_REST);
                }
            } else {
                // It broke or was taken away.
                let_go(&mut tool, SCOOP_REST);
            }
            let up = tool.time > 0.0;
            let step = if up {
                TICK / FORK_UP
            } else {
                -TICK / FORK_DOWN
            };
            state.lift = (state.lift + step).clamp(0.0, 1.0);
        } else {
            let tip = me.at + me.turn * BOOM;
            if tool.cargo == Cargo::Nothing {
                if tool.time < 0.0 && tool.face != Vec3::ZERO {
                    tugs.push(Tug::on(entity, me.come_over(&tool) * stats.mass));
                }
                if press && tool.time == 0.0 {
                    let filter =
                        SpatialQueryFilter::from_mask([Layer::World, Layer::Prop, Layer::CrashBox]);
                    let others =
                        |part: Entity| crash_boxes.get(part).map_or(true, |of| of.body != entity);
                    // The claw starts in front of the gun but flies to the point the driver sees.
                    let eye = me.at + me.turn * vehicle.spec().primary_mount;
                    let seen = Dir3::new(input.aim())
                        .ok()
                        .and_then(|aim| {
                            space.cast_ray_predicate(eye, aim, SIGHT, true, &filter, &others)
                        })
                        .map_or(SIGHT, |hit| hit.distance);
                    let nose = me.turn * Vec3::NEG_Z;
                    let way = (eye + input.aim() * seen - tip).normalize_or(nose);
                    let way = if way.dot(nose) > 0.0 { way } else { nose };
                    let hit = Dir3::new(way).ok().and_then(|way| {
                        space.cast_shape_predicate(
                            &Collider::sphere(CLAW),
                            tip,
                            Quat::IDENTITY,
                            way,
                            &ShapeCastConfig::from_max_distance(REACH),
                            &filter,
                            &others,
                        )
                    });
                    if let Some(hit) = hit {
                        let target = look_up(hit.entity);
                        tool.cargo = target.map_or(Cargo::Room, |t| t.cargo);
                        tool.hook = target.map_or(hit.point1, |t| t.at + t.middle);
                        let wall = target.is_none() && hit.normal1.y.abs() < 0.5;
                        tool.face = if wall {
                            hit.normal1.with_y(0.0).normalize_or_zero()
                        } else {
                            Vec3::ZERO
                        };
                        tool.line = tip.distance(tool.hook);
                        tool.time = TICK;
                        say(ToolAct::Grab, tool.hook);
                        if let Some(target) = target {
                            hurt(&target, CLAW_DAMAGE, tool.hook);
                        }
                    } else {
                        tool.time = -CLAW_MISS;
                        say(ToolAct::Swing, tip + way * REACH);
                    }
                }
            } else {
                let room = tool.cargo == Cargo::Room;
                if let Some(cargo) = &held {
                    tool.hook = cargo.at + cargo.middle;
                    if cargo.struggles {
                        tool.time += TICK * 2.0;
                    }
                }
                let distance = tip.distance(tool.hook);
                let limit = if matches!(tool.cargo, Cargo::Car(_)) {
                    CLAW_CAR
                } else {
                    CLAW_REST_OF_IT
                };
                let arrived = room && distance < VAULT_DISTANCE;
                if arrived && tool.hook.y > me.at.y + 1.0 {
                    tugs.push(Tug::on(entity, me.vault(&tool) * stats.mass));
                }
                if !down
                    || arrived
                    || tool.time > limit
                    || distance > REACH * 1.4
                    || (!room && held.is_none())
                {
                    say(ToolAct::LetGo, tool.hook);
                    if !arrived {
                        tool.face = Vec3::ZERO;
                    }
                    if let (Cargo::Prop(_), Some(cargo), true) = (tool.cargo, &held, authority) {
                        mark_flung(&mut commands, &mut flung, cargo.entity, me.slot);
                    }
                    let_go(&mut tool, CLAW_REST);
                } else {
                    tool.line = (tool.line - REEL * TICK).max(SHORT);
                    me.reel(tool.hook, tool.line, held.as_ref(), &mut tugs);
                    if room {
                        tugs.push(Tug::on(entity, me.keep_off(&tool) * stats.mass));
                    }
                }
            }
            let out = tool.time != 0.0 && (tool.cargo != Cargo::Nothing || tool.time < -0.2);
            let step = if out { TICK / 0.12 } else { -TICK / 0.35 };
            state.lift = (state.lift + step).clamp(0.0, 1.0);
        }
        state.carrying = tool.cargo != Cargo::Nothing;
        state.tool = tool;
        if let (Cargo::Car(_), Some(car)) = (tool.cargo, &held) {
            on_hold
                .0
                .insert(car.entity, if fork { Hold::Fork } else { Hold::Line });
        }
    }

    let mut forces = bodies.p1();
    for tug in tugs.drain(..) {
        // A client only moves what it simulates; the rest is on its way from the server.
        if !authority && !simulated.contains(tug.body) {
            continue;
        }
        let Ok(mut body) = forces.get_mut(tug.body) else {
            continue;
        };
        if !tug.impulse.is_finite() {
            continue;
        }
        match tug.at {
            Some(point) => body.apply_linear_impulse_at_point(tug.impulse, point),
            None => body.apply_linear_impulse(tug.impulse),
        }
        if let Some(spin) = tug.spin.filter(|s| s.is_finite()) {
            *body.angular_velocity_mut() = spin;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn cargo_is_turned_by_whole_quarters() {
        let near = |a: Quat, b: Quat| a.angle_between(b) < 1e-3;
        let askew = Quat::from_rotation_y(0.3) * Quat::from_rotation_x(0.2);
        assert!(near(squared_up(askew, false), Quat::IDENTITY));
        let across = Quat::from_rotation_y(FRAC_PI_2 + 0.4);
        assert!(near(
            squared_up(across, true),
            Quat::from_rotation_y(FRAC_PI_2)
        ));
        // A car on its side is put on its wheels, a block may stay as it is.
        let tipped = Quat::from_rotation_z(FRAC_PI_2 - 0.2);
        assert!(near(
            squared_up(tipped, false),
            Quat::from_rotation_z(FRAC_PI_2)
        ));
        assert!((squared_up(tipped, true) * Vec3::Y).y > 0.999);
    }
}
