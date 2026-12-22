//! The network side of everything that is not a car: the seats, the match itself, and what flies
//! and lies around.

use super::Publish;
use super::mirror::Mirror;
use crate::protocol::components::*;
use avian3d::prelude::*;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// The clocks run on the clients too. The state is sent anyway once in this many ticks, so that a
/// client that missed something is never wrong for long.
const REFRESH_TICKS: u32 = 120;
/// Flying things are sent every this many ticks: 15 times a second. In between they fly straight.
const FLIGHT_TICKS: u32 = 4;
/// A trailer that somebody pushed this far, or turned this far (in radians), is news.
const PUSHED: f32 = 0.05;
const TURNED: f32 = 0.02;

/// Despawns the mirrors of what is gone and returns what already has one.
fn sweep<'a>(
    commands: &mut Commands,
    mirrors: impl Iterator<Item = (Entity, &'a Mirror)>,
    alive: impl Fn(Entity) -> bool,
) -> HashSet<Entity> {
    let mut known = HashSet::default();
    for (entity, mirror) in mirrors {
        if alive(mirror.of) {
            known.insert(mirror.of);
        } else {
            commands.entity(entity).despawn();
        }
    }
    known
}

fn mirror(of: Entity) -> impl Bundle {
    (
        Mirror { of, owner: None },
        Replicate::to_clients(NetworkTarget::All),
    )
}

/// For what is shown at the same moment as the other cars.
fn watched(of: Entity) -> impl Bundle {
    (
        mirror(of),
        InterpolationTarget::to_clients(NetworkTarget::All),
    )
}

type SeatView<'a> = (
    Entity,
    &'a Combatant,
    &'a Loadout,
    &'a Score,
    &'a RespawnTimer,
);

fn seat_of(combatant: &Combatant, loadout: &Loadout) -> NetSeat {
    NetSeat {
        combatant: combatant.clone(),
        loadout: loadout.encode(),
    }
}

fn seats_presence(
    mut commands: Commands,
    seats: Query<SeatView>,
    mirrors: Query<(Entity, &Mirror), With<NetSeat>>,
) {
    let known = sweep(&mut commands, mirrors.iter(), |e| seats.contains(e));
    for (seat, combatant, loadout, score, respawn) in &seats {
        if !known.contains(&seat) {
            commands.spawn((
                Name::new(format!("Mirror of seat {}", combatant.slot.0)),
                mirror(seat),
                seat_of(combatant, loadout),
                NetScore {
                    score: *score,
                    respawn: *respawn,
                },
            ));
        }
    }
}

fn seats_state(
    seats: Query<SeatView>,
    changed: Query<(), Or<(Changed<Combatant>, Changed<Loadout>)>>,
    mut mirrors: Query<(&Mirror, &mut NetSeat, &mut NetScore)>,
) {
    for (mirror, mut net, mut score) in &mut mirrors {
        let Ok((seat, combatant, loadout, now, respawn)) = seats.get(mirror.of) else {
            continue;
        };
        if changed.contains(seat) {
            net.set_if_neq(seat_of(combatant, loadout));
        }
        let next = NetScore {
            score: *now,
            respawn: *respawn,
        };
        if score.differs(&next) {
            *score = next;
        }
    }
}

/// The match as the clients know it, with its clocks running like theirs.
#[derive(Resource, Default)]
struct ToldMatch(MatchState);

fn match_state(
    mut commands: Commands,
    tick: Res<LocalTimeline>,
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    clock: Res<ArenaClock>,
    mut told: ResMut<ToldMatch>,
    mut mirrors: Query<&mut NetMatch>,
) {
    let now = || NetMatch {
        state: state.clone(),
        config: config.clone(),
        tick: tick.tick().0,
        arena_clock: clock.0,
    };
    let Ok(mut mirror) = mirrors.single_mut() else {
        told.0 = state.clone();
        commands.spawn((
            Name::new("Mirror of the match"),
            Mirror {
                of: Entity::PLACEHOLDER,
                owner: None,
            },
            now(),
            Replicate::to_clients(NetworkTarget::All),
        ));
        return;
    };
    told.0.advance(TICK);
    let drifted = (told.0.clock - state.clock).abs() > 0.05;
    if told.0.differs_beyond_time(&state)
        || drifted
        || mirror.config != *config
        || tick.tick().0.is_multiple_of(REFRESH_TICKS)
    {
        told.0 = state.clone();
        *mirror = now();
    }
}

type Shot<'a> = (
    Entity,
    &'a Projectile,
    &'a Transform,
    Option<&'a LinearVelocity>,
);

fn flight(transform: &Transform, velocity: Option<&LinearVelocity>) -> NetFlight {
    NetFlight {
        position: transform.translation,
        rotation: transform.rotation,
        velocity: velocity.map_or(Vec3::ZERO, |v| v.0),
    }
}

fn shots_presence(
    mut commands: Commands,
    shots: Query<Shot>,
    mirrors: Query<(Entity, &Mirror), With<NetShot>>,
) {
    let known = sweep(&mut commands, mirrors.iter(), |e| shots.contains(e));
    for (shot, projectile, transform, velocity) in &shots {
        if !known.contains(&shot) {
            commands.spawn((
                watched(shot),
                NetShot(*projectile),
                flight(transform, velocity),
            ));
        }
    }
}

fn shots_state(
    tick: Res<LocalTimeline>,
    shots: Query<Shot>,
    mut mirrors: Query<(Entity, &Mirror, &mut NetShot, &mut NetFlight)>,
) {
    for (entity, mirror, mut net, mut path) in &mut mirrors {
        let Ok((_, projectile, transform, velocity)) = shots.get(mirror.of) else {
            continue;
        };
        if net.differs(projectile) {
            net.0 = *projectile;
        }
        if (tick.tick().0 + entity.index_u32()).is_multiple_of(FLIGHT_TICKS) {
            path.set_if_neq(flight(transform, velocity));
        }
    }
}

fn place(transform: &Transform) -> NetPlace {
    NetPlace {
        position: transform.translation,
        rotation: transform.rotation,
    }
}

fn patches(
    mut commands: Commands,
    patches: Query<(Entity, &GroundPatch, &Transform)>,
    mut mirrors: Query<(Entity, &Mirror, &mut NetPatch)>,
) {
    let known = sweep(&mut commands, mirrors.iter().map(|(e, m, _)| (e, m)), |e| {
        patches.contains(e)
    });
    for (patch, ground, transform) in &patches {
        if !known.contains(&patch) {
            commands.spawn((watched(patch), NetPatch(*ground), place(transform)));
        }
    }
    for (_, mirror, mut net) in &mut mirrors {
        if let Ok((_, ground, _)) = patches.get(mirror.of) {
            // The clients let it dry out by themselves.
            net.bypass_change_detection().0.time_left -= TICK;
            if net.differs(ground) {
                net.0 = *ground;
            }
        }
    }
}

fn sentries(
    mut commands: Commands,
    tick: Res<LocalTimeline>,
    sentries: Query<(Entity, &Sentry, Option<&Health>, &Transform)>,
    mut mirrors: Query<(Entity, &Mirror, &mut NetSentry, &mut NetFlight)>,
) {
    let known = sweep(
        &mut commands,
        mirrors.iter().map(|(e, m, ..)| (e, m)),
        |e| sentries.contains(e),
    );
    let of = |sentry: &Sentry, health: Option<&Health>| {
        NetSentry::of(sentry, health.copied().unwrap_or(Health::full(1.0)))
    };
    for (entity, sentry, health, transform) in &sentries {
        if !known.contains(&entity) {
            commands.spawn((watched(entity), of(sentry, health), flight(transform, None)));
        }
    }
    let due = tick.tick().0.is_multiple_of(FLIGHT_TICKS);
    for (_, mirror, mut net, mut stands) in &mut mirrors {
        let Ok((_, sentry, health, transform)) = sentries.get(mirror.of) else {
            continue;
        };
        net.set_if_neq(of(sentry, health));
        let now = flight(transform, None);
        let moved = stands.position.distance(now.position) > PUSHED
            || stands.rotation.angle_between(now.rotation) > TURNED;
        if due && moved {
            *stands = now;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<ToldMatch>().add_systems(
        FixedPostUpdate,
        (
            (seats_presence, shots_presence).in_set(Publish::Presence),
            (seats_state, match_state, shots_state, patches, sentries).in_set(Publish::State),
        ),
    );
}
