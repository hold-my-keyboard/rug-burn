//! Follows every vehicle and lets its wheels, engine and wounds make their mess, frame by frame.

use super::kit::{Fx, Spot};
use super::tracks::{self, Track};
use super::{engine, harm, torch, wheels};
use avian3d::prelude::*;
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use client_cars::vehicles::Motor;
use core_sim::prelude::*;
use core_sim::shells::MAX_WHEELS;

/// Seconds between two looks at the surroundings of a vehicle.
const LOOK_EVERY: f32 = 0.12;

/// What the effects read from a vehicle.
#[derive(QueryData)]
pub struct Car {
    pub entity: Entity,
    pub vehicle: &'static Vehicle,
    pub at: &'static Transform,
    pub velocity: &'static LinearVelocity,
    pub turning: Option<&'static AngularVelocity>,
    pub state: &'static VehicleState,
    pub motor: Option<&'static Motor>,
    pub wheels: &'static Wheels,
    pub health: &'static Health,
    pub status: &'static Status,
    pub turret: &'static Turret,
    pub primary: &'static PrimaryState,
    pub loadout: &'static Loadout,
}

impl CarItem<'_, '_> {
    /// From the vehicle's own frame into the world.
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.at.transform_point(local)
    }

    pub fn direction(&self, local: Vec3) -> Vec3 {
        self.at.rotation * local
    }

    /// A random point on the upper half of the body.
    pub fn somewhere_on_top(&self, fx: &mut Fx) -> Vec3 {
        let size = self.vehicle.spec().size;
        let local = Vec3::new(
            fx.dice.range(-0.42, 0.42) * size.x,
            fx.dice.range(0.45, 0.85) * size.y,
            fx.dice.range(-0.42, 0.42) * size.z,
        );
        self.point(local)
    }
}

/// What has to be remembered about a vehicle from one frame to the next.
#[derive(Component)]
pub struct CarFx {
    /// Light and floor at the vehicle.
    look: Spot,
    next_look: f32,
    tracks: [Track; MAX_WHEELS],
    pub was_boosting: bool,
    pub was_shifting: bool,
    /// Rest until the next jump. It goes up when the car jumps.
    pub hop: f32,
    /// Seconds for which the jump jets still burn.
    pub jets: f32,
    /// Seconds until the next spark of a short circuit.
    pub next_arc: f32,
}

impl CarFx {
    fn new(at: Vec3) -> Self {
        Self {
            look: Spot {
                at,
                floor: at.y,
                ground: GroundSurface::default(),
                light: [1.0, 1.0],
            },
            next_look: 0.0,
            tracks: [Track::default(); MAX_WHEELS],
            was_boosting: false,
            was_shifting: false,
            hop: 0.0,
            jets: 0.0,
            next_arc: 0.0,
        }
    }

    /// The surroundings of a point on or near the vehicle.
    pub fn spot(&self, at: Vec3) -> Spot {
        Spot { at, ..self.look }
    }
}

pub fn follow(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    mut cars: Query<(Car, Option<&mut CarFx>)>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for (car, memory) in &mut cars {
        let Some(mut memory) = memory else {
            commands
                .entity(car.entity)
                .insert(CarFx::new(car.at.translation));
            continue;
        };
        memory.next_look -= step;
        if memory.next_look <= 0.0 {
            // Not all vehicles in the same frame.
            memory.next_look = LOOK_EVERY * fx.dice.range(0.7, 1.3);
            memory.look = fx.spot(car.at.translation + Vec3::Y);
        }
        if car.health.alive() {
            wheels::roll(&mut fx, &car, &mut memory, step);
            tracks::mark(&mut fx.marks, &mut memory.tracks, &car);
            engine::run(&mut fx, &car, &mut memory, step);
            torch::burn(&mut fx, &car, &memory, step);
        }
        harm::suffer(&mut fx, &car, &mut memory, step);
    }
}
