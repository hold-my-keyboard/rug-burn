//! Our own car: driven at once, checked against the server later, and put right without a jolt.
//!
//! The body of the car stays an ordinary Avian body that nothing on the network knows about.
//! [`NetPose`] is what lightyear compares. At the end of every tick the body is copied into it, and
//! when the server disagrees, it is copied back into the body and the ticks since then are run
//! again with the inputs of that time.
//!
//! [`picture`](super::picture) makes sure that nobody sees the jump.

use super::joined;
use super::picture::{Pose, Shown, TELEPORT};
use crate::protocol::input::{DriveCmd, allowed};
use crate::protocol::pose::NetPose;
use crate::session::replaying;
use avian3d::prelude::*;
use bevy::ecs::change_detection::Tick as ChangeTick;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::input::native::prelude::ActionState;
use lightyear::prelude::client::input::InputSystems;
use lightyear::prelude::*;

/// Only our own car is predicted, and nobody sends us the inputs of others.
pub(super) const ROLLBACK: RollbackPolicy = RollbackPolicy {
    state: RollbackMode::Check,
    input: RollbackMode::Disabled,
    max_rollback_ticks: 40,
};

/// What the driver asked for last. The game writes [`DriveInput`] whenever it likes; this keeps the
/// newest wish until the tick in which it is sent.
#[derive(Component, Debug, Default)]
pub(super) struct Wish {
    cmd: DriveCmd,
    /// When this module wrote [`DriveInput`]. Any other change is a new wish.
    written: Option<ChangeTick>,
}

impl Wish {
    fn listen(&mut self, input: &Mut<DriveInput>) {
        if self.written != Some(input.last_changed()) {
            self.cmd = DriveCmd::from(**input);
        }
    }
}

/// The own car has been put right by so many units. The picture does not show it at once; this is
/// for measuring.
#[derive(Message, Clone, Copy, Debug)]
pub struct Corrected {
    pub distance: f32,
}

fn write_action(mut cars: Query<(&mut DriveInput, &mut Wish, &mut ActionState<DriveCmd>)>) {
    for (input, mut wish, mut action) in &mut cars {
        wish.listen(&input);
        action.0 = wish.cmd;
    }
}

/// The car obeys what was sent for this tick, in a replay as well as the first time.
fn obey_action(
    state: Res<MatchState>,
    rollback: Option<Res<Rollback>>,
    mut cars: Query<(&mut DriveInput, &mut Wish, &ActionState<DriveCmd>)>,
) {
    for (mut input, mut wish, action) in &mut cars {
        if rollback.is_none() {
            wish.listen(&input);
        }
        *input = allowed(action.0.into(), state.phase);
        wish.written = Some(input.last_changed());
    }
}

type Body<'a> = (
    &'a mut Position,
    &'a mut Rotation,
    &'a mut LinearVelocity,
    &'a mut AngularVelocity,
    &'a mut Transform,
    &'a mut Turret,
    &'a mut VehicleState,
);

/// Where the car was before the ticks were run again.
#[derive(Component, Debug, Default)]
pub(super) struct BeforeReplay(Pose);

/// The server's word becomes the body. Runs before the lost ticks are run again.
fn restore_body(mut cars: Query<(&NetPose, Body, &mut Shown), With<Simulated>>) {
    for (pose, body, mut shown) in &mut cars {
        let (
            mut position,
            mut rotation,
            mut velocity,
            mut spin,
            mut transform,
            mut turret,
            mut state,
        ) = body;
        position.0 = pose.position;
        rotation.0 = pose.rotation;
        velocity.0 = pose.velocity;
        spin.0 = pose.spin;
        *turret = pose.turret;
        state.boost = pose.boost;
        state.heat = pose.heat;
        state.overheated = pose.overheated;
        (state.hop, state.leap) = (pose.hop, pose.leap);
        shown.set_body(Pose::new(pose.position, pose.rotation));
        transform.translation = pose.position;
        transform.rotation = pose.rotation;
    }
}

/// The body becomes what the server's word will be compared with.
fn record_body(
    mut cars: Query<
        (
            &mut NetPose,
            &Position,
            &Rotation,
            &LinearVelocity,
            &AngularVelocity,
            &Turret,
            &VehicleState,
        ),
        (With<Simulated>, With<Predicted>),
    >,
) {
    for (mut pose, position, rotation, velocity, spin, turret, state) in &mut cars {
        pose.set_if_neq(NetPose::of(
            position, rotation, velocity, spin, turret, state,
        ));
    }
}

fn before_replay(mut cars: Query<(&Position, &Rotation, &mut BeforeReplay)>) {
    for (position, rotation, mut before) in &mut cars {
        before.0 = Pose::new(position.0, rotation.0);
    }
}

fn after_replay(
    mut cars: Query<(&Position, &Rotation, &BeforeReplay, &mut Shown)>,
    mut corrected: MessageWriter<Corrected>,
) {
    for (position, rotation, before, mut shown) in &mut cars {
        let after = Pose::new(position.0, rotation.0);
        shown.hide(before.0, after);
        let distance = before.0.position.distance(after.position);
        if distance < TELEPORT {
            corrected.write(Corrected { distance });
        }
    }
}

/// What the replays did to eyes and ears is thrown away: the player has seen and heard it already.
#[derive(Resource, Default)]
struct Aside(Messages<core_sim::fx::FxCue>);

fn hush(mut aside: ResMut<Aside>, mut cues: ResMut<Messages<core_sim::fx::FxCue>>) {
    std::mem::swap(&mut aside.0, &mut cues);
}

fn speak_again(mut aside: ResMut<Aside>, mut cues: ResMut<Messages<core_sim::fx::FxCue>>) {
    std::mem::swap(&mut aside.0, &mut cues);
    aside.0.clear();
}

pub(super) fn plugin(app: &mut App) {
    // Parts of the car that the server does not send to its driver. After a correction they start
    // from what they were at that time.
    app.local_rollback::<VehicleState>();
    app.local_rollback::<Wheels>();
    app.local_rollback::<PrimaryState>();
    app.add_message::<Corrected>()
        .init_resource::<Aside>()
        .add_systems(
            PreUpdate,
            (
                (before_replay, hush)
                    .after(RollbackSystems::Check)
                    .before(RollbackSystems::Prepare),
                restore_body
                    .after(RollbackSystems::Prepare)
                    .before(RollbackSystems::Rollback),
                (after_replay, speak_again)
                    .after(RollbackSystems::Rollback)
                    .before(RollbackSystems::EndRollback),
            )
                .run_if(replaying),
        )
        .add_systems(
            FixedPreUpdate,
            write_action
                .after(InputSystems::WriteClientInputs)
                .before(InputSystems::BufferClientInputs)
                .run_if(joined)
                .run_if(not(replaying)),
        )
        .add_systems(
            FixedUpdate,
            obey_action
                .after(SimSet::Input)
                .before(SimSet::Status)
                .run_if(joined),
        )
        .add_systems(
            FixedPostUpdate,
            record_body
                .after(SimPostSet::Cleanup)
                .before(PredictionSystems::UpdateHistory),
        );
}
