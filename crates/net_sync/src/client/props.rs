//! Loose toys, breakable things and pickup pads.
//!
//! A toy that nobody touches is where the server left it. One that our own car has pushed lives in
//! *our time*: it flies off at once, and what the server says later about that moment puts it right.
//! All others live in the *server's time*, a little in the past, together with the cars that push
//! them.

use super::connect::{Closing, ServerLink, Session};
use super::picture::{Pose, Shown, write};
use super::toy::{Moment, Toy, later, pose_of};
use super::{Show, joined};
use crate::protocol::messages::WorldDelta;
use crate::protocol::props::{PadState, PropNews, decode};
use crate::session::replaying;
use avian3d::interpolation::NoTransformEasing;
use avian3d::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::arena::PropHome;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// Ticks for which a toy stays in our time after the last touch. Longer than any round trip.
const OURS: u32 = 60;
/// What is this close to the truth is right. Units and radians.
const CLOSE: f32 = 0.2;
const CLOSE_TURN: f32 = 0.05;
/// Slower than this, a toy does not take others along into our time.
const PUSHES: f32 = 1.0;

/// The body of a toy. Breakable things that never move have no velocity.
type Body<'a> = (
    &'a mut Position,
    &'a mut Rotation,
    Option<&'a mut LinearVelocity>,
    Option<&'a mut AngularVelocity>,
    &'a mut Transform,
);

type BodyItem<'w, 's> = (
    Mut<'w, Position>,
    Mut<'w, Rotation>,
    Option<Mut<'w, LinearVelocity>>,
    Option<Mut<'w, AngularVelocity>>,
    Mut<'s, Transform>,
);

fn moment(body: &BodyItem) -> Moment {
    Moment {
        pose: Pose::new(body.0.0, body.1.0),
        velocity: body.2.as_ref().map_or(Vec3::ZERO, |v| v.0),
        spin: body.3.as_ref().map_or(Vec3::ZERO, |s| s.0),
    }
}

fn put(body: &mut BodyItem, now: Moment) {
    body.0.0 = now.pose.position;
    body.1.0 = now.pose.rotation;
    if let Some(velocity) = &mut body.2 {
        velocity.0 = now.velocity;
    }
    if let Some(spin) = &mut body.3 {
        spin.0 = now.spin;
    }
    write(&mut body.4, now.pose);
}

fn is_close(a: Pose, b: Pose) -> bool {
    a.position.distance(b.position) < CLOSE && a.rotation.angle_between(b.rotation) < CLOSE_TURN
}

/// Everybody begins with a tidy room and hears at once what is not in its place.
fn adopt(
    mut commands: Commands,
    mut props: Query<(Entity, Body, Option<&mut PropHome>), (With<PropId>, Without<Toy>)>,
) {
    for (entity, mut body, home) in &mut props {
        let mut pose = moment(&body).pose;
        if let Some(mut home) = home {
            pose = Pose::new(home.position, home.rotation);
            home.returns_in = 0.0;
        }
        put(
            &mut body,
            Moment {
                pose,
                ..Moment::default()
            },
        );
        commands.entity(entity).insert((
            Toy {
                truth: pose,
                settled: true,
                ..default()
            },
            Shown::at(pose),
            NoTransformEasing,
        ));
    }
}

fn let_go(mut commands: Commands, toys: Query<Entity, With<Toy>>) {
    for toy in &toys {
        commands
            .entity(toy)
            .remove::<(Toy, Shown, NoTransformEasing, Simulated)>();
    }
}

#[derive(Resource, Default)]
struct PadNews(Vec<PadState>);

/// What the server has said about the room and nobody has read yet. On a bad line some of it overtakes the
/// welcome, and lightyear keeps a message for one frame only.
#[derive(Resource, Default)]
struct Mail(Vec<WorldDelta>);

fn collect(
    visit: Res<Session>,
    mut links: Query<&mut MessageReceiver<WorldDelta>, (With<ServerLink>, Without<Closing>)>,
    mut mail: ResMut<Mail>,
) {
    // Nothing is left from the last server.
    if visit.is_added() {
        mail.0.clear();
    }
    for mut link in &mut links {
        mail.0.extend(link.receive());
    }
}

fn receive(
    mut mail: ResMut<Mail>,
    mut toys: Query<(Entity, &PropId, &mut Toy)>,
    mut pads: ResMut<PadNews>,
) {
    if mail.0.is_empty() {
        return;
    }
    let messages = std::mem::take(&mut mail.0);
    let index: HashMap<PropId, Entity> = toys.iter().map(|(e, id, _)| (*id, e)).collect();
    for message in messages {
        // Damaged messages are skipped.
        let Ok(delta) = decode(&message.bytes) else {
            continue;
        };
        pads.0.extend(delta.pads);
        for (id, news) in delta.props {
            if let Some(entity) = index.get(&id)
                && let Ok((.., mut toy)) = toys.get_mut(*entity)
            {
                toy.hear(delta.tick, news);
            }
        }
    }
}

/// Whatever our own car touches or holds comes into our time, and what those things touch as well.
fn touch(
    tick: Res<LocalTimeline>,
    collisions: Collisions,
    cars: Query<(Entity, &VehicleState), (With<Simulated>, With<Vehicle>)>,
    mut toys: Query<(&PropId, &mut Toy, &Shown, &LinearVelocity)>,
) {
    let Ok((car, state)) = cars.single() else {
        return;
    };
    let now = tick.tick().0;
    if let Cargo::Prop(held) = state.tool.cargo
        && let Some((_, mut toy, shown, _)) = toys.iter_mut().find(|(id, ..)| **id == held)
    {
        toy.touch(now, shown.body());
    }
    for pair in collisions.iter().filter(|pair| pair.is_touching()) {
        let (Some(a), Some(b)) = (pair.body1, pair.body2) else {
            continue;
        };
        for (pusher, pushed) in [(a, b), (b, a)] {
            let pushes = pusher == car
                || toys.get(pusher).is_ok_and(|(_, toy, _, velocity)| {
                    toy.is_ours() && velocity.length_squared() > PUSHES * PUSHES
                });
            if pushes && let Ok((_, mut toy, shown, _)) = toys.get_mut(pushed) {
                toy.touch(now, shown.body());
            }
        }
    }
}

/// The tools of a loader move what this app simulates. In our time that is the toy on our own fork
/// or claw; all others wait for the server.
fn take_in_hand(mut commands: Commands, toys: Query<(Entity, &Toy, Has<Simulated>)>) {
    for (entity, toy, in_hand) in &toys {
        match (toy.is_ours(), in_hand) {
            (true, false) => {
                commands.entity(entity).insert(Simulated);
            }
            (false, true) => {
                commands.entity(entity).remove::<Simulated>();
            }
            _ => {}
        }
    }
}

fn remember(
    tick: Res<LocalTimeline>,
    mut toys: Query<(
        &mut Toy,
        &Position,
        &Rotation,
        &LinearVelocity,
        &AngularVelocity,
    )>,
) {
    let now = tick.tick().0;
    for (mut toy, position, rotation, velocity, spin) in &mut toys {
        if toy.is_ours() {
            let moment = Moment {
                pose: Pose::new(position.0, rotation.0),
                velocity: velocity.0,
                spin: spin.0,
            };
            toy.remember(now, moment);
        }
    }
}

fn before_replay(mut toys: Query<(&mut Toy, Body), Without<Sleeping>>) {
    for (mut toy, body) in &mut toys {
        toy.before_replay = Some(moment(&body));
    }
}

/// Toys of our time go back to where they were, like our car.
fn turn_back(tick: Res<LocalTimeline>, mut toys: Query<(&mut Toy, Body, &mut Shown)>) {
    let tick = tick.tick().0;
    for (mut toy, mut body, mut shown) in &mut toys {
        if !toy.is_ours() {
            continue;
        }
        if toy.before_replay.is_none() {
            toy.before_replay = Some(moment(&body));
        }
        if let Some(then) = toy.then(tick) {
            put(&mut body, then);
            shown.set_body(then.pose);
        }
    }
}

/// A replay only concerns our time. For the others nothing has happened.
fn after_replay(mut toys: Query<(&mut Toy, Body, &mut Shown)>) {
    for (mut toy, mut body, mut shown) in &mut toys {
        let Some(before) = toy.before_replay.take() else {
            continue;
        };
        if toy.is_ours() {
            shown.hide(before.pose, moment(&body).pose);
        } else {
            put(&mut body, before);
            shown.reset(before.pose);
        }
    }
}

type Known<'a> = (
    &'a mut Toy,
    Body<'a>,
    &'a mut Shown,
    Option<&'a mut PropHome>,
);

/// Puts right what the server saw differently in our time, and lets the rest follow the server.
fn follow(
    time: Res<Time<Virtual>>,
    local: Res<LocalTimeline>,
    view: Res<InterpolationTimeline>,
    mut toys: Query<Known>,
) {
    let now = local.tick().0;
    let (tick, part) = (view.now().tick().0, view.overstep().to_f32());
    let dt = time.delta_secs();
    for (mut toy, mut body, mut shown, home) in &mut toys {
        if toy
            .touched
            .is_some_and(|t| later(now, t.wrapping_add(OURS)))
        {
            toy.touched = None;
            toy.trail.clear();
            toy.settled = false;
        }
        if toy.is_ours() {
            put_right(&mut toy, &mut body, &mut shown);
        } else {
            let was = moment(&body);
            match toy.follow(tick, part) {
                Some(now) if now.velocity != Vec3::ZERO => {
                    put(&mut body, now);
                    let picture = shown.glide(now.pose, now.velocity, now.spin, dt);
                    write(&mut body.4, picture);
                    toy.settled = false;
                }
                Some(now) => {
                    // Afterwards it is left alone, or it would never fall asleep.
                    if !toy.settled || !is_close(was.pose, now.pose) {
                        put(&mut body, now);
                        shown.shift(was.pose, now.pose);
                        toy.settled = true;
                    }
                }
                None => shown.reset(toy.truth),
            }
        }
        if let Some(mut home) = home {
            let away = if toy.gone { f32::MAX } else { 0.0 };
            if home.returns_in != away {
                home.returns_in = away;
            }
        }
    }
}

/// Compares what the server says about a tick with where the toy was in our time at that tick.
fn put_right(toy: &mut Toy, body: &mut BodyItem, shown: &mut Shown) {
    // The news stay in the list: soon the toy may have to follow them again.
    let fresh: Vec<_> = toy
        .news
        .iter()
        .filter(|(tick, _)| later(*tick, toy.compared))
        .copied()
        .collect();
    for (tick, news) in fresh {
        toy.compared = tick;
        toy.gone = news == PropNews::Gone;
        let (PropNews::Moving(said) | PropNews::Resting(said)) = news else {
            continue;
        };
        toy.truth = pose_of(&said);
        let known = toy
            .trail
            .front()
            .is_some_and(|(first, _)| !later(*first, tick));
        let (true, Some(then)) = (known, toy.then(tick)) else {
            continue;
        };
        let way = pose_of(&said).since(then.pose);
        if is_close(pose_of(&said), then.pose) {
            continue;
        }
        let was = moment(body);
        let untouched_since = toy.touched.is_none_or(|t| !later(t, tick));
        let mut now = Moment {
            pose: was.pose.moved_by(way),
            ..was
        };
        if untouched_since {
            if matches!(news, PropNews::Resting(_)) {
                now = Moment {
                    pose: pose_of(&said),
                    ..Moment::default()
                };
            } else {
                now.velocity += said.velocity - then.velocity;
            }
        }
        put(body, now);
        shown.shift(was.pose, now.pose);
        for (t, moment) in &mut toy.trail {
            if !later(tick, *t) {
                moment.pose = moment.pose.moved_by(way);
            }
        }
    }
}

fn pads(mut news: ResMut<PadNews>, mut pads: Query<&mut Pickup>) {
    for said in news.0.drain(..) {
        for mut pad in &mut pads {
            if pad.pad == said.pad {
                pad.cooldown = said.cooldown;
            }
        }
    }
}

/// Counts down to almost nothing. The last step is the server's.
fn refill(mut pads: Query<&mut Pickup>) {
    for mut pad in &mut pads {
        if pad.cooldown > 0.0 {
            pad.cooldown = (pad.cooldown - TICK).max(0.01);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<PadNews>()
        .init_resource::<Mail>()
        // The news about the mess in the room may come in one packet with the welcome.
        .add_systems(
            PreUpdate,
            (
                collect.run_if(resource_exists::<Session>),
                (adopt, receive).chain().run_if(joined),
            )
                .chain()
                .after(super::Converse),
        )
        .add_systems(
            PreUpdate,
            (
                before_replay
                    .after(RollbackSystems::Check)
                    .before(RollbackSystems::Prepare),
                turn_back
                    .after(RollbackSystems::Prepare)
                    .before(RollbackSystems::Rollback),
                after_replay
                    .after(RollbackSystems::Rollback)
                    .before(RollbackSystems::EndRollback),
            )
                .run_if(replaying),
        )
        .add_systems(
            Update,
            (
                (follow, pads).in_set(Show::Follow),
                let_go.run_if(not(joined)),
            ),
        )
        .add_systems(
            FixedPostUpdate,
            (touch, take_in_hand, remember)
                .chain()
                .after(SimPostSet::Cleanup)
                .run_if(joined),
        )
        .add_systems(
            FixedUpdate,
            refill
                .in_set(SimSet::Hazards)
                .run_if(joined)
                .run_if(not(replaying)),
        );
}
