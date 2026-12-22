//! Sends [`FxCue`]s to everybody. What changes the story must arrive; sparks may get lost.

use super::handshake::Accepted;
use super::{Publish, serving};
use crate::protocol::cues::{encode_batches, is_important};
use crate::protocol::messages::*;
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// Cues of the ticks since the last packet.
#[derive(Resource, Default)]
struct Outbox {
    must_arrive: Vec<CueBatch>,
    may_get_lost: Vec<CueBatch>,
}

/// Runs at the end of a tick, so that every cue is stamped with the tick it belongs to.
fn collect(
    cues: Res<Messages<FxCue>>,
    mut cursor: Local<MessageCursor<FxCue>>,
    tick: Res<LocalTimeline>,
    mut outbox: ResMut<Outbox>,
) {
    let tick = tick.tick().0;
    let (important, sparks): (Vec<&FxCue>, Vec<&FxCue>) =
        cursor.read(&cues).partition(|cue| is_important(cue));
    let batch = |bytes| CueBatch { tick, bytes };
    outbox
        .must_arrive
        .extend(encode_batches(&important).map(batch));
    outbox
        .may_get_lost
        .extend(encode_batches(&sparks).map(batch));
}

fn send(
    mut outbox: ResMut<Outbox>,
    mut links: Query<&mut MessageSender<CueBatch>, With<Accepted>>,
) {
    let Outbox {
        must_arrive,
        may_get_lost,
    } = std::mem::take(&mut *outbox);
    for mut link in &mut links {
        for batch in &must_arrive {
            link.send::<ReliableCueChannel>(batch.clone());
        }
        for batch in &may_get_lost {
            link.send::<FastChannel>(batch.clone());
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Outbox>()
        .add_systems(FixedPostUpdate, collect.in_set(Publish::State))
        .add_systems(
            PostUpdate,
            send.before(MessageSystems::Send).run_if(serving),
        );
}
