//! Engines and tyres.

use super::ears::Place;
use super::stage::{CarSound, Hold, LoopKey, Shot, Stage};
use avian3d::prelude::*;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use client_cars::vehicles::Motor;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{clamp01, smoothstep};
use sound_gen::live::{Controls, EngineControls, EngineId, Floor, GroundControls, Patch, Tyre};
use sound_gen::mix::Group;

/// Units per metre of the fiction: a toy is driven at 1:64.
const UNITS_PER_METRE: f32 = 1.5625;
/// The motors and tyres were recorded for cars that went faster than ours do. This share of their
/// speed sounds like all of it, or nobody would ever hear a car at full speed.
const PACE: f32 = 0.6;
/// The player's own motor stands in front of everything that goes on all the time, in dB...
const OWN: f32 = 1.5;
/// ...and those of the others behind it.
const OTHERS: f32 = -5.0;
/// Distances in units up to which other motors and their tyres keep their full loudness. A rival who
/// comes up from behind must be heard before the bang.
const MOTOR_REACH: f32 = 20.0;
const TYRE_REACH: f32 = 16.0;
/// Suspension speed in units/s that makes it squeak.
const SQUEAK_AT: f32 = 16.0;

/// What a vehicle looks like to the ear.
#[derive(QueryData)]
pub struct Heard {
    pub vehicle: &'static Vehicle,
    pub loadout: &'static Loadout,
    pub stats: &'static VehicleStats,
    pub body: &'static GlobalTransform,
    pub velocity: &'static LinearVelocity,
    pub state: &'static VehicleState,
    motor: Option<&'static Motor>,
    wheels: &'static Wheels,
    pub status: &'static Status,
    health: &'static Health,
    pub input: &'static DriveInput,
    pub local: Has<LocalVehicle>,
}

impl HeardItem<'_, '_> {
    pub fn place(&self) -> Place {
        if self.local {
            Place::Own
        } else {
            Place::At {
                point: self.body.translation(),
                velocity: self.velocity.0,
            }
        }
    }

    /// Revs, load and gear. Idling in the first frame.
    pub fn motor(&self) -> Motor {
        self.motor.copied().unwrap_or_default()
    }

    /// 0 = new, 1 = about to fall apart.
    pub fn hurt(&self) -> f32 {
        1.0 - self.health.current / self.health.max.max(1.0)
    }

    /// Rides on air instead of wheels.
    pub fn hovers(&self) -> bool {
        tyre_of(self.vehicle.shell, self.loadout.drivetrain).is_none()
    }

    /// Has tyres that squeal, neither tracks nor a cushion of air.
    pub fn on_rubber(&self) -> bool {
        let tyre = tyre_of(self.vehicle.shell, self.loadout.drivetrain);
        tyre.is_some_and(|t| t != Tyre::Treads)
    }

    pub fn group(&self) -> Group {
        if self.local { Group::Own } else { Group::Cars }
    }

    /// Speeds of the rubber on the left and on the right side, units/s.
    fn sides(&self) -> (f32, f32) {
        let spec = self.vehicle.shell.spec();
        let half = 0.5 * spec.wheels.len().max(1) as f32;
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for (wheel, spec) in self.wheels.each.iter().zip(spec.wheels) {
            let rim = wheel.spin_speed * spec.radius / half;
            if spec.pos.x < 0.0 {
                left += rim;
            } else {
                right += rim;
            }
        }
        (left, right)
    }

    /// How much faster one track runs than the other. 0 for everything with wheels.
    pub fn track_difference(&self) -> f32 {
        if tyre_of(self.vehicle.shell, self.loadout.drivetrain) != Some(Tyre::Treads) {
            return 0.0;
        }
        let (left, right) = self.sides();
        (left - right).abs()
    }
}

/// The floor most wheels stand on.
pub fn floor_under(car: &HeardItem) -> Option<GroundSurface> {
    let count = |s: GroundSurface| {
        let on = |w: &&WheelState| w.contact && w.surface == s;
        car.wheels.each.iter().filter(on).count()
    };
    GroundSurface::ALL
        .into_iter()
        .map(|s| (count(s), s))
        .filter(|(n, _)| *n > 0)
        .max_by_key(|(n, _)| *n)
        .map(|(_, s)| s)
}

pub fn engine_of(shell: Shell) -> EngineId {
    match shell {
        Shell::Dustmite => EngineId::AirCooledTwin,
        Shell::Zipline => EngineId::RcBrushless,
        Shell::Brickhouse => EngineId::MuscleV8,
        Shell::Nightshift => EngineId::TurboSix,
        Shell::BigGulch => EngineId::BlownV8,
        Shell::Ridgeback => EngineId::OffroadDiesel,
        Shell::Longhaul => EngineId::HaulerSix,
        Shell::Slabside => EngineId::CabOverV8,
        Shell::Thimble => EngineId::Clockwork,
        Shell::Bulwark => EngineId::TankTwelve,
        Shell::Forkful => EngineId::LiftMotors,
        Shell::Skiff => EngineId::HoverFans,
    }
}

/// Bodies of plastic rather than sheet metal.
pub fn plastic(shell: Shell) -> bool {
    matches!(
        shell,
        Shell::Dustmite | Shell::Zipline | Shell::Thimble | Shell::Skiff
    )
}

fn tyre_of(shell: Shell, drivetrain: Drivetrain) -> Option<Tyre> {
    Some(match (shell.spec().drive, drivetrain) {
        (DriveKind::Hover, _) | (_, Drivetrain::HoverPads) => return None,
        (DriveKind::Mecanum, _) => Tyre::Rollers,
        (DriveKind::Tracked, _) | (_, Drivetrain::Treads) => Tyre::Treads,
        (_, Drivetrain::Knobby) => Tyre::Knobby,
        (_, Drivetrain::Slick) => Tyre::Slick,
    })
}

fn floor_of(surface: GroundSurface) -> Floor {
    match surface {
        GroundSurface::Hardwood => Floor::Hardwood,
        GroundSurface::Carpet => Floor::Carpet,
        GroundSurface::Fabric => Floor::Fabric,
        GroundSurface::PlasticTrack => Floor::PlasticTrack,
        GroundSurface::Cardboard => Floor::Cardboard,
        GroundSurface::Paper => Floor::Paper,
        GroundSurface::Metal => Floor::Metal,
        GroundSurface::HardPlastic => Floor::HardPlastic,
        GroundSurface::Glass => Floor::Glass,
        GroundSurface::Rubber => Floor::Rubber,
        GroundSurface::Soda => Floor::Soda,
        GroundSurface::Oil => Floor::Oil,
        GroundSurface::Glue => Floor::Glue,
    }
}

/// 0 = a buggy, 1 = the big tank.
pub fn weight_of(mass: f32) -> f32 {
    clamp01((mass / 24.0).ln() / (290.0f32 / 24.0).ln())
}

pub fn engines(cars: Query<Heard>, mut stage: ResMut<Stage>) {
    for car in &cars {
        let motor = car.motor();
        if car.local {
            trace!(
                "own motor {} {:.3} {:.2} {:.2}",
                motor.gear, motor.rev, motor.load, car.state.skid
            );
        }
        let controls = EngineControls {
            rpm: motor.rev,
            load: motor.load,
            boost: f32::from(u8::from(car.state.boosting)),
            heat: if car.state.overheated {
                1.0
            } else {
                car.state.heat
            },
            damage: smoothstep(0.45, 0.95, car.hurt()),
            spark: if car.status.emp > 0.0 { 0.0 } else { 1.0 },
            speed: car.velocity.length() / UNITS_PER_METRE / PACE,
            servo: clamp01(3.0 * (car.input.steer - car.state.steer).abs()),
        };
        let mut hold = Hold::new(
            LoopKey::Car(car.vehicle.slot, CarSound::Engine),
            Patch::Engine(engine_of(car.vehicle.shell)),
            Controls::Engine(controls),
            car.group(),
            car.place(),
        );
        hold.level = if car.local { OWN } else { OTHERS };
        hold.priority = if car.local { 9 } else { 4 };
        hold.reach = MOTOR_REACH;
        hold.fade = 0.25;
        // A wreck takes its motor along, but not from one moment to the next.
        hold.release = 0.6;
        stage.hold(hold);
    }
}

pub fn tyres(cars: Query<Heard>, mut stage: ResMut<Stage>) {
    for car in &cars {
        let shell = car.vehicle.shell;
        let Some(tyre) = tyre_of(shell, car.loadout.drivetrain) else {
            continue;
        };
        let spec = shell.spec();
        let wheels = &car.wheels.each[..spec.wheels.len()];
        let count = wheels.len().max(1) as f32;
        let touching = wheels.iter().filter(|w| w.contact).count() as f32;
        let floor = floor_under(&car).unwrap_or(GroundSurface::Hardwood);
        let (front, rear) = spec.wheels.iter().fold((0.0f32, 0.0f32), |(a, b), w| {
            (a.min(w.pos.z), b.max(w.pos.z))
        });
        let (left, right) = car.sides();
        let velocity = car.velocity.0;
        let over_ground = Vec3::new(velocity.x, 0.0, velocity.z).length();
        // Spinning or locked wheels scrub at the speed of the rubber, not of the car.
        let rolling = 0.5 * (left + right).abs();
        let slip = if touching > 0.0 { car.state.skid } else { 0.0 };
        let speed = if tyre == Tyre::Treads {
            rolling.max(over_ground * 0.6)
        } else {
            over_ground.max(rolling * slip)
        };
        let controls = GroundControls {
            speed: speed / PACE,
            slip,
            press: touching / count,
            floor: floor_of(floor),
            weight: weight_of(car.stats.mass),
            wheelbase: (rear - front).max(1.0),
            flat: car.status.popped.count_ones() as f32 / count,
            turn: (right - left) / PACE,
        };
        let mut hold = Hold::new(
            LoopKey::Car(car.vehicle.slot, CarSound::Tyres),
            Patch::Ground(tyre),
            Controls::Ground(controls),
            car.group(),
            car.place(),
        );
        hold.level = if car.local { -2.0 } else { OTHERS - 2.0 };
        hold.priority = if car.local { 8 } else { 2 };
        hold.reach = TYRE_REACH;
        stage.hold(hold);
    }
}

/// Springs of cars that bounce hard. `last` keeps the spring positions of the frame before.
pub fn springs(
    time: Res<Time>,
    cars: Query<Heard>,
    mut stage: ResMut<Stage>,
    mut last: Local<bevy::platform::collections::HashMap<SlotId, f32>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for car in &cars {
        let count = car.vehicle.spec().wheels.len().max(1) as f32;
        let travel = car.wheels.each.iter().map(|w| w.compression).sum::<f32>() / count;
        let before = last.insert(car.vehicle.slot, travel).unwrap_or(travel);
        let pace = (travel - before).abs() / dt;
        if pace > SQUEAK_AT {
            let pitch = 1.25 - 0.45 * weight_of(car.stats.mass);
            let place = Place::fixed(car.body.translation());
            stage.play(Shot::new(Sfx::Squeak, place).pitch(pitch));
        }
    }
}
