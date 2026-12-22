//! Bad lines, made on purpose.

use bevy::prelude::*;
use lightyear::prelude::*;
use std::time::Duration;

/// A bad line on purpose, for tests and for trying out how the game feels on one. Each value counts
/// for both directions together where it is a time.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct NetConditions {
    /// Added to the round trip.
    pub round_trip: Duration,
    /// How much a packet may be early or late.
    pub jitter: Duration,
    /// Share of the packets that get lost, 0..1.
    pub loss: f32,
}

impl NetConditions {
    /// `GAME_NET_CONDITIONS=60,5,2` adds 60 ms to the round trip, 5 ms of jitter and 2 % loss. Give it
    /// to both sides.
    pub(crate) fn from_env() -> Self {
        let text = std::env::var("GAME_NET_CONDITIONS").unwrap_or_default();
        let mut numbers = text.split(',').map(|n| n.trim().parse::<f32>());
        let mut next = || match numbers.next() {
            Some(Ok(n)) if n.is_finite() => n.max(0.0),
            _ => 0.0,
        };
        Self {
            round_trip: Duration::from_secs_f32(next() / 1000.0),
            jitter: Duration::from_secs_f32(next() / 1000.0),
            loss: (next() / 100.0).min(1.0),
        }
    }

    /// One end of the line. Both ends hold packets back when they arrive, so each takes half.
    pub(crate) fn one_way(self) -> Option<RecvLinkConditioner> {
        (self != Self::default()).then(|| {
            RecvLinkConditioner::new(
                LinkConditionerConfig::default()
                    .with_incoming_latency(self.round_trip / 2)
                    .with_incoming_jitter(self.jitter)
                    .with_fixed_loss(self.loss),
            )
        })
    }
}

/// The server's end of the line to every player.
fn condition_new_links(
    link: On<Add<LinkOf>>,
    conditions: Res<NetConditions>,
    mut links: Query<&mut Link>,
) {
    if let (Some(conditioner), Ok(mut link)) = (conditions.one_way(), links.get_mut(link.entity)) {
        link.recv.conditioner = Some(conditioner);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.insert_resource(NetConditions::from_env())
        .add_observer(condition_new_links);
}
