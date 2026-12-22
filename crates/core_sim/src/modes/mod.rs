//! Matches: who plays, what counts, when it ends.
//!
//! [`state`] has everything the rest of the game sees. The systems run on the authority, in one
//! chain before and one after the physics step, and go through the seats in slot order, so that the
//! same seed and the same inputs give the same match.

mod awards;
mod book;
mod builds;
mod config;
mod course;
mod flow;
mod ground;
mod king;
mod names;
mod race;
mod rescue;
mod results;
mod roster;
mod spawn;
mod state;
mod stats;
mod tracking;
mod wrecks;

pub use awards::{Award, AwardKind};
pub use config::{BotSkill, GameMode, MatchConfig};
pub use course::{Course, Place};
pub use king::is_inside;
pub use results::{MatchResults, SeatResult};
pub use state::{
    Combatant, EndMatch, Ghost, JoinMatch, LeaveMatch, LocalPlayer, MatchEntity, MatchPhase,
    MatchState, RespawnTimer, Score, Seat, SeatAssigned, StartMatch, TEAM_COLORS, TEAM_NAMES,
};
pub use stats::{SeatStats, WeaponTally};

use crate::schedule::{SimPostSet, SimSet, is_authority, sim_active};
use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<MatchConfig>()
        .init_resource::<MatchState>()
        .init_resource::<MatchResults>()
        .init_resource::<book::Ledger>()
        .add_message::<StartMatch>()
        .add_message::<EndMatch>()
        .add_message::<JoinMatch>()
        .add_message::<LeaveMatch>()
        .add_message::<SeatAssigned>()
        .register_type::<Combatant>()
        .register_type::<Score>()
        .register_type::<SeatStats>()
        .register_type::<RespawnTimer>()
        .register_type::<LocalPlayer>()
        .register_type::<Ghost>()
        .register_type::<MatchEntity>()
        .register_type::<MatchState>()
        .register_type::<MatchConfig>()
        .register_type::<MatchResults>()
        .add_systems(
            FixedUpdate,
            (
                (
                    flow::end_match,
                    flow::start_match,
                    crate::arena::reset,
                    roster::change_seats,
                    flow::run_clock,
                    king::move_zone,
                    rescue::put_back,
                    spawn::place_cars,
                )
                    .chain()
                    .in_set(SimSet::Flow)
                    .run_if(is_authority),
                (race::release_finishers, flow::hold_cars)
                    .chain()
                    .after(SimSet::Input)
                    .before(SimSet::Status)
                    .run_if(sim_active),
            ),
        )
        .add_systems(
            FixedPostUpdate,
            (
                rescue::watch_cars.in_set(SimPostSet::Death),
                (
                    wrecks::read_cues,
                    race::follow_racers,
                    king::pay_zone,
                    tracking::track_cars,
                    flow::rank_seats,
                    flow::judge,
                    results::publish,
                )
                    .chain()
                    .in_set(SimPostSet::Scoring),
            )
                .run_if(is_authority),
        );
}
