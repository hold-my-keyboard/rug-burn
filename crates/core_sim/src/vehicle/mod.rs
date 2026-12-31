//! Vehicles as the simulation sees them: one rigid body, a handful of small state components, and
//! no meshes. What a vehicle looks like lives in the client.

mod absorb;
mod assist;
mod car;
mod controller;
mod engine;
mod footing;
mod handling;
mod hull;
mod jets;
mod recover;
mod solve;
mod suspension;
mod tools;
mod trample;
mod turret;
mod tyre;

pub(crate) use absorb::Tripped;
pub use assist::{pivot_rate, turn_rate};
pub use handling::{Air, Axle, Drift, Gearbox, Handling};
pub use hull::{hull_collider, hull_shapes};
pub use jets::Leap;
pub use tools::{Cargo, Tool};
pub use tyre::TyreShape;

use crate::combat::{Health, Parts, PrimaryState, SecondaryState, Status};
use crate::layers::vehicle_layers;
use crate::loadout::Loadout;
use crate::schedule::{SimPostSet, SimSet, is_authority};
use crate::shells::{MAX_WHEELS, Shell, ShellSpec};
use crate::stats::VehicleStats;
use crate::surface::GroundSurface;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The most combatants in one match.
pub const MAX_SLOTS: usize = 12;

/// Identifies a combatant (human or bot) for the whole match. Survives respawns and is the same
/// number on the server and on every client, unlike an `Entity`.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize,
)]
pub struct SlotId(pub u8);

/// A vehicle in the arena.
#[derive(
    Component, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, Serialize, Deserialize,
)]
#[reflect(Component)]
#[require(
    DriveInput,
    VehicleState,
    Wheels,
    Turret,
    Parts,
    Status,
    PrimaryState,
    SecondaryState
)]
pub struct Vehicle {
    pub slot: SlotId,
    pub shell: Shell,
}

impl Vehicle {
    pub fn spec(&self) -> &'static ShellSpec {
        self.shell.spec()
    }
}

/// This app runs the physics of this vehicle. On the server and offline that is every vehicle; on a
/// network client only the player's own.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct Simulated;

/// The vehicle the person at this computer drives.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct LocalVehicle;

/// What the driver wants this tick. Written by the player, the network or a bot, read by the
/// controller and the weapons. This is the only way anything steers a vehicle.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct DriveInput {
    /// 1 = full throttle, -1 = brake, then reverse.
    pub throttle: f32,
    /// -1 = left, 1 = right.
    pub steer: f32,
    /// -1 = left, 1 = right. Roller-wheel and hover shells drive sideways. On tyres it is a powerslide to
    /// that side, while the car is moving and on the gas.
    pub strafe: f32,
    pub handbrake: bool,
    pub boost: bool,
    /// Jump jets, see [`jets`]: higher while held, and once more in the air.
    pub jump: bool,
    /// Nose of a flying car: -1 = down, 1 = up. The brake lifts it as well.
    pub pitch: f32,
    /// The driver steers a flying car by looking: its nose goes where `heading_yaw` and `heading_pitch`
    /// point, and the handbrake lets go of it, so that only the gun follows the eye. Bots fly without.
    pub guide: bool,
    /// Direction for the nose in world space, like the aim.
    pub heading_yaw: f32,
    pub heading_pitch: f32,
    pub fire_primary: bool,
    pub fire_secondary: bool,
    /// Class action: lift and grab (loaders), drop trailer (rigs).
    pub action: bool,
    /// Ask to be put back on the wheels.
    pub flip: bool,
    /// World-space direction the driver looks along, in radians. Yaw 0 faces `-Z`, positive turns
    /// left (the rotation around `+Y`).
    pub aim_yaw: f32,
    /// Positive looks up.
    pub aim_pitch: f32,
}

impl DriveInput {
    /// Unit vector of the aim.
    pub fn aim(&self) -> Vec3 {
        Quat::from_euler(EulerRot::YXZ, self.aim_yaw, self.aim_pitch, 0.0) * Vec3::NEG_Z
    }

    /// Unit vector of where the nose of a flying car should point.
    pub fn heading(&self) -> Vec3 {
        Quat::from_euler(EulerRot::YXZ, self.heading_yaw, self.heading_pitch, 0.0) * Vec3::NEG_Z
    }

    /// Points the aim along a world-space direction.
    pub fn look_along(&mut self, direction: Vec3) {
        let d = direction.normalize_or(Vec3::NEG_Z);
        self.aim_yaw = (-d.x).atan2(-d.z);
        self.aim_pitch = d.y.clamp(-1.0, 1.0).asin();
    }
}

/// Everything about a moving vehicle that is not already in its rigid body. Predicted and rolled
/// back by netcode, so nothing may be kept in `Local`s or resources instead.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct VehicleState {
    /// Smoothed steering, -1..1.
    pub steer: f32,
    /// Motor speed, 0..1. Drives engine sound and the gauge.
    pub rpm: f32,
    pub gear: u8,
    /// Boost tank, 0..1.
    pub boost: f32,
    pub boosting: bool,
    /// 0 = cold, 1 = overheated.
    pub heat: f32,
    /// Weapons and boost are locked until the heat has dropped.
    pub overheated: bool,
    /// Wheels touching something.
    pub grounded: u8,
    /// Seconds since a wheel last touched the ground.
    pub air_time: f32,
    /// Sideways slip in radians: the angle between where it points and where it goes.
    pub drift: f32,
    /// Seconds spent on the roof or side.
    pub stuck_time: f32,
    /// Forklift height or grapple reach, 0..1. Loaders only.
    pub lift: f32,
    /// How hard the motor works, 0..1: throttle against what the tyres and the slope allow. Sound
    /// raises the engine note with it.
    pub load: f32,
    /// How much the tyres slide, 0..1, load-weighted over all wheels. Squeal and skid marks follow it.
    pub skid: f32,
    /// Speed along the nose in units/s, negative when reversing.
    pub speed: f32,
    /// Seconds of gear change left, 0 when not shifting. The motor note dips and the push pauses.
    pub shift: f32,
    /// A loader holds something on its fork or claw.
    pub carrying: bool,
    /// Throttle as it arrives at the wheels, -1..1. Follows the pedal as fast as the power core can.
    pub drive: f32,
    /// Smoothed sideways command of roller wheels and hover shells, -1..1.
    pub strafe: f32,
    /// Seconds until the next jump from the ground. Goes up at every jump, also at the one in the air.
    pub hop: f32,
    /// Between a jump and the landing.
    pub leap: Leap,
    /// Seconds left of a flip back onto the wheels, including the rest after it. 0 = none.
    pub flip: f32,
    /// Seconds for which the tyres still skate after rolling over marbles or pencils.
    pub skate: f32,
    /// What the fork or the claw is doing. Loaders only.
    pub tool: Tool,
}

impl Default for VehicleState {
    fn default() -> Self {
        Self {
            steer: 0.0,
            rpm: 0.0,
            gear: 1,
            boost: 1.0,
            boosting: false,
            heat: 0.0,
            overheated: false,
            grounded: 0,
            air_time: 0.0,
            drift: 0.0,
            stuck_time: 0.0,
            lift: 0.0,
            load: 0.0,
            skid: 0.0,
            speed: 0.0,
            shift: 0.0,
            carrying: false,
            drive: 0.0,
            strafe: 0.0,
            hop: 0.0,
            leap: Leap::default(),
            flip: 0.0,
            skate: 0.0,
            tool: Tool::default(),
        }
    }
}

/// One wheel this tick. Used for forces, and by the client for animation, skid marks and sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
pub struct WheelState {
    /// Suspension position in units, 0 at rest: positive is pushed up, negative hangs down, at most by
    /// [`WheelSpec::droop`](crate::shells::WheelSpec::droop).
    pub compression: f32,
    /// Rolling angle in radians.
    pub spin: f32,
    /// Rolling speed in radians/s.
    pub spin_speed: f32,
    /// Steering angle in radians.
    pub steer: f32,
    pub contact: bool,
    pub surface: GroundSurface,
    /// How much the tyre slides over the ground, 0 = rolls cleanly, 1 = full slide.
    pub slip: f32,
    /// Share of the wheel's static weight it carries now: 1 standing still, 0 in the air.
    pub load: f32,
    /// How far the rubber is dragged from where it gripped, along and across the wheel: 1 is the
    /// best push, more slides. Physics only; look at `slip` for effects.
    pub bite: Vec2,
    pub point: Vec3,
    pub normal: Vec3,
}

/// All wheels, in the order of [`ShellSpec::wheels`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Wheels {
    pub each: [WheelState; MAX_WHEELS],
}

/// Where the main weapon points, relative to the vehicle body, in radians.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Turret {
    /// Positive turns left.
    pub yaw: f32,
    /// Positive looks up.
    pub pitch: f32,
}

impl Turret {
    pub fn local_rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
}

/// Everything a vehicle needs. Add [`Simulated`] when this app runs its physics.
pub fn vehicle_bundle(
    slot: SlotId,
    loadout: Loadout,
    position: Vec3,
    rotation: Quat,
) -> impl Bundle {
    let shell = loadout.shell;
    let spec = shell.spec();
    let stats = VehicleStats::from_loadout(&loadout);
    (
        Name::new(format!("{} #{}", spec.name, slot.0)),
        Vehicle { slot, shell },
        SecondaryState::loaded(loadout.secondary),
        loadout,
        Health::full(stats.hit_points),
        stats,
        Transform::from_translation(position).with_rotation(rotation),
        (hull::body(spec, stats.mass), vehicle_layers()),
        children![hull::crash_box(spec)],
    )
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<Vehicle>()
        .register_type::<DriveInput>()
        .register_type::<VehicleState>()
        .register_type::<Leap>()
        .register_type::<Wheels>()
        .register_type::<Turret>()
        .register_type::<Simulated>()
        .register_type::<LocalVehicle>()
        .add_systems(
            FixedUpdate,
            (
                recover::tick_boost_and_heat.in_set(SimSet::Status),
                (
                    trample::set_crash_boxes,
                    jets::jump,
                    recover::self_right,
                    tools::work_tools,
                    controller::drive,
                    turret::turn_turrets,
                )
                    .chain()
                    .in_set(SimSet::Control),
            ),
        )
        .add_plugins(absorb::plugin)
        .init_resource::<tools::Held>()
        .init_resource::<trample::Underfoot>()
        .add_systems(
            FixedPostUpdate,
            (trample::sit_on, trample::press_down)
                .chain()
                .in_set(SimPostSet::Impacts)
                .run_if(is_authority),
        );
}
