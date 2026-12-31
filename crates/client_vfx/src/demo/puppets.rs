//! Vehicles that drive in circles and suffer on command. They have no physics: the act writes what
//! the simulation would.

use super::{Act, LOOP, Play};
use avian3d::prelude::*;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use client_cars::vehicles::Motor;
use core_sim::prelude::*;

/// Who drives how, and what is wrong with them.
pub struct Role {
    shell: Shell,
    primary: PrimaryWeapon,
    /// Radius of the circle, units/s along it, and how far the tail hangs out in radians.
    circle: f32,
    speed: f32,
    drift: f32,
    /// How much the tyres slide, 0 to 1.
    slip: f32,
    play: fn(&mut PuppetItem, u32),
}

/// The parts of a vehicle an act may change.
#[derive(QueryData)]
#[query_data(mutable)]
pub struct Puppet {
    show: &'static mut Show,
    vehicle: &'static Vehicle,
    at: &'static mut Transform,
    velocity: &'static mut LinearVelocity,
    state: &'static mut VehicleState,
    motor: Option<&'static mut Motor>,
    wheels: &'static mut Wheels,
    status: &'static mut Status,
    health: &'static mut Health,
    turret: &'static mut Turret,
    primary: &'static mut PrimaryState,
}

/// Marks a puppet.
#[derive(Component)]
pub struct Show {
    role: &'static Role,
    origin: Vec3,
    ground: GroundSurface,
    tick: u32,
    /// What the act wants to announce.
    cues: Vec<FxCue>,
}

const DRIVER: Role = Role {
    shell: Shell::Nightshift,
    primary: PrimaryWeapon::NailGatling,
    circle: 11.0,
    speed: 37.0,
    drift: 0.0,
    slip: 0.0,
    play: |_, _| {},
};
/// Stands still in the middle.
const PARKED: Role = Role {
    circle: 0.0,
    speed: 0.0,
    ..DRIVER
};

const BOOSTING: Role = Role {
    shell: Shell::Brickhouse,
    speed: 48.0,
    circle: 13.0,
    play: |car, t| {
        car.state.load = 1.0;
        car.state.boosting = t < 90;
    },
    ..DRIVER
};

/// Loses one part after the other.
const SHEDDING: Role = Role {
    shell: Shell::BigGulch,
    play: |car, t| {
        let parts = [
            (0, PartId::Hood, Vec3::new(6.0, 42.0, -14.0)),
            (15, PartId::SideLeft, Vec3::new(-46.0, 24.0, 4.0)),
            (30, PartId::HubFrontRight, Vec3::new(38.0, 22.0, -30.0)),
            (45, PartId::FrontBumper, Vec3::new(8.0, 26.0, -48.0)),
            (60, PartId::Topside, Vec3::new(-16.0, 46.0, 18.0)),
            (75, PartId::HubRearLeft, Vec3::new(-34.0, 18.0, 26.0)),
        ];
        for (tick, part, velocity) in parts {
            if t == tick {
                let point = car.at.translation + Vec3::Y * 2.0;
                let slot = car.vehicle.slot;
                car.show.cues.push(FxCue::PartLost {
                    slot,
                    part,
                    point,
                    velocity,
                });
            }
        }
    },
    ..PARKED
};

pub const ACTS: &[Act] = {
    use GroundSurface as G;
    const fn act(name: &'static str, ground: GroundSurface, role: &'static Role) -> Act {
        Act {
            name,
            ground,
            play: Play::Puppet(role),
        }
    }
    &[
        act(
            "drift",
            G::Hardwood,
            &Role {
                drift: 0.55,
                slip: 0.95,
                play: |car, _| car.state.load = 0.9,
                ..DRIVER
            },
        ),
        act(
            "drift-rug",
            G::Carpet,
            &Role {
                shell: Shell::Brickhouse,
                drift: 0.45,
                slip: 0.9,
                ..DRIVER
            },
        ),
        act(
            "cruise",
            G::Hardwood,
            &Role {
                shell: Shell::Dustmite,
                speed: 62.0,
                circle: 13.0,
                play: |car, t| {
                    car.state.load = 0.8;
                    if let Some(motor) = &mut car.motor {
                        motor.shift = if t % 30 < 3 { 0.1 } else { 0.0 };
                    }
                },
                ..DRIVER
            },
        ),
        act("boost", G::Hardwood, &BOOSTING),
        act("boost-dark", G::Hardwood, &BOOSTING),
        act(
            "truck",
            G::Hardwood,
            &Role {
                shell: Shell::Longhaul,
                speed: 13.0,
                slip: 0.35,
                play: |car, t| car.state.load = if t < 80 { 1.0 } else { 0.1 },
                ..DRIVER
            },
        ),
        act(
            "torch",
            G::Hardwood,
            &Role {
                shell: Shell::Thimble,
                primary: PrimaryWeapon::Torch,
                play: |car, t| {
                    car.primary.firing = t < 90;
                    car.turret.yaw = -1.1 + (t as f32 * 0.05).sin() * 0.5;
                },
                ..PARKED
            },
        ),
        act(
            "torch-wall",
            G::Hardwood,
            &Role {
                shell: Shell::Ridgeback,
                primary: PrimaryWeapon::Torch,
                play: |car, t| {
                    car.at.translation.z = car.show.origin.z + 8.0;
                    car.primary.firing = t < 100;
                    car.turret.yaw = (t as f32 * 0.04).sin() * 0.4;
                },
                ..PARKED
            },
        ),
        act(
            "hurt",
            G::Hardwood,
            &Role {
                shell: Shell::Dustmite,
                play: |car, _| car.health.current = car.health.max * 0.28,
                ..DRIVER
            },
        ),
        act(
            "dying",
            G::Hardwood,
            &Role {
                shell: Shell::BigGulch,
                speed: 18.0,
                play: |car, _| car.health.current = car.health.max * 0.08,
                ..DRIVER
            },
        ),
        act(
            "burning",
            G::Hardwood,
            &Role {
                shell: Shell::Zipline,
                speed: 27.0,
                play: |car, _| car.status.burning = 1.0,
                ..DRIVER
            },
        ),
        act(
            "short-circuit",
            G::Hardwood,
            &Role {
                shell: Shell::Slabside,
                play: |car, _| car.status.emp = 1.0,
                ..PARKED
            },
        ),
        act(
            "shield",
            G::Hardwood,
            &Role {
                shell: Shell::Forkful,
                speed: 12.0,
                play: |car, t| {
                    car.status.shielded = (LOOP - t) as f32 / 60.0;
                    car.status.overcharge = 1.0;
                },
                ..DRIVER
            },
        ),
        act(
            "overheated",
            G::Hardwood,
            &Role {
                shell: Shell::Nightshift,
                play: |car, _| {
                    car.state.overheated = true;
                    car.state.heat = 0.9;
                },
                ..PARKED
            },
        ),
        act(
            "hover",
            G::Hardwood,
            &Role {
                shell: Shell::Skiff,
                speed: 24.0,
                ..DRIVER
            },
        ),
        act(
            "puddle",
            G::Soda,
            &Role {
                shell: Shell::Ridgeback,
                speed: 38.0,
                slip: 0.3,
                ..DRIVER
            },
        ),
        act(
            "bare-rim",
            G::Hardwood,
            &Role {
                shell: Shell::BigGulch,
                speed: 33.0,
                play: |car, _| car.status.popped = 0b0101,
                ..DRIVER
            },
        ),
        act("shed", G::Hardwood, &SHEDDING),
        act("shed-rug", G::Carpet, &SHEDDING),
        act(
            "tank-rug",
            G::Carpet,
            &Role {
                shell: Shell::Bulwark,
                primary: PrimaryWeapon::Mortar,
                speed: 24.0,
                slip: 0.5,
                play: |car, _| car.state.load = 0.9,
                ..DRIVER
            },
        ),
    ]
};

/// Puts the vehicle of an act on its stage.
pub fn enter(
    commands: &mut Commands,
    role: &'static Role,
    origin: Vec3,
    ground: GroundSurface,
    slot: u8,
) {
    let mut loadout = Loadout::stock(role.shell);
    loadout.primary = role.primary;
    commands.spawn((
        Vehicle {
            slot: SlotId(slot),
            shell: role.shell,
        },
        Health::full(role.shell.spec().hit_points),
        loadout,
        LinearVelocity::default(),
        Transform::from_translation(origin),
        Show {
            role,
            origin,
            ground,
            tick: u32::from(slot) * 7,
            cues: Vec::new(),
        },
    ));
}

pub fn perform(mut puppets: Query<Puppet>, mut cues: MessageWriter<FxCue>) {
    for mut car in &mut puppets {
        let role = car.show.role;
        let (origin, ground) = (car.show.origin, car.show.ground);
        let tick = car.show.tick;
        car.show.tick += 1;

        let angle = if role.circle > 0.0 {
            tick as f32 / 60.0 * role.speed / role.circle
        } else {
            0.4
        };
        // Counter-clockwise from above: the nose (-Z) points along the circle.
        let out = Vec3::new(angle.cos(), 0.0, -angle.sin());
        let along = Vec3::new(-angle.sin(), 0.0, -angle.cos());
        car.at.translation = origin + out * role.circle;
        car.at.rotation = Quat::from_rotation_y(angle + role.drift);
        car.velocity.0 = along * role.speed;
        car.state.speed = role.speed;
        car.state.skid = role.slip;

        let at = *car.at;
        for (wheel, now) in car.vehicle.spec().wheels.iter().zip(&mut car.wheels.each) {
            now.contact = true;
            now.surface = ground;
            now.slip = role.slip;
            now.load = 1.0;
            now.point = at.transform_point(wheel.pos.with_y(0.0));
            now.normal = Vec3::Y;
            now.spin_speed = role.speed / wheel.radius.max(0.1);
            now.spin -= now.spin_speed / 60.0;
        }
        (role.play)(&mut car, tick % LOOP);
        cues.write_batch(car.show.cues.drain(..));
    }
}
