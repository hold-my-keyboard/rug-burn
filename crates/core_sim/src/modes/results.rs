//! What is left of a match when it is over: the final ranking, everybody's numbers and the awards.
//! Plain data for the results screen, complete enough to outlive the seats it talks about.

use super::awards::{self, Award};
use super::config::{GameMode, MatchConfig};
use super::state::{Combatant, MatchPhase, MatchState, Score};
use super::stats::SeatStats;
use crate::loadout::Loadout;
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Written once by the authority, in the tick in which the match ends. Netcode sends it to the
/// clients as one message. Empty before that, and again after `EndMatch` or `StartMatch`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
pub struct MatchResults {
    pub mode: GameMode,
    pub has_teams: bool,
    pub team_score: [u32; 2],
    /// The winner of a match without teams.
    pub winner: Option<SlotId>,
    pub winning_team: Option<u8>,
    /// Decided after the clock had run out.
    pub sudden_death: bool,
    /// How long the match took.
    pub seconds: f32,
    /// Everybody, best first. In a team match by personal score; the teams have their own line.
    pub seats: Vec<SeatResult>,
    /// The most remarkable first, at most two for one seat.
    pub awards: Vec<Award>,
}

/// The end of the match as one seat saw it.
#[derive(Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
pub struct SeatResult {
    /// 1 = first.
    pub place: u8,
    pub slot: SlotId,
    pub name: String,
    pub team: u8,
    pub is_bot: bool,
    /// What they drove, for the podium.
    pub loadout: Loadout,
    pub score: Score,
    pub stats: SeatStats,
}

impl MatchResults {
    /// True while no match has ended.
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    pub fn seat(&self, slot: SlotId) -> Option<&SeatResult> {
        self.seats.iter().find(|s| s.slot == slot)
    }

    /// The three who go on the podium, best first. After a team match they are all from the team
    /// that won.
    pub fn podium(&self) -> Vec<&SeatResult> {
        self.seats
            .iter()
            .filter(|s| self.winning_team.is_none_or(|team| s.team == team))
            .take(3)
            .collect()
    }

    /// Awards of one seat.
    pub fn awards_of(&self, slot: SlotId) -> impl Iterator<Item = &Award> {
        self.awards.iter().filter(move |a| a.slot == slot)
    }
}

/// Writes everything down in the tick in which the match ends.
pub(super) fn publish(
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    mut results: ResMut<MatchResults>,
    seats: Query<(&Combatant, &Loadout, &Score, &SeatStats)>,
) {
    if state.phase != MatchPhase::Over || !results.is_empty() {
        return;
    }
    let mut ranking: Vec<SeatResult> = seats
        .iter()
        .map(|(seat, loadout, score, stats)| SeatResult {
            place: score.rank,
            slot: seat.slot,
            name: seat.name.clone(),
            team: seat.team,
            is_bot: seat.bot.is_some(),
            loadout: loadout.clone(),
            score: *score,
            stats: stats.clone(),
        })
        .collect();
    ranking.sort_by_key(|s| s.place);
    *results = MatchResults {
        mode: config.mode,
        has_teams: config.has_teams(),
        team_score: state.team_score,
        winner: state.winner,
        winning_team: state.winning_team,
        sudden_death: state.sudden_death,
        seconds: state.elapsed,
        seats: ranking,
        awards: Vec::new(),
    };
    results.awards = awards::hand_out(&results);
}
