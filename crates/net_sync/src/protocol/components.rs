//! What a seat, the match and a flying thing look like on the wire, and the list of everything
//! that is replicated.
//!
//! The simulation's own components are never sent. They change every tick, they hold more than
//! anybody else needs, and their owners add fields to them. Instead the server condenses them into
//! the few small components in here and in [`pose`](super::pose) and [`car`](super::car), and every
//! client rebuilds the simulation's components from them. So this folder is the only place that knows
//! both sides, and it alone decides what a car costs.

use super::car::{NetArms, NetCar, NetVitals};
use super::pose::{NetPose, hermite};
use crate::wire::*;
use bevy::ecs::error::Result as BevyResult;
use bevy::prelude::*;
use bevy_replicon::bytes::{Buf, Bytes};
use bevy_replicon::prelude::RuleFns;
use bevy_replicon::shared::replication::registry::ctx::{SerializeCtx, WriteCtx};
use core_sim::prelude::*;
use lightyear::prelude::*;
use serde::{Deserialize, Serialize};

/// Who sits in a seat.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetSeat {
    pub combatant: Combatant,
    /// [`Loadout::encode`].
    pub loadout: Vec<u8>,
}

/// How a seat is doing.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetScore {
    pub score: Score,
    pub respawn: RespawnTimer,
}

impl NetScore {
    /// Whether the clients should hear about it. Counters at once, running clocks a few times a
    /// second.
    pub fn differs(&self, now: &Self) -> bool {
        const SLACK: f32 = 0.25;
        let still = |s: &Score| Score {
            zone_seconds: 0.0,
            gap: 0.0,
            ..*s
        };
        still(&self.score) != still(&now.score)
            || (self.score.zone_seconds - now.score.zone_seconds).abs() > SLACK
            || (self.score.gap - now.score.gap).abs() > SLACK
            || (self.respawn.0 - now.respawn.0).abs() > SLACK
    }
}

/// The state of the match and its rules. One entity carries it.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetMatch {
    pub state: MatchState,
    pub config: MatchConfig,
    /// The tick of the server that this was true at. The clients count on from here.
    pub tick: u32,
    /// [`ArenaClock`] at that tick: where the moving parts of the arena are.
    pub arena_clock: f32,
}

// ---- things that fly and lie around ---------------------------------------------------------

/// A shell, saw, missile, mine or glob: everything about it except where it is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetShot(pub Projectile);

impl NetShot {
    /// Whether the clients should hear about it. They count the age themselves.
    pub fn differs(&self, now: &Projectile) -> bool {
        let still = |p: &Projectile| Projectile {
            age: 0.0,
            // Only whether it burns down matters; the beeps are cues.
            fuse: f32::from(u8::from(p.fuse > 0.0)),
            ..*p
        };
        still(&self.0) != still(now)
    }
}

/// Where a flying thing is and where it is going, or where a trailer stands.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct NetFlight {
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
}

impl NetFlight {
    pub fn encode(&self, p: &mut Put) {
        p.position3(self.position)
            .rotation(self.rotation)
            .scaled3(self.velocity, VELOCITY_STEP);
    }

    pub fn decode(t: &mut Take) -> Result<Self, WireError> {
        Ok(Self {
            position: t.position3()?,
            rotation: t.rotation()?,
            velocity: t.scaled3(VELOCITY_STEP)?,
        })
    }

    pub fn blend(a: Self, b: Self, context: InterpolationSampleContext) -> Self {
        let t = context.t;
        let position = match context.sample_delta_secs {
            // A bounce between the samples: the curve through both speeds would overshoot.
            Some(seconds) if a.velocity.dot(b.velocity) > 0.0 => hermite(
                a.position,
                a.velocity * seconds,
                b.position,
                b.velocity * seconds,
                t,
            ),
            _ => a.position.lerp(b.position, t),
        };
        Self {
            position,
            rotation: a.rotation.slerp(b.rotation, t),
            velocity: a.velocity.lerp(b.velocity, t),
        }
    }
}

/// A puddle. Lies where [`NetPlace`] says.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetPatch(pub GroundPatch);

impl NetPatch {
    /// Whether the clients should hear about it. They let it dry and burn down themselves.
    pub fn differs(&self, now: &GroundPatch) -> bool {
        self.0.surface != now.surface
            || (self.0.radius - now.radius).abs() > 0.05
            || (self.0.time_left - now.time_left).abs() > 0.3
            || (self.0.burning > 0.0) != (now.burning > 0.0)
            || self.0.lit_by != now.lit_by
    }
}

/// A dropped trailer. Stands where [`NetFlight`] says, because cars can push it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetSentry {
    owner: SlotId,
    target: Option<SlotId>,
    yaw: u16,
    pitch: i8,
    time_left: u8,
    disabled: u8,
    health: u16,
    max_health: u16,
}

/// Half a second: enough for the bar that shows how long a sentry lasts.
const SENTRY_CLOCK: f32 = 0.5;

impl NetSentry {
    pub fn of(sentry: &Sentry, health: Health) -> Self {
        // Coarse on purpose: every step is a message, and the picture is eased anyway.
        let steps = |angle: f32| (angle / 0.02).round() * 0.02;
        let points = |v: f32| (v.max(0.0) * 10.0).min(65535.0) as u16;
        Self {
            owner: sentry.owner,
            target: sentry.target,
            yaw: pack_angle(steps(sentry.yaw)),
            pitch: pack_signed_unit(steps(sentry.pitch) / std::f32::consts::FRAC_PI_2),
            time_left: pack_seconds(sentry.time_left, SENTRY_CLOCK),
            disabled: pack_seconds(sentry.disabled, SENTRY_CLOCK),
            health: points(health.current).max(u16::from(health.alive())),
            max_health: points(health.max),
        }
    }

    pub fn sentry(&self) -> Sentry {
        Sentry {
            // Only the server shoots with it.
            power: 1.0,
            owner: self.owner,
            target: self.target,
            yaw: unpack_angle(self.yaw),
            pitch: unpack_signed_unit(self.pitch) * std::f32::consts::FRAC_PI_2,
            time_left: unpack_seconds(self.time_left, SENTRY_CLOCK),
            disabled: unpack_seconds(self.disabled, SENTRY_CLOCK),
            cooldown: 0.0,
        }
    }

    pub fn health(&self) -> Health {
        Health {
            current: f32::from(self.health) / 10.0,
            max: (f32::from(self.max_health) / 10.0).max(1.0),
        }
    }
}

/// The place of something that does not move. Sent once.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetPlace {
    pub position: Vec3,
    pub rotation: Quat,
}

/// Reads with checks and moves the message cursor past what was used.
fn read<T>(bytes: &mut Bytes, f: impl FnOnce(&mut Take) -> Result<T, WireError>) -> BevyResult<T> {
    let mut take = Take(bytes.as_ref());
    let value = f(&mut take)?;
    let used = bytes.len() - take.left();
    bytes.advance(used);
    Ok(value)
}

fn write_pose(_: &mut SerializeCtx, v: &NetPose, out: &mut Vec<u8>) -> BevyResult<()> {
    v.encode(&mut Put(out));
    Ok(())
}

fn read_pose(_: &mut WriteCtx, bytes: &mut Bytes) -> BevyResult<NetPose> {
    read(bytes, NetPose::decode)
}

fn write_flight(_: &mut SerializeCtx, v: &NetFlight, out: &mut Vec<u8>) -> BevyResult<()> {
    v.encode(&mut Put(out));
    Ok(())
}

fn read_flight(_: &mut WriteCtx, bytes: &mut Bytes) -> BevyResult<NetFlight> {
    read(bytes, NetFlight::decode)
}

/// For things that have no in-between: the older sample stays until the newer one is due, so a
/// lost bumper falls off when the picture gets there and not before.
fn hold<C>(a: C, b: C, t: f32) -> C {
    if t < 1.0 { a } else { b }
}

/// Registers everything the server tells the clients about. Server and clients must run the same
/// code in the same order.
pub fn register(app: &mut App) {
    app.component::<NetCar>().replicate_once();
    app.component::<NetPose>()
        .replicate_with(RuleFns::new(write_pose, read_pose))
        .predict()
        .with_rollback_condition(NetPose::is_wrong)
        .interpolate_with(InterpolationFns::interpolate_with_context(NetPose::blend));
    app.component::<NetVitals>()
        .replicate()
        .add_interpolation_with(hold::<NetVitals>);
    app.component::<NetArms>()
        .replicate()
        .add_interpolation_with(hold::<NetArms>);

    app.component::<NetSeat>().replicate();
    app.component::<NetScore>().replicate();
    app.component::<NetMatch>().replicate();

    app.component::<NetShot>()
        .replicate()
        .add_interpolation_with(hold::<NetShot>);
    app.component::<NetFlight>()
        .replicate_with(RuleFns::new(write_flight, read_flight))
        .interpolate_with(InterpolationFns::interpolate_with_context(NetFlight::blend));
    app.component::<NetPlace>().replicate_once();
    app.component::<NetPatch>()
        .replicate()
        .add_interpolation_with(hold::<NetPatch>);
    app.component::<NetSentry>()
        .replicate()
        .add_interpolation_with(hold::<NetSentry>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_that_only_run_are_not_news() {
        let score = NetScore {
            score: Score {
                points: 3,
                zone_seconds: 4.0,
                ..default()
            },
            respawn: RespawnTimer(2.0),
        };
        let mut later = score;
        later.score.zone_seconds += TICK;
        later.respawn.0 -= TICK;
        assert!(!score.differs(&later));
        later.score.wrecks += 1;
        assert!(score.differs(&later));

        let mine = Projectile::new(ProjectileKind::Mine, SlotId(1), 1.0);
        let mut older = Projectile { age: 1.0, ..mine };
        assert!(!NetShot(mine).differs(&older));
        older.armed = true;
        assert!(NetShot(mine).differs(&older));
    }

    #[test]
    fn a_sentry_round_trips() {
        let sentry = Sentry {
            power: 1.0,
            owner: SlotId(3),
            time_left: 12.3,
            yaw: -1.2,
            pitch: 0.3,
            cooldown: 0.5,
            target: Some(SlotId(4)),
            disabled: 0.0,
        };
        let health = Health {
            current: 0.02,
            max: 80.0,
        };
        let net = NetSentry::of(&sentry, health);
        let back = net.sentry();
        assert_eq!((back.owner, back.target), (sentry.owner, sentry.target));
        assert!((back.yaw + 1.2).abs() < 0.02 && (back.pitch - 0.3).abs() < 0.03);
        assert!((back.time_left - 12.3).abs() <= SENTRY_CLOCK);
        assert!(net.health().alive() && net.health().max == 80.0);
    }

    #[test]
    fn a_bouncing_thing_does_not_overshoot() {
        let down = NetFlight {
            position: Vec3::Y,
            velocity: Vec3::NEG_Y * 60.0,
            ..default()
        };
        let up = NetFlight {
            position: Vec3::Y,
            velocity: Vec3::Y * 60.0,
            ..default()
        };
        let context = InterpolationSampleContext::new(0.5, Some(0.066));
        assert_eq!(NetFlight::blend(down, up, context).position, Vec3::Y);
    }
}
