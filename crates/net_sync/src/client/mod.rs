//! The side that joins somebody else's match.
//!
//! The server's entities arrive with the compact components of [`protocol`](crate::protocol). The
//! modules in here turn them into the components, resources and cues that an offline match has, so
//! that the rest of the game does not know the difference:
//!
//! * [`connect`]: knocking, introducing ourselves, the lobby, leaving.
//! * [`cars`]: a full vehicle for every car, and everybody else's movement.
//! * [`picture`]: corrections that nobody sees.
//! * [`predict`]: our own car, driven at once and corrected when the server disagrees.
//! * [`seats`]: seats, scores, the match and its clocks.
//! * [`things`]: shells, mines, puddles and sentries.
//! * [`props`]: loose toys and pickup pads. What is known about one of them is in [`toy`].
//! * [`cues`]: sparks, bangs and announcements, at the right moment and only once.
//! * [`meter`]: ping, rollbacks and traffic for the overlay.

mod cars;
pub mod connect;
mod cues;
mod meter;
mod picture;
mod predict;
mod props;
mod seats;
mod things;
mod toy;

pub use connect::{ServerLink, Session};
pub use predict::Corrected;

use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// Where this app puts what the server says, in `Update`, right after lightyear has worked out what
/// everybody else looks like in this frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Show {
    /// Things appear.
    Build,
    /// Their numbers follow.
    Follow,
}

/// In `PreUpdate`: hears whether we are in. Whoever reads other messages in that schedule does so
/// afterwards, or the first ones are lost: they may come together with the welcome, and lightyear
/// forgets them at the end of the frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Converse;

pub struct ClientPlugin;

impl Plugin for ClientPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (Show::Build, Show::Follow)
                .chain()
                .after(InterpolationSystems::All)
                .run_if(joined),
        )
        // An autopilot at this computer decides once per tick, not again in every replay.
        .configure_sets(FixedUpdate, bot_ai::BotSet.run_if(not(crate::replaying)))
        .add_plugins((
            connect::plugin,
            picture::plugin,
            cars::plugin,
            predict::plugin,
            seats::plugin,
            things::plugin,
            props::plugin,
            cues::plugin,
            meter::plugin,
        ));
    }
}

/// Run condition: this app shows a match that another one runs.
pub fn joined(role: Res<SimRole>) -> bool {
    *role == SimRole::Client
}
