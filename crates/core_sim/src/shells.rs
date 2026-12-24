//! The twelve vehicle shells: two body styles for each of the six classes.
//!
//! This table is the single source of truth for size, mass, wheels and hardpoints. The physics, the
//! Blender models (`tools/blender/contract.json` is generated from it), the garage and the bots all
//! read it, so a number changed here changes everywhere.
//!
//! Axes: `+X` right, `+Y` up, `-Z` forward. The origin is on the ground, under the middle of the
//! vehicle, with the suspension at rest.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The most wheel (or hover pad, or track roller) contact points one vehicle can have.
pub const MAX_WHEELS: usize = 10;

/// The six archetypes. Balance happens between classes; the two shells of a class are close cousins.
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
pub enum VehicleClass {
    /// Light. Flanker and objective runner. Fast, tiny, crushable.
    #[default]
    Buggy,
    /// Medium-light. Drift-happy all-rounder.
    Muscle,
    /// Medium-heavy. Climbs over books and over buggies.
    Crawler,
    /// Heavy. Straight-line ramming juggernaut.
    BigRig,
    /// Super-heavy. Turns on the spot, turret on top, slow.
    Tank,
    /// Specialist. Strafes, lifts, shoves and throws arena objects.
    Loader,
}

impl VehicleClass {
    pub const ALL: [Self; 6] = [
        Self::Buggy,
        Self::Muscle,
        Self::Crawler,
        Self::BigRig,
        Self::Tank,
        Self::Loader,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Buggy => "Micro-Buggy",
            Self::Muscle => "Die-Cast Muscle",
            Self::Crawler => "Monster Crawler",
            Self::BigRig => "Big Rig",
            Self::Tank => "Mini-Tank",
            Self::Loader => "Utility Loader",
        }
    }

    pub fn shells(self) -> [Shell; 2] {
        match self {
            Self::Buggy => [Shell::Dustmite, Shell::Zipline],
            Self::Muscle => [Shell::Brickhouse, Shell::Nightshift],
            Self::Crawler => [Shell::BigGulch, Shell::Ridgeback],
            Self::BigRig => [Shell::Longhaul, Shell::Slabside],
            Self::Tank => [Shell::Thimble, Shell::Bulwark],
            Self::Loader => [Shell::Forkful, Shell::Skiff],
        }
    }
}

/// A body style.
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
pub enum Shell {
    #[default]
    Dustmite,
    Zipline,
    Brickhouse,
    Nightshift,
    BigGulch,
    Ridgeback,
    Longhaul,
    Slabside,
    Thimble,
    Bulwark,
    Forkful,
    Skiff,
}

impl Shell {
    pub const ALL: [Self; 12] = [
        Self::Dustmite,
        Self::Zipline,
        Self::Brickhouse,
        Self::Nightshift,
        Self::BigGulch,
        Self::Ridgeback,
        Self::Longhaul,
        Self::Slabside,
        Self::Thimble,
        Self::Bulwark,
        Self::Forkful,
        Self::Skiff,
    ];

    pub fn spec(self) -> &'static ShellSpec {
        &SHELLS[self as usize]
    }

    /// File stem of the model: `assets/models/vehicles/<slug>.glb`.
    pub fn slug(self) -> &'static str {
        self.spec().slug
    }

    pub fn class(self) -> VehicleClass {
        self.spec().class
    }
}

/// How a shell moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum DriveKind {
    /// Steered wheels.
    Wheeled,
    /// Two tracks driven apart from each other.
    Tracked,
    /// Roller wheels: drives, turns and strafes at the same time.
    Mecanum,
    /// Rides on an air cushion. No grip, strafes, crosses puddles.
    Hover,
}

/// One contact point with the ground.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WheelSpec {
    /// Wheel centre with the suspension at rest.
    pub pos: Vec3,
    pub radius: f32,
    pub width: f32,
    /// Share of the steering angle this wheel follows. Negative steers the other way (rear axle).
    pub steer: f32,
    /// Share of the engine force this wheel puts down. All wheels add up to 1.
    pub drive: f32,
    /// Suspension travel up from rest. Down it is less, see [`WheelSpec::droop`].
    pub travel: f32,
}

/// How far a wheel hangs down in the air, as a share of its travel. The springs carry nothing any more
/// from about there on, and a wheel that hung lower would look torn off.
pub const DROOP: f32 = 0.55;

impl WheelSpec {
    /// How far the wheel sinks below its rest position when nothing is under it.
    pub fn droop(&self) -> f32 {
        self.travel * DROOP
    }
}

/// A box of the collision shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct HullBox {
    pub center: Vec3,
    pub half: Vec3,
    /// Height and length cut off the lower front and rear edges, so the nose slides up ramps.
    pub chin: Vec2,
}

/// Incoming damage is multiplied by the side it lands on.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize)]
pub struct ArmorSpec {
    pub front: f32,
    pub side: f32,
    pub rear: f32,
    pub top: f32,
    pub under: f32,
}

/// Everything fixed about a body style before parts are fitted.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ShellSpec {
    pub shell: Shell,
    pub class: VehicleClass,
    pub slug: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub drive: DriveKind,

    /// Overall width, height and length of the body without weapons. Models must fit this box.
    pub size: Vec3,
    /// Collision shape. Wheels are not part of it.
    pub hull: &'static [HullBox],
    pub wheels: &'static [WheelSpec],

    /// Grams, roughly.
    pub mass: f32,
    pub center_of_mass: Vec3,

    /// units/s
    pub top_speed: f32,
    /// units/s² on hardwood at low speed.
    pub acceleration: f32,
    /// Full steering lock in degrees at low speed. For tracked shells: degrees/s of pivot.
    pub steer_degrees: f32,
    /// Sideways hold of the tyres, 1 = average.
    pub grip: f32,
    /// Suspension bounce frequency in Hz (lower is softer).
    pub spring_hz: f32,

    pub hit_points: f32,
    pub armor: ArmorSpec,

    /// Weight, power and heat this shell can carry. See [`Budget`](crate::loadout::Budget).
    pub budget: [f32; 3],

    /// Base of the main weapon's turret ring.
    pub primary_mount: Vec3,
    /// Weapon models are scaled by this on the shell.
    pub mount_scale: f32,
    /// Ram, spikes and EMP coil go here.
    pub front_mount: Vec3,
    /// Mines, goo sprayers and the trailer hitch go here.
    pub rear_mount: Vec3,
    /// Missile rack.
    pub rack_mount: Vec3,
    /// Turret swing limits in degrees: how far it turns left/right (180 = all round), down and up.
    pub turret_limits: [f32; 3],
    /// Turret speed in degrees/s.
    pub turret_speed: f32,

    pub headlights: [Vec3; 2],
    pub taillights: [Vec3; 2],
    pub exhausts: &'static [Vec3],
}

impl ShellSpec {
    /// How long the car is for its steering: from the front axle to the middle of the axles behind it,
    /// and shorter than that when those steer too.
    pub fn wheelbase(&self) -> f32 {
        let front = self.wheels.iter().map(|w| w.pos.z).fold(f32::MAX, f32::min);
        let behind = self.wheels.iter().filter(|w| w.pos.z > front + 0.5);
        let (at, steer, count) = behind.fold((0.0, 0.0, 0.0f32), |(at, steer, n), w| {
            (at + w.pos.z, steer - w.steer, n + 1.0)
        });
        let count = count.max(1.0);
        ((at / count - front) / (1.0 + steer / count)).max(0.5)
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn hull(center: Vec3, half: Vec3) -> HullBox {
    HullBox {
        center,
        half,
        chin: Vec2::ZERO,
    }
}

/// A hull box whose lower front and rear edges are cut off by this height and length.
const fn hull_with_chin(center: Vec3, half: Vec3, height: f32, length: f32) -> HullBox {
    HullBox {
        center,
        half,
        chin: Vec2::new(height, length),
    }
}

const fn wheel(
    pos: Vec3,
    radius: f32,
    width: f32,
    steer: f32,
    drive: f32,
    travel: f32,
) -> WheelSpec {
    WheelSpec {
        pos,
        radius,
        width,
        steer,
        drive,
        travel,
    }
}

const fn armor(front: f32, side: f32, rear: f32, top: f32, under: f32) -> ArmorSpec {
    ArmorSpec {
        front,
        side,
        rear,
        top,
        under,
    }
}

/// Indexed by `Shell as usize`.
pub static SHELLS: [ShellSpec; 12] = [
    ShellSpec {
        shell: Shell::Dustmite,
        class: VehicleClass::Buggy,
        slug: "dustmite",
        name: "Dustmite",
        blurb: "Tube-frame dune buggy the size of a thumb. In, out, gone.",
        drive: DriveKind::Wheeled,
        size: v(3.0, 2.3, 4.6),
        hull: &[
            hull_with_chin(v(0.0, 0.95, 0.0), v(0.8, 0.35, 2.05), 0.35, 0.6),
            hull(v(0.0, 1.65, 0.25), v(0.7, 0.5, 1.0)),
        ],
        wheels: &[
            wheel(v(-1.22, 0.60, -1.55), 0.60, 0.42, 1.0, 0.15, 0.50),
            wheel(v(1.22, 0.60, -1.55), 0.60, 0.42, 1.0, 0.15, 0.50),
            wheel(v(-1.20, 0.66, 1.45), 0.66, 0.58, 0.0, 0.35, 0.50),
            wheel(v(1.20, 0.66, 1.45), 0.66, 0.58, 0.0, 0.35, 0.50),
        ],
        mass: 24.0,
        center_of_mass: v(0.0, 0.62, 0.15),
        top_speed: 54.0,
        acceleration: 72.0,
        steer_degrees: 38.0,
        grip: 1.08,
        spring_hz: 2.2,
        hit_points: 200.0,
        armor: armor(0.95, 1.05, 1.15, 1.35, 1.2),
        budget: [14.5, 15.0, 10.5],
        primary_mount: v(0.0, 2.12, 0.45),
        mount_scale: 0.72,
        front_mount: v(0.0, 0.85, -2.2),
        rear_mount: v(0.0, 1.0, 2.15),
        rack_mount: v(0.0, 1.69, 1.7),
        turret_limits: [180.0, 12.0, 45.0],
        turret_speed: 300.0,
        headlights: [v(-0.45, 1.12, -1.95), v(0.45, 1.12, -1.95)],
        taillights: [v(-0.5, 1.1, 2.0), v(0.5, 1.1, 2.0)],
        exhausts: &[v(0.68, 1.02, 2.25)],
    },
    ShellSpec {
        shell: Shell::Zipline,
        class: VehicleClass::Buggy,
        slug: "zipline",
        name: "Zipline",
        blurb: "RC stunt car. Exposed shocks, big wing, no fear of ceilings.",
        drive: DriveKind::Wheeled,
        size: v(3.2, 2.1, 5.0),
        hull: &[
            hull_with_chin(v(0.0, 0.95, 0.0), v(0.75, 0.33, 2.2), 0.35, 0.6),
            hull(v(0.0, 1.45, 0.1), v(0.65, 0.4, 1.15)),
            // The wing.
            hull(v(0.0, 1.98, 2.25), v(0.97, 0.14, 0.25)),
        ],
        wheels: &[
            wheel(v(-1.28, 0.64, -1.65), 0.64, 0.50, 1.0, 0.25, 0.60),
            wheel(v(1.28, 0.64, -1.65), 0.64, 0.50, 1.0, 0.25, 0.60),
            wheel(v(-1.28, 0.66, 1.60), 0.66, 0.56, 0.0, 0.25, 0.60),
            wheel(v(1.28, 0.66, 1.60), 0.66, 0.56, 0.0, 0.25, 0.60),
        ],
        mass: 28.0,
        center_of_mass: v(0.0, 0.58, 0.05),
        top_speed: 57.0,
        acceleration: 78.0,
        steer_degrees: 35.0,
        grip: 1.12,
        spring_hz: 1.95,
        hit_points: 182.0,
        armor: armor(0.95, 1.05, 1.1, 1.3, 1.15),
        budget: [13.5, 17.0, 12.0],
        primary_mount: v(0.0, 1.85, 0.15),
        mount_scale: 0.72,
        front_mount: v(0.0, 0.8, -2.4),
        rear_mount: v(0.0, 1.25, 2.3),
        rack_mount: v(0.0, 1.64, 1.45),
        turret_limits: [180.0, 12.0, 45.0],
        turret_speed: 300.0,
        headlights: [v(-0.4, 1.0, -2.2), v(0.4, 1.0, -2.2)],
        taillights: [v(-0.5, 1.0, 2.15), v(0.5, 1.0, 2.15)],
        exhausts: &[v(0.0, 0.8, 2.35)],
    },
    ShellSpec {
        shell: Shell::Brickhouse,
        class: VehicleClass::Muscle,
        slug: "brickhouse",
        name: "Brickhouse",
        blurb: "Die-cast muscle coupe. Long hood, loud paint, louder exhaust.",
        drive: DriveKind::Wheeled,
        size: v(3.1, 2.05, 7.4),
        hull: &[
            hull_with_chin(v(0.0, 0.88, 0.0), v(1.42, 0.45, 3.55), 0.55, 1.0),
            hull(v(0.0, 1.62, 0.55), v(1.05, 0.38, 1.35)),
        ],
        wheels: &[
            wheel(v(-1.26, 0.56, -2.25), 0.56, 0.44, 1.0, 0.0, 0.32),
            wheel(v(1.26, 0.56, -2.25), 0.56, 0.44, 1.0, 0.0, 0.32),
            wheel(v(-1.22, 0.62, 2.10), 0.62, 0.62, 0.0, 0.5, 0.32),
            wheel(v(1.22, 0.62, 2.10), 0.62, 0.62, 0.0, 0.5, 0.32),
        ],
        mass: 52.0,
        center_of_mass: v(0.0, 0.55, -0.10),
        top_speed: 56.0,
        acceleration: 52.0,
        steer_degrees: 33.0,
        grip: 0.92,
        spring_hz: 2.45,
        hit_points: 252.0,
        armor: armor(0.78, 0.92, 1.0, 1.05, 1.0),
        budget: [20.0, 18.0, 12.5],
        primary_mount: v(0.0, 2.0, 0.55),
        mount_scale: 0.95,
        front_mount: v(0.0, 0.75, -3.6),
        rear_mount: v(0.0, 0.85, 3.6),
        rack_mount: v(0.0, 1.61, 2.85),
        turret_limits: [180.0, 10.0, 40.0],
        turret_speed: 230.0,
        headlights: [v(-1.0, 0.95, -3.62), v(1.0, 0.95, -3.62)],
        taillights: [v(-0.95, 1.0, 3.62), v(0.95, 1.0, 3.62)],
        exhausts: &[v(-0.75, 0.42, 3.6), v(0.75, 0.42, 3.6)],
    },
    ShellSpec {
        shell: Shell::Nightshift,
        class: VehicleClass::Muscle,
        slug: "nightshift",
        name: "Nightshift",
        blurb: "Street tuner. Wide kit, tall wing, lives sideways.",
        drive: DriveKind::Wheeled,
        size: v(3.0, 1.95, 7.0),
        hull: &[
            hull_with_chin(v(0.0, 0.84, 0.0), v(1.4, 0.44, 3.35), 0.55, 1.0),
            hull(v(0.0, 1.52, 0.3), v(1.05, 0.36, 1.45)),
        ],
        wheels: &[
            wheel(v(-1.24, 0.55, -2.10), 0.55, 0.46, 1.0, 0.1, 0.28),
            wheel(v(1.24, 0.55, -2.10), 0.55, 0.46, 1.0, 0.1, 0.28),
            wheel(v(-1.24, 0.57, 2.05), 0.57, 0.52, 0.0, 0.4, 0.28),
            wheel(v(1.24, 0.57, 2.05), 0.57, 0.52, 0.0, 0.4, 0.28),
        ],
        mass: 46.0,
        center_of_mass: v(0.0, 0.50, 0.0),
        top_speed: 58.0,
        acceleration: 56.0,
        steer_degrees: 36.0,
        grip: 1.0,
        spring_hz: 2.7,
        hit_points: 272.0,
        armor: armor(0.8, 0.9, 0.98, 1.08, 1.0),
        budget: [17.0, 20.0, 13.5],
        primary_mount: v(0.0, 1.88, 0.3),
        mount_scale: 0.95,
        front_mount: v(0.0, 0.7, -3.4),
        rear_mount: v(0.0, 0.8, 3.4),
        rack_mount: v(0.0, 1.55, 2.25),
        turret_limits: [180.0, 10.0, 40.0],
        turret_speed: 230.0,
        headlights: [v(-1.05, 0.92, -3.3), v(1.05, 0.92, -3.3)],
        taillights: [v(-0.95, 1.05, 3.42), v(0.95, 1.05, 3.42)],
        exhausts: &[v(0.8, 0.4, 3.45)],
    },
    ShellSpec {
        shell: Shell::BigGulch,
        class: VehicleClass::Crawler,
        slug: "big_gulch",
        name: "Big Gulch",
        blurb: "Monster pickup. Parks on top of the competition.",
        drive: DriveKind::Wheeled,
        size: v(4.9, 4.7, 7.4),
        hull: &[
            hull_with_chin(v(0.0, 2.55, 0.0), v(1.5, 0.55, 3.45), 0.5, 0.6),
            hull(v(0.0, 3.65, -0.25), v(1.3, 0.6, 1.25)),
            hull(v(0.0, 3.25, -2.4), v(1.1, 0.25, 0.95)),
            hull_with_chin(v(0.0, 1.75, 0.0), v(0.7, 0.35, 2.4), 0.45, 0.8),
        ],
        wheels: &[
            wheel(v(-1.92, 1.35, -2.35), 1.35, 1.05, 1.0, 0.25, 0.95),
            wheel(v(1.92, 1.35, -2.35), 1.35, 1.05, 1.0, 0.25, 0.95),
            wheel(v(-1.92, 1.35, 2.35), 1.35, 1.05, -0.35, 0.25, 0.95),
            wheel(v(1.92, 1.35, 2.35), 1.35, 1.05, -0.35, 0.25, 0.95),
        ],
        mass: 92.0,
        center_of_mass: v(0.0, 1.35, 0.0),
        top_speed: 45.0,
        acceleration: 52.0,
        steer_degrees: 32.0,
        grip: 1.0,
        spring_hz: 1.45,
        hit_points: 216.0,
        armor: armor(0.85, 0.95, 1.0, 1.1, 0.8),
        budget: [25.0, 18.0, 11.5],
        primary_mount: v(0.0, 4.28, -0.25),
        mount_scale: 1.15,
        front_mount: v(0.0, 2.05, -3.55),
        rear_mount: v(0.0, 2.05, 3.55),
        rack_mount: v(0.0, 3.05, 2.2),
        turret_limits: [180.0, 18.0, 40.0],
        turret_speed: 180.0,
        headlights: [v(-1.05, 2.72, -3.48), v(1.05, 2.72, -3.48)],
        taillights: [v(-1.2, 2.7, 3.48), v(1.2, 2.7, 3.48)],
        exhausts: &[v(-1.15, 3.9, 1.1), v(1.15, 3.9, 1.1)],
    },
    ShellSpec {
        shell: Shell::Ridgeback,
        class: VehicleClass::Crawler,
        slug: "ridgeback",
        name: "Ridgeback",
        blurb: "Rock crawler. Four-wheel steer, axles that bend like elbows.",
        drive: DriveKind::Wheeled,
        size: v(4.5, 4.2, 6.8),
        hull: &[
            hull_with_chin(v(0.0, 2.2, 0.0), v(1.3, 0.5, 3.1), 0.5, 0.6),
            hull(v(0.0, 3.4, 0.25), v(1.2, 0.75, 1.5)),
            hull_with_chin(v(0.0, 1.55, 0.0), v(0.65, 0.3, 2.1), 0.4, 0.8),
        ],
        wheels: &[
            wheel(v(-1.78, 1.20, -2.30), 1.20, 0.92, 1.0, 0.25, 1.05),
            wheel(v(1.78, 1.20, -2.30), 1.20, 0.92, 1.0, 0.25, 1.05),
            wheel(v(-1.78, 1.20, 2.25), 1.20, 0.92, -0.6, 0.25, 1.05),
            wheel(v(1.78, 1.20, 2.25), 1.20, 0.92, -0.6, 0.25, 1.05),
        ],
        mass: 80.0,
        center_of_mass: v(0.0, 1.15, 0.0),
        top_speed: 42.0,
        acceleration: 53.0,
        steer_degrees: 34.0,
        grip: 1.1,
        spring_hz: 1.36,
        hit_points: 246.0,
        armor: armor(0.9, 0.95, 1.0, 1.05, 0.8),
        budget: [22.0, 20.0, 12.0],
        primary_mount: v(0.0, 4.2, 0.25),
        mount_scale: 1.1,
        front_mount: v(0.0, 1.85, -3.3),
        rear_mount: v(0.0, 1.85, 3.3),
        rack_mount: v(0.0, 3.05, 2.42),
        turret_limits: [180.0, 18.0, 45.0],
        turret_speed: 190.0,
        headlights: [v(-0.85, 2.45, -3.12), v(0.85, 2.45, -3.12)],
        taillights: [v(-1.0, 2.45, 3.15), v(1.0, 2.45, 3.15)],
        exhausts: &[v(1.05, 2.0, 3.2)],
    },
    ShellSpec {
        shell: Shell::Longhaul,
        class: VehicleClass::BigRig,
        slug: "longhaul",
        name: "Longhaul",
        blurb: "Long-nose hauler. Brakes are a rumour.",
        drive: DriveKind::Wheeled,
        size: v(3.7, 4.9, 11.0),
        hull: &[
            hull_with_chin(v(0.0, 1.35, 0.0), v(1.45, 0.55, 5.2), 0.7, 0.9),
            hull(v(0.0, 2.55, -3.1), v(1.1, 0.75, 1.95)),
            hull(v(0.0, 3.1, 0.25), v(1.6, 1.35, 1.55)),
        ],
        wheels: &[
            wheel(v(-1.45, 0.76, -3.95), 0.76, 0.55, 1.0, 0.0, 0.38),
            wheel(v(1.45, 0.76, -3.95), 0.76, 0.55, 1.0, 0.0, 0.38),
            wheel(v(-1.32, 0.76, 2.35), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(1.32, 0.76, 2.35), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(-1.32, 0.76, 4.05), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(1.32, 0.76, 4.05), 0.76, 0.95, 0.0, 0.25, 0.38),
        ],
        mass: 175.0,
        center_of_mass: v(0.0, 1.0, -0.4),
        top_speed: 47.0,
        acceleration: 28.5,
        steer_degrees: 30.0,
        grip: 0.95,
        spring_hz: 2.05,
        hit_points: 194.0,
        armor: armor(0.7, 1.0, 1.25, 1.1, 1.0),
        budget: [27.0, 19.0, 12.0],
        primary_mount: v(0.0, 4.45, 0.25),
        mount_scale: 1.25,
        front_mount: v(0.0, 1.05, -5.25),
        rear_mount: v(0.0, 1.25, 5.25),
        rack_mount: v(0.0, 2.12, 3.2),
        turret_limits: [180.0, 10.0, 35.0],
        turret_speed: 140.0,
        headlights: [v(-1.2, 2.3, -4.95), v(1.2, 2.3, -4.95)],
        taillights: [v(-1.15, 1.3, 5.25), v(1.15, 1.3, 5.25)],
        exhausts: &[v(-1.65, 4.75, 1.95), v(1.65, 4.75, 1.95)],
    },
    ShellSpec {
        shell: Shell::Slabside,
        class: VehicleClass::BigRig,
        slug: "slabside",
        name: "Slabside",
        blurb: "Cab-over hauler. A wall with an engine behind it.",
        drive: DriveKind::Wheeled,
        size: v(3.8, 5.1, 9.6),
        hull: &[
            hull_with_chin(v(0.0, 1.35, 0.0), v(1.45, 0.55, 4.6), 0.7, 1.0),
            hull(v(0.0, 3.2, -2.9), v(1.7, 1.6, 1.65)),
            hull(v(0.0, 3.0, 1.95), v(1.62, 1.2, 2.6)),
        ],
        wheels: &[
            wheel(v(-1.48, 0.76, -3.05), 0.76, 0.55, 1.0, 0.0, 0.38),
            wheel(v(1.48, 0.76, -3.05), 0.76, 0.55, 1.0, 0.0, 0.38),
            wheel(v(-1.32, 0.76, 1.85), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(1.32, 0.76, 1.85), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(-1.32, 0.76, 3.55), 0.76, 0.95, 0.0, 0.25, 0.38),
            wheel(v(1.32, 0.76, 3.55), 0.76, 0.95, 0.0, 0.25, 0.38),
        ],
        mass: 160.0,
        center_of_mass: v(0.0, 1.05, -0.5),
        top_speed: 45.0,
        acceleration: 31.0,
        steer_degrees: 35.0,
        grip: 0.98,
        spring_hz: 2.05,
        hit_points: 276.0,
        armor: armor(0.69, 1.0, 1.22, 1.05, 1.05),
        budget: [25.0, 20.0, 12.0],
        primary_mount: v(0.0, 4.82, -2.7),
        mount_scale: 1.25,
        front_mount: v(0.0, 1.05, -4.65),
        rear_mount: v(0.0, 1.25, 4.6),
        rack_mount: v(0.0, 3.75, 1.2),
        turret_limits: [180.0, 10.0, 35.0],
        turret_speed: 145.0,
        headlights: [v(-1.22, 1.98, -4.6), v(1.22, 1.98, -4.6)],
        taillights: [v(-1.15, 1.3, 4.6), v(1.15, 1.3, 4.6)],
        exhausts: &[v(1.6, 4.9, -1.0)],
    },
    ShellSpec {
        shell: Shell::Thimble,
        class: VehicleClass::Tank,
        slug: "thimble",
        name: "Thimble",
        blurb: "Mini-tank. Small for a tank. Still a tank.",
        drive: DriveKind::Tracked,
        size: v(4.8, 3.3, 7.4),
        hull: &[
            hull_with_chin(v(0.0, 1.35, 0.0), v(1.6, 0.6, 3.4), 0.7, 1.0),
            hull_with_chin(v(-1.95, 0.98, 0.0), v(0.42, 0.62, 3.55), 0.95, 1.1),
            hull_with_chin(v(1.95, 0.98, 0.0), v(0.42, 0.62, 3.55), 0.95, 1.1),
            hull(v(0.0, 2.65, 0.3), v(1.25, 0.6, 1.3)),
        ],
        wheels: &[
            wheel(v(-1.90, 0.55, -2.20), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(1.90, 0.55, -2.20), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(-1.90, 0.55, -1.10), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(1.90, 0.55, -1.10), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(-1.90, 0.55, 0.00), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(1.90, 0.55, 0.00), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(-1.90, 0.55, 1.10), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(1.90, 0.55, 1.10), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(-1.90, 0.55, 2.20), 0.55, 0.74, 0.0, 0.1, 0.35),
            wheel(v(1.90, 0.55, 2.20), 0.55, 0.74, 0.0, 0.1, 0.35),
        ],
        mass: 240.0,
        center_of_mass: v(0.0, 0.95, 0.1),
        top_speed: 30.0,
        acceleration: 42.0,
        steer_degrees: 105.0,
        grip: 1.25,
        spring_hz: 2.2,
        hit_points: 190.0,
        armor: armor(0.55, 0.95, 1.9, 1.3, 0.9),
        budget: [30.0, 20.0, 12.0],
        primary_mount: v(0.0, 2.1, 0.3),
        mount_scale: 1.45,
        front_mount: v(0.0, 1.05, -3.7),
        rear_mount: v(0.0, 1.15, 3.7),
        rack_mount: v(0.0, 2.15, 2.8),
        turret_limits: [180.0, 9.0, 28.0],
        turret_speed: 40.0,
        headlights: [v(-0.99, 1.6, -3.45), v(0.99, 1.6, -3.45)],
        taillights: [v(-1.2, 1.16, 3.15), v(1.2, 1.16, 3.15)],
        exhausts: &[v(-1.24, 1.6, 3.42), v(1.24, 1.6, 3.42)],
    },
    ShellSpec {
        shell: Shell::Bulwark,
        class: VehicleClass::Tank,
        slug: "bulwark",
        name: "Bulwark",
        blurb: "Tracked behemoth. Where it stops, the line is.",
        drive: DriveKind::Tracked,
        size: v(5.4, 3.8, 8.8),
        hull: &[
            hull_with_chin(v(0.0, 1.55, 0.0), v(1.7, 0.75, 4.3), 0.8, 1.1),
            hull_with_chin(v(-2.2, 1.12, 0.0), v(0.48, 0.73, 4.25), 1.1, 1.3),
            hull_with_chin(v(2.2, 1.12, 0.0), v(0.48, 0.73, 4.25), 1.1, 1.3),
            hull(v(0.0, 2.95, 0.4), v(1.6, 0.6, 1.6)),
        ],
        wheels: &[
            wheel(v(-2.10, 0.60, -2.70), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(2.10, 0.60, -2.70), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(-2.10, 0.60, -1.35), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(2.10, 0.60, -1.35), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(-2.10, 0.60, 0.00), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(2.10, 0.60, 0.00), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(-2.10, 0.60, 1.35), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(2.10, 0.60, 1.35), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(-2.10, 0.60, 2.70), 0.60, 0.88, 0.0, 0.1, 0.35),
            wheel(v(2.10, 0.60, 2.70), 0.60, 0.88, 0.0, 0.1, 0.35),
        ],
        mass: 290.0,
        center_of_mass: v(0.0, 1.05, 0.1),
        top_speed: 27.0,
        acceleration: 34.0,
        steer_degrees: 85.0,
        grip: 1.3,
        spring_hz: 2.13,
        hit_points: 216.0,
        armor: armor(0.5, 0.9, 1.9, 1.3, 0.9),
        budget: [31.0, 21.0, 12.5],
        primary_mount: v(0.0, 2.45, 0.4),
        mount_scale: 1.65,
        front_mount: v(0.0, 1.1, -4.37),
        rear_mount: v(0.0, 1.25, 4.37),
        rack_mount: v(0.0, 2.44, 3.3),
        turret_limits: [180.0, 9.0, 26.0],
        turret_speed: 35.0,
        headlights: [v(-1.3, 1.71, -4.0), v(1.3, 1.71, -4.0)],
        taillights: [v(-1.42, 1.17, 4.08), v(1.42, 1.17, 4.08)],
        exhausts: &[v(-1.36, 2.4, 4.13), v(1.36, 2.4, 4.13)],
    },
    ShellSpec {
        shell: Shell::Forkful,
        class: VehicleClass::Loader,
        slug: "forkful",
        name: "Forkful",
        blurb: "Forklift on roller wheels. Rearranges the room, then you.",
        drive: DriveKind::Mecanum,
        size: v(3.6, 4.3, 6.8),
        hull: &[
            hull_with_chin(v(0.0, 1.35, 0.55), v(1.35, 0.7, 2.2), 0.6, 0.7),
            hull(v(0.0, 2.95, 0.5), v(1.15, 0.95, 1.2)),
            hull(v(0.0, 2.1, -1.85), v(1.1, 1.3, 0.25)),
        ],
        wheels: &[
            wheel(v(-1.38, 0.72, -1.45), 0.72, 0.72, 0.0, 0.25, 0.30),
            wheel(v(1.38, 0.72, -1.45), 0.72, 0.72, 0.0, 0.25, 0.30),
            wheel(v(-1.38, 0.72, 1.95), 0.72, 0.72, 0.0, 0.25, 0.30),
            wheel(v(1.38, 0.72, 1.95), 0.72, 0.72, 0.0, 0.25, 0.30),
        ],
        mass: 62.0,
        center_of_mass: v(0.0, 0.8, 0.5),
        top_speed: 41.0,
        acceleration: 56.0,
        steer_degrees: 130.0,
        grip: 1.15,
        spring_hz: 2.55,
        hit_points: 186.0,
        armor: armor(0.8, 1.0, 0.9, 1.1, 1.0),
        budget: [21.0, 18.0, 11.0],
        primary_mount: v(0.0, 3.95, 0.5),
        mount_scale: 1.0,
        front_mount: v(0.0, 0.6, -2.2),
        rear_mount: v(0.0, 1.45, 2.82),
        rack_mount: v(0.0, 2.12, 2.24),
        turret_limits: [180.0, 14.0, 40.0],
        turret_speed: 200.0,
        headlights: [v(-1.12, 3.28, -0.92), v(1.12, 3.28, -0.92)],
        taillights: [v(-1.0, 1.6, 2.75), v(1.0, 1.6, 2.75)],
        exhausts: &[v(-1.13, 3.55, 2.1)],
    },
    ShellSpec {
        shell: Shell::Skiff,
        class: VehicleClass::Loader,
        slug: "skiff",
        name: "Skiff",
        blurb: "Hover-skimmer with a grapple claw. Puddles are just scenery.",
        drive: DriveKind::Hover,
        size: v(4.0, 2.4, 6.4),
        hull: &[
            hull_with_chin(v(0.0, 1.45, 0.0), v(1.75, 0.45, 2.9), 0.55, 1.0),
            hull(v(0.0, 2.05, -0.14), v(0.7, 0.35, 1.2)),
            hull(v(0.0, 1.9, 2.62), v(0.66, 0.54, 0.32)),
        ],
        wheels: &[
            wheel(v(-1.35, 1.0, -2.0), 0.0, 1.1, 0.0, 0.25, 0.70),
            wheel(v(1.35, 1.0, -2.0), 0.0, 1.1, 0.0, 0.25, 0.70),
            wheel(v(-1.35, 1.0, 2.0), 0.0, 1.1, 0.0, 0.25, 0.70),
            wheel(v(1.35, 1.0, 2.0), 0.0, 1.1, 0.0, 0.25, 0.70),
        ],
        mass: 54.0,
        center_of_mass: v(0.0, 1.25, 0.0),
        top_speed: 49.0,
        acceleration: 42.0,
        steer_degrees: 140.0,
        grip: 0.70,
        spring_hz: 1.62,
        hit_points: 200.0,
        armor: armor(0.95, 1.0, 1.05, 1.15, 0.9),
        budget: [18.0, 21.0, 12.5],
        primary_mount: v(0.0, 2.42, 0.35),
        mount_scale: 0.95,
        front_mount: v(0.0, 1.35, -3.0),
        rear_mount: v(0.0, 1.25, 3.28),
        rack_mount: v(0.0, 1.95, 1.58),
        turret_limits: [180.0, 14.0, 42.0],
        turret_speed: 230.0,
        headlights: [v(-0.74, 1.45, -3.05), v(0.74, 1.45, -3.05)],
        taillights: [v(-1.2, 1.6, 3.05), v(1.2, 1.6, 3.05)],
        exhausts: &[v(-1.2, 1.32, 3.08), v(1.2, 1.32, 3.08)],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::GRAVITY;

    #[test]
    fn table_is_in_enum_order_and_consistent() {
        for (index, shell) in Shell::ALL.into_iter().enumerate() {
            let spec = shell.spec();
            assert_eq!(spec.shell, shell);
            assert_eq!(index, shell as usize);
            assert!(spec.class.shells().contains(&shell));
            assert!(spec.wheels.len() <= MAX_WHEELS && spec.wheels.len() % 2 == 0);
            let drive: f32 = spec.wheels.iter().map(|w| w.drive).sum();
            assert!((drive - 1.0).abs() < 1e-4, "{} drives {drive}", spec.name);
            for w in spec.wheels {
                if spec.drive != DriveKind::Hover {
                    assert!(
                        (w.pos.y - w.radius).abs() < 1e-4,
                        "{} wheel off the ground",
                        spec.name
                    );
                }
                let outer = w.pos.x.abs() + w.width / 2.0;
                assert!(
                    outer <= spec.size.x / 2.0 + 0.06,
                    "{} wheel sticks out: {outer}",
                    spec.name
                );
            }
            for b in spec.hull {
                assert!(
                    (b.center.z.abs() + b.half.z) <= spec.size.z / 2.0 + 0.01,
                    "{}",
                    spec.name
                );
                assert!(
                    (b.center.x.abs() + b.half.x) <= spec.size.x / 2.0 + 0.01,
                    "{}",
                    spec.name
                );
                assert!(b.center.y + b.half.y <= spec.size.y + 0.05, "{}", spec.name);
            }
        }
    }

    /// A wheel that stops sinking while its spring still pushes hard would let go of the ground with a
    /// jerk; one that sinks on long after the spring has given up dangles.
    #[test]
    fn wheels_hang_down_about_as_far_as_their_springs_push() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let omega = std::f32::consts::TAU * spec.spring_hz;
            let slack = GRAVITY / (omega * omega);
            for w in spec.wheels {
                let share = w.droop() / slack;
                assert!((0.8..1.4).contains(&share), "{}: {share}", spec.name);
                assert!(w.droop() < 0.6, "{} hangs {}", spec.name, w.droop());
            }
        }
    }

    #[test]
    fn mass_ladder_decides_who_crushes_whom() {
        let ratio = |a: Shell, b: Shell| a.spec().mass / b.spec().mass;
        for buggy in VehicleClass::Buggy.shells() {
            for heavy in [
                Shell::BigGulch,
                Shell::Ridgeback,
                Shell::Longhaul,
                Shell::Thimble,
            ] {
                assert!(ratio(heavy, buggy) >= 2.5);
            }
            for even in VehicleClass::Muscle.shells() {
                assert!(ratio(even, buggy) < 2.5);
            }
        }
        assert!(ratio(Shell::Longhaul, Shell::Brickhouse) >= 2.5);
        assert!(ratio(Shell::Bulwark, Shell::Longhaul) < 2.5);
    }
}
