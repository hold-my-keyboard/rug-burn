//! Every car in the simulation has a second entity that exists only for the network: its mirror.
//!
//! The mirror carries the compact components of [`protocol`](crate::protocol) and knows who may
//! predict the car and who only watches it. Keeping the two apart means the simulation never sees a
//! network component, and a car can change hands without the others noticing: see [`presence`].

use super::Publish;
use super::handshake::Accepted;
use super::lobby::Lobby;
use crate::protocol::car::*;
use crate::protocol::input::DriveCmd;
use crate::protocol::messages::{FastChannel, Motions};
use crate::protocol::pose::NetPose;
use crate::traffic::Traffic;
use avian3d::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::combat::ViewDelay;
use core_sim::prelude::*;
use lightyear::input::native::prelude::{ActionState, NativeBuffer};
use lightyear::prelude::*;

/// Motor and wheels go out every this many ticks: 15 times a second.
const MOTION_TICKS: u32 = 4;

/// The network side of something in the simulation.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
pub struct Mirror {
    pub of: Entity,
    /// The connection of whoever drives it. `None` for bots, the host, and things without a driver.
    pub owner: Option<Entity>,
}

/// The status effects as the clients know them, run down at the same pace as theirs.
#[derive(Component)]
struct Told(Status);

type Car<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    (
        &'a Position,
        &'a Rotation,
        &'a LinearVelocity,
        &'a AngularVelocity,
    ),
    (&'a VehicleState, &'a Wheels, &'a Turret),
    (&'a Health, &'a Parts, &'a Status),
    (&'a PrimaryState, &'a SecondaryState),
);

/// Says who predicts a car and whose input counts for it. Everybody else watches it, also those who
/// come later.
fn hand_to(mirror: &mut EntityCommands, car: Entity, driver: Option<(Entity, PeerId)>) {
    if let Some((link, id)) = driver {
        mirror.insert((
            Mirror {
                of: car,
                owner: Some(link),
            },
            PredictionTarget::to_clients(NetworkTarget::Single(id)),
            InterpolationTarget::to_clients(NetworkTarget::AllExceptSingle(id)),
            ControlledBy {
                owner: link,
                lifetime: Lifetime::Persistent,
            },
            ActionState::<DriveCmd>::default(),
        ));
    } else {
        // The mark of the driver goes together with its rule: without the rule everybody would get it.
        mirror
            .remove::<(
                ControlledBy,
                ControlledSend,
                ActionState<DriveCmd>,
                NativeBuffer<DriveCmd>,
            )>()
            .insert((
                Mirror {
                    of: car,
                    owner: None,
                },
                PredictionTarget::to_clients(NetworkTarget::None),
                InterpolationTarget::to_clients(NetworkTarget::All),
            ));
    }
}

/// Cars come, go and change hands.
///
/// A new driver has to get the car anew, because their game has built it as somebody else's. In all
/// other cases the mirror stays: a car that vanished and came back would be a hole in the race for
/// everybody who is looking at it.
fn presence(
    mut commands: Commands,
    lobby: Res<Lobby>,
    tick: Res<LocalTimeline>,
    links: Query<Ref<Accepted>>,
    cars: Query<Car>,
    mirrors: Query<(Entity, &Mirror), With<NetCar>>,
) {
    let mut known: HashMap<Entity, (Entity, Option<Entity>)> = HashMap::default();
    for (entity, mirror) in &mirrors {
        if cars.contains(mirror.of) {
            known.insert(mirror.of, (entity, mirror.owner));
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (car, vehicle, loadout, body, (state, _, turret), (health, parts, status), arms) in &cars {
        let driver = lobby.driver(vehicle.slot);
        let owner = driver.map(|(link, _)| link);
        // Whoever was let in after the last tick has not been sent anything yet.
        let knows_it =
            owner.is_some_and(|link| links.get(link).is_ok_and(|accepted| !accepted.is_added()));
        match known.get(&car) {
            Some((_, before)) if *before == owner => continue,
            Some((mirror, _)) if knows_it => commands.entity(*mirror).despawn(),
            Some((mirror, _)) => {
                hand_to(&mut commands.entity(*mirror), car, driver);
                continue;
            }
            None => {}
        }
        let (position, rotation, velocity, spin) = body;
        let mut mirror = commands.spawn((
            Name::new(format!("Mirror of car {}", vehicle.slot.0)),
            NetCar {
                slot: vehicle.slot,
                loadout: loadout.encode(),
            },
            NetPose::of(position, rotation, velocity, spin, turret, state),
            NetVitals::of(health, parts, status, tick.tick().0),
            NetArms::of(arms.0, arms.1),
            Told(*status),
            Replicate::to_clients(NetworkTarget::All),
        ));
        hand_to(&mut mirror, car, driver);
    }
}

type Reflection<'a> = (
    &'a Mirror,
    &'a mut NetPose,
    &'a mut NetVitals,
    &'a mut NetArms,
    &'a mut Told,
);

/// The numbers follow. Only what really differs is written, because only what is written is sent.
fn state(cars: Query<Car>, mut mirrors: Query<Reflection>, tick: Res<LocalTimeline>) {
    for (mirror, mut pose, mut vitals, mut arms, mut told) in &mut mirrors {
        let Ok((_, _, _, body, (state, _, turret), (health, parts, status), weapons)) =
            cars.get(mirror.of)
        else {
            continue;
        };
        let (position, rotation, velocity, spin) = body;
        pose.set_if_neq(NetPose::of(
            position, rotation, velocity, spin, turret, state,
        ));
        run_down(&mut told.0, TICK);
        let now = NetVitals::of(health, parts, status, tick.tick().0);
        if status_differs(&told.0, status) || !vitals.same_damage(&now) {
            told.0 = *status;
            *vitals = now;
        }
        arms.set_if_neq(NetArms::of(weapons.0, weapons.1));
    }
}

/// Tells everybody how the others' motors and wheels turn. Their own they know better.
fn motions(
    tick: Res<LocalTimeline>,
    cars: Query<(&Vehicle, &VehicleState, &Wheels)>,
    mut links: Query<(&Accepted, &Traffic, &mut MessageSender<Motions>)>,
    lobby: Res<Lobby>,
) {
    let tick = tick.tick().0;
    if !tick.is_multiple_of(MOTION_TICKS) || cars.is_empty() {
        return;
    }
    let all: Vec<_> = cars
        .iter()
        .map(|(vehicle, state, wheels)| {
            let count = vehicle.spec().wheels.len();
            (vehicle.slot, NetMotion::of(state, wheels, count))
        })
        .collect();
    let bytes: usize = all.iter().map(|(_, motion)| motion.0.len()).sum();
    for (accepted, traffic, mut link) in &mut links {
        // The wheels go on as they did until the next one.
        if !traffic.has_room_for(bytes) {
            continue;
        }
        let own = lobby.member(accepted.peer).and_then(|m| m.slot);
        let cars = all.iter().filter(|(slot, _)| Some(*slot) != own);
        link.send::<FastChannel>(Motions {
            tick,
            cars: cars.cloned().collect(),
        });
    }
}

/// Where a driver sees the others: as far in the past as their interpolation says, but one tick
/// less, because shots are fired before the tick has moved anybody.
fn view_delay(
    mut commands: Commands,
    links: Query<&InterpolationDelay>,
    mirrors: Query<&Mirror, With<NetCar>>,
    mut cars: Query<(Entity, Option<&mut ViewDelay>), With<Vehicle>>,
) {
    for mirror in &mirrors {
        let Ok((car, current)) = cars.get_mut(mirror.of) else {
            continue;
        };
        let seconds = mirror
            .owner
            .and_then(|link| links.get(link).ok())
            .map_or(0.0, |delay| {
                let ticks = delay.delay.tick_diff() as f32 + delay.delay.overstep().to_f32();
                ((ticks - 1.0) * TICK).max(0.0)
            });
        match current {
            Some(mut delay) => delay.0 = seconds,
            None if mirror.owner.is_some() => {
                commands.entity(car).insert(ViewDelay(seconds));
            }
            None => {}
        }
    }
}

/// Everything network goes when the server closes.
fn clear(mut commands: Commands, mirrors: Query<Entity, With<Mirror>>) {
    for mirror in &mirrors {
        commands.entity(mirror).despawn();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        FixedPostUpdate,
        (
            presence.in_set(Publish::Presence),
            (state, motions).in_set(Publish::State),
        ),
    )
    .add_systems(
        FixedUpdate,
        view_delay.in_set(SimSet::Input).run_if(super::serving),
    )
    .add_systems(
        PostUpdate,
        clear
            .run_if(not(super::serving))
            .run_if(any_with_component::<Mirror>),
    );
}
