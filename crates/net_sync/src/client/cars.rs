//! Cars that the server told us about become full vehicles, and everybody else's are moved.
//!
//! Other people's cars are shown a little in the past, where two updates from the server lie on both
//! sides of the picture. When an update is late, the car drives on as it did, and the
//! [`picture`](super::picture) hides the difference once the truth is there. They have a body of
//! their real mass, so that ours bumps into them, but only the server moves them.

use super::picture::{Pose, Shown, write};
use super::predict::{BeforeReplay, Wish};
use super::{Show, joined};
use crate::protocol::car::*;
use crate::protocol::input::DriveCmd;
use crate::protocol::messages::Motions;
use crate::protocol::pose::NetPose;
use crate::session::replaying;
use avian3d::interpolation::NoTransformEasing;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::vehicle::vehicle_bundle;
use lightyear::input::native::prelude::{ActionState, InputMarker};
use lightyear::prelude::*;
use std::f32::consts::TAU;

/// A car whose news is late drives on for this long, in seconds, and then waits.
const DRIVE_ON: f32 = 0.25;

/// What the server last said about our own car's effects, and at which tick (the low half of it).
#[derive(Component, Clone, Copy, Debug)]
struct Diagnosis {
    status: Status,
    tick: u16,
}

type Arrival<'a> = (
    Entity,
    &'a NetCar,
    &'a NetPose,
    &'a NetVitals,
    &'a NetArms,
    Has<Predicted>,
);

fn build(mut commands: Commands, arrivals: Query<Arrival, Without<Vehicle>>) {
    for (entity, net, pose, vitals, arms, ours) in &arrivals {
        let loadout = Loadout::decode(&net.loadout).unwrap_or_default();
        let (mut health, mut parts, mut status) =
            (Health::full(1.0), Parts::default(), Status::default());
        let tick = vitals
            .apply(&mut health, &mut parts, &mut status)
            .unwrap_or_default();
        let (mut primary, mut secondary) = (PrimaryState::default(), SecondaryState::default());
        arms.apply(&mut primary, &mut secondary);

        let mut car = commands.entity(entity);
        car.insert((
            vehicle_bundle(net.slot, loadout, pose.position, pose.rotation),
            MatchEntity,
        ));
        car.insert((
            (health, parts, status, primary, secondary, pose.turret),
            Position(pose.position),
            Rotation(pose.rotation),
            LinearVelocity(pose.velocity),
            AngularVelocity(pose.spin),
            Shown::at(Pose::new(pose.position, pose.rotation)),
            NoTransformEasing,
        ));
        if ours {
            car.insert((
                Simulated,
                LocalVehicle,
                InputMarker::<DriveCmd>::default(),
                ActionState::<DriveCmd>::default(),
                Wish::default(),
                BeforeReplay::default(),
                Diagnosis { status, tick },
            ));
        } else {
            // Contacts feel its mass, but neither they nor gravity move it.
            car.insert((CustomPositionIntegration, CustomVelocityIntegration));
        }
    }
}

/// Where a car is at the time of the picture. After the last news it drives on as it did.
fn sample(
    history: &ConfirmedHistory<NetPose>,
    view: &InterpolationTimeline,
    shown: &NetPose,
) -> NetPose {
    let Some((tick, newest)) = history.newest_present() else {
        return *shown;
    };
    let late = ((view.now().tick() - tick) as f32 + view.overstep().to_f32()) * TICK;
    if late <= 0.0 {
        return *shown;
    }
    let late = late.min(DRIVE_ON);
    NetPose {
        position: newest.position + newest.velocity * late,
        rotation: (Quat::from_scaled_axis(newest.spin * late) * newest.rotation).normalize(),
        ..*newest
    }
}

type Other<'a> = (
    &'a Vehicle,
    &'a NetPose,
    &'a ConfirmedHistory<NetPose>,
    &'a mut Shown,
    (
        &'a mut Transform,
        &'a mut Position,
        &'a mut Rotation,
        &'a mut LinearVelocity,
        &'a mut AngularVelocity,
    ),
    &'a mut Turret,
    &'a mut VehicleState,
    &'a mut Wheels,
);

/// Moves everybody else's car to where the picture is now.
fn follow(
    time: Res<Time<Virtual>>,
    view: Res<InterpolationTimeline>,
    mut cars: Query<Other, Without<Simulated>>,
) {
    let dt = time.delta_secs();
    for (vehicle, net, history, mut shown, body, mut turret, mut state, mut wheels) in &mut cars {
        let pose = sample(history, &view, net);
        let now = Pose::new(pose.position, pose.rotation);
        let (mut transform, mut position, mut rotation, mut velocity, mut spin) = body;
        let moved = shown.body() != now || velocity.0 != pose.velocity;
        write(
            &mut transform,
            shown.glide(now, pose.velocity, pose.spin, dt),
        );
        if moved {
            position.0 = pose.position;
            rotation.0 = pose.rotation;
            velocity.0 = pose.velocity;
            spin.0 = pose.spin;
            *turret = pose.turret;
            state.boost = pose.boost;
            state.heat = pose.heat;
            state.overheated = pose.overheated;
        }
        for wheel in &mut wheels.each {
            wheel.spin = (wheel.spin + wheel.spin_speed * dt) % TAU;
        }
        place_contacts(vehicle.spec(), &pose, &mut state, &mut wheels);
    }
}

/// Motor and wheels, waiting for the picture to get there.
#[derive(Resource, Default)]
struct Motors(Vec<Motions>);

type Motor<'a> = (
    &'a Vehicle,
    &'a NetPose,
    &'a mut VehicleState,
    &'a mut Wheels,
    &'a mut DriveInput,
);

fn motors(
    view: Res<InterpolationTimeline>,
    mut links: Query<&mut MessageReceiver<Motions>>,
    mut waiting: ResMut<Motors>,
    mut cars: Query<Motor, Without<Simulated>>,
) {
    for mut link in &mut links {
        waiting.0.extend(link.receive());
    }
    let shown = view.now().tick().0;
    // Nobody needs more than a second of it, whatever the clocks say.
    let excess = waiting.0.len().saturating_sub(20);
    waiting.0.drain(..excess);
    waiting.0.retain(|news| {
        if news.tick.wrapping_sub(shown) as i32 > 0 {
            return true;
        }
        for (vehicle, pose, mut state, mut wheels, mut pedals) in &mut cars {
            if let Some((_, motion)) = news.cars.iter().find(|(slot, _)| *slot == vehicle.slot) {
                // Damaged data leaves the car as it was.
                let _ = motion.apply(vehicle.spec(), pose, &mut state, &mut wheels);
                // Sounds and lamps look at the pedals. What reaches the wheels is close enough.
                pedals.throttle = state.drive;
                pedals.steer = state.steer;
            }
        }
        false
    });
}

type Patient<'a> = (
    &'a NetVitals,
    &'a mut Health,
    &'a mut Parts,
    &'a mut Status,
    Option<&'a mut Diagnosis>,
);

/// Hit points, parts and effects.
fn vitals(mut cars: Query<Patient, Changed<NetVitals>>) {
    for (net, mut health, mut parts, mut status, diagnosis) in &mut cars {
        let Ok(tick) = net.apply(&mut health, &mut parts, &mut status) else {
            continue;
        };
        if let Some(mut diagnosis) = diagnosis {
            *diagnosis = Diagnosis {
                status: *status,
                tick,
            };
        }
    }
}

type Armed<'a> = (
    &'a NetArms,
    &'a mut PrimaryState,
    &'a mut SecondaryState,
    Has<Simulated>,
);

fn arms(mut cars: Query<Armed, Changed<NetArms>>) {
    for (net, mut primary, mut secondary, ours) in &mut cars {
        if ours {
            net.apply_magazine(&mut secondary);
        } else {
            net.apply(&mut primary, &mut secondary);
        }
    }
}

/// Effects on other cars run out between two messages.
fn let_effects_run_out(mut cars: Query<&mut Status, Without<Diagnosis>>) {
    for mut status in &mut cars {
        run_down(&mut status, TICK);
    }
}

/// The effects on our own car at the tick that is being simulated, first time or again: the last
/// word of the server, run down since then.
fn effects_now(tick: Res<LocalTimeline>, mut cars: Query<(&Diagnosis, &mut Status)>) {
    let now = tick.tick().0 as u16;
    for (told, mut status) in &mut cars {
        // Differences of half ticks work across the point where they start from zero again.
        let since = now.wrapping_sub(told.tick) as i16;
        let mut next = told.status;
        run_down(&mut next, f32::from(since.max(0)) * TICK);
        *status = next;
    }
}

/// Our own first shot ends the shield of a fresh car at once. Until the server has seen the shot, its
/// last word must not bring the shield back.
fn shield_down(mut cars: Query<(&mut Diagnosis, &Status)>) {
    for (mut told, status) in &mut cars {
        if status.shielded <= 0.0 && told.status.shielded > 0.0 {
            told.status.shielded = 0.0;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Motors>()
        .add_systems(
            Update,
            (
                build.in_set(Show::Build),
                ((motors, follow).chain(), vitals, arms).in_set(Show::Follow),
            ),
        )
        .add_systems(
            FixedUpdate,
            (
                (let_effects_run_out.run_if(not(replaying)), effects_now).in_set(SimSet::Status),
                shield_down
                    .after(SimSet::Weapons)
                    .before(SimSet::Projectiles),
            )
                .run_if(joined),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightyear::prelude::Tick;

    #[test]
    fn a_car_without_news_drives_on_and_then_waits() {
        let mut history = ConfirmedHistory::<NetPose>::default();
        let last = NetPose {
            position: Vec3::X,
            velocity: Vec3::X * 30.0,
            ..default()
        };
        history.insert_present(Tick(100), last);
        let at = |tick: u32| {
            let mut view = InterpolationTimeline::default();
            view.set_now(Tick(tick).into());
            sample(&history, &view, &NetPose::default()).position.x
        };
        assert_eq!(at(98), 0.0, "between two updates lightyear is right");
        assert!((at(106) - 4.0).abs() < 1e-3);
        assert!((at(200) - (1.0 + 30.0 * DRIVE_ON)).abs() < 1e-3);
    }
}
