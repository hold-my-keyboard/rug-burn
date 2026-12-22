//! Shells, missiles, saws, mines, puddles and sentries: made from what the server says about them.

use super::Show;
use super::connect::Session;
use super::joined;
use crate::protocol::components::*;
use crate::session::replaying;
use avian3d::interpolation::NoTransformEasing;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::{SENTRY_HALF, SENTRY_MASS, sentry_collider};
use core_sim::layers::sentry_layers;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// Our own shots start where the muzzle flash was and not where the server's news about them would
/// put them. They fall back to the time of everything else within this many seconds of flight, so
/// that they hit when the bang comes.
const CATCH_UP: f32 = 0.6;
/// Further ahead than this nothing is guessed.
const FURTHEST_GUESS: f32 = 0.3;
/// How fast a trailer that was pushed glides to its new place: the share of the way per second.
const GLIDE: f32 = 14.0;

fn build_shots(
    mut commands: Commands,
    shots: Query<(Entity, &NetShot, &NetFlight), Without<Projectile>>,
) {
    for (entity, net, flight) in &shots {
        commands.entity(entity).insert((
            net.0,
            Transform::from_translation(flight.position).with_rotation(flight.rotation),
            LinearVelocity(flight.velocity),
            MatchEntity,
        ));
    }
}

/// Seconds between the picture of everybody else and our own car.
pub(super) fn view_delay(local: &LocalTimeline, view: &InterpolationTimeline) -> f32 {
    if !view.is_synced() {
        return 0.0;
    }
    let ticks = (local.tick() - view.now().tick()) as f32 - view.overstep().to_f32();
    (ticks * TICK).clamp(0.0, 1.0)
}

fn fly(
    local: Res<LocalTimeline>,
    view: Res<InterpolationTimeline>,
    session: Option<Res<Session>>,
    mut shots: Query<(
        Ref<NetShot>,
        &NetFlight,
        &mut Projectile,
        &mut Transform,
        &mut LinearVelocity,
    )>,
) {
    let ours = session.and_then(|s| s.slot());
    let delay = view_delay(&local, &view).min(FURTHEST_GUESS);
    for (net, flight, mut projectile, mut transform, mut velocity) in &mut shots {
        if net.is_changed() {
            *projectile = net.0;
        }
        let ahead = if Some(projectile.owner) == ours {
            delay * (1.0 - projectile.age / CATCH_UP).max(0.0)
        } else {
            0.0
        };
        transform.translation = flight.position + flight.velocity * ahead;
        transform.rotation = flight.rotation;
        velocity.0 = flight.velocity;
    }
}

fn build_places(
    mut commands: Commands,
    patches: Query<(Entity, &NetPatch, &NetPlace), Without<GroundPatch>>,
    sentries: Query<(Entity, &NetSentry, &NetFlight), Without<Sentry>>,
) {
    for (entity, net, place) in &patches {
        let at = Transform::from_translation(place.position).with_rotation(place.rotation);
        commands.entity(entity).insert((net.0, at, MatchEntity));
    }
    for (entity, net, stands) in &sentries {
        commands.entity(entity).insert((
            net.sentry(),
            net.health(),
            Transform::from_translation(stands.position).with_rotation(stands.rotation),
            Position(stands.position),
            Rotation(stands.rotation),
            NoTransformEasing,
            trailer_body(),
            MatchEntity,
        ));
    }
}

/// Our car bumps into a trailer and feels its mass, but only the server moves it, like other
/// people's cars.
fn trailer_body() -> impl Bundle {
    (
        RigidBody::Dynamic,
        sentry_collider(),
        sentry_layers(),
        Mass(SENTRY_MASS),
        CenterOfMass(Vec3::Y * SENTRY_HALF.y * 0.5),
        NoAutoMass,
        NoAutoCenterOfMass,
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        CustomPositionIntegration,
        CustomVelocityIntegration,
    )
}

type Trailer<'a> = (
    &'a NetFlight,
    &'a mut Position,
    &'a mut Rotation,
    &'a mut LinearVelocity,
    &'a mut AngularVelocity,
    &'a mut Transform,
);

/// Trailers stand where the server has them. The news about a push come after a long silence, so
/// they glide there.
fn place_trailers(time: Res<Time<Virtual>>, mut trailers: Query<Trailer, With<Sentry>>) {
    let share = 1.0 - (-GLIDE * time.delta_secs()).exp();
    for (net, mut position, mut rotation, mut velocity, mut spin, mut transform) in &mut trailers {
        // What our car did to it when they met.
        velocity.set_if_neq(LinearVelocity::ZERO);
        spin.set_if_neq(AngularVelocity::ZERO);
        if position.0 == net.position && rotation.0 == net.rotation {
            continue;
        }
        let there = position.0.distance(net.position) < 0.01
            && rotation.0.angle_between(net.rotation) < 0.005;
        if there {
            (position.0, rotation.0) = (net.position, net.rotation);
        } else {
            position.0 = position.0.lerp(net.position, share);
            rotation.0 = rotation.0.slerp(net.rotation, share);
        }
        (transform.translation, transform.rotation) = (position.0, rotation.0);
    }
}

fn follow(
    mut patches: Query<(&NetPatch, &mut GroundPatch), Changed<NetPatch>>,
    mut sentries: Query<(&NetSentry, &mut Sentry, &mut Health), Changed<NetSentry>>,
) {
    for (net, mut patch) in &mut patches {
        *patch = net.0;
    }
    for (net, mut sentry, mut health) in &mut sentries {
        *sentry = net.sentry();
        *health = net.health();
    }
}

/// What the server does not repeat, because it only runs.
fn run_clocks(mut shots: Query<&mut Projectile>, mut patches: Query<&mut GroundPatch>) {
    for mut shot in &mut shots {
        shot.age += TICK;
        if shot.fuse > 0.0 {
            shot.fuse = (shot.fuse - TICK).max(f32::EPSILON);
        }
    }
    for mut patch in &mut patches {
        patch.time_left = (patch.time_left - TICK).max(0.0);
        if patch.burning > 0.0 {
            patch.burning = (patch.burning - TICK).max(f32::EPSILON);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            (build_shots, build_places).in_set(Show::Build),
            (fly, follow, place_trailers).in_set(Show::Follow),
        ),
    )
    .add_systems(
        FixedUpdate,
        run_clocks
            .in_set(SimSet::Projectiles)
            .run_if(joined)
            .run_if(not(replaying)),
    );
}
