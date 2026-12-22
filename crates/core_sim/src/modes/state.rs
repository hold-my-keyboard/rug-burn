//! What a match looks like from outside: phase and clock, the seats and their scores, and the
//! messages that start, change and end it.
//!
//! [`MatchState`], [`MatchConfig`] and every [`Combatant`] with its [`Score`] and [`RespawnTimer`] are
//! all a client needs to draw the whole HUD. Netcode replicates exactly these. The rest of the
//! book-keeping stays on the authority.

use super::book::SeatBook;
use super::config::{BotSkill, GameMode, MatchConfig};
use super::stats::SeatStats;
use crate::loadout::Loadout;
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Body colour of each team's cars, sRGB. Orange and blue stay apart for colour-blind players too.
pub const TEAM_COLORS: [[u8; 3]; 2] = [[236, 96, 20], [24, 120, 214]];
/// What the teams are called.
pub const TEAM_NAMES: [&str; 2] = ["Team Marmalade", "Team Blueberry"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum MatchPhase {
    /// Nothing running: menus and garage.
    #[default]
    Idle,
    /// Vehicles are in place, input is locked.
    Countdown,
    Live,
    /// Results on screen, input is locked. Lasts until [`EndMatch`] or the next [`StartMatch`].
    Over,
}

/// The state of the running match. One per app, replicated by netcode.
#[derive(Resource, Clone, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
pub struct MatchState {
    pub phase: MatchPhase,
    /// Seconds left: of the countdown, then of the match. Sudden death and the end of a race
    /// (`closing`) set it anew. Zero when idle or over.
    pub clock: f32,
    /// Seconds since the green light.
    pub elapsed: f32,
    /// Wrecks (Team Demolition) or zone seconds (King of the Dresser in teams) of each team.
    pub team_score: [u32; 2],
    /// Where the capture zone is: index into [`ArenaInfo::zones`](crate::arena::ArenaInfo::zones).
    pub zone: u8,
    /// Where it goes next. Worth showing from the moment of [`MatchState::zone_warning`].
    pub next_zone: u8,
    /// Seconds until the zone moves.
    pub zone_clock: f32,
    /// Who scores in the zone right now. In the team variant, the team mate who got there first.
    pub zone_owner: Option<SlotId>,
    /// The team that scores in the zone right now. Only in the team variant.
    pub zone_team: Option<u8>,
    /// Rivals stand in the zone together, so nobody scores.
    pub zone_contested: bool,
    /// Time ran out with the front runners level: the next one to pull ahead wins.
    pub sudden_death: bool,
    /// Race: the winner is home, `clock` is what is left for everybody else.
    pub closing: bool,
    pub winner: Option<SlotId>,
    pub winning_team: Option<u8>,
}

impl MatchState {
    /// The last stretch of a match, in seconds.
    pub const LAST_MINUTE: f32 = 60.0;
    /// The zone announces its move this many seconds ahead.
    pub const ZONE_WARNING: f32 = 8.0;
    /// Race-to-Kill: seconds after the green light until weapons work. The field spreads out first.
    pub const RACE_TRUCE: f32 = 8.0;

    /// Seconds until weapons work, for the HUD and for whoever pulls the trigger. 0 = they do. Only
    /// a race starts with a truce; before its green light this is the whole of it.
    pub fn weapons_locked_for(&self, config: &MatchConfig) -> f32 {
        if config.mode != GameMode::RaceToKill {
            return 0.0;
        }
        match self.phase {
            MatchPhase::Countdown => Self::RACE_TRUCE,
            MatchPhase::Live => (Self::RACE_TRUCE - self.elapsed).max(0.0),
            MatchPhase::Idle | MatchPhase::Over => 0.0,
        }
    }

    /// Points for one wreck right now. Team Demolition pays double in the last minute, so a team
    /// that is behind can still turn the match.
    pub fn wreck_value(&self, config: &MatchConfig) -> u32 {
        let late = self.phase == MatchPhase::Live
            && self.clock <= Self::LAST_MINUTE
            && config.has_last_minute();
        if config.mode == GameMode::TeamDemolition && late {
            2
        } else {
            1
        }
    }

    /// The capture zone is about to move.
    pub fn zone_warning(&self) -> bool {
        self.phase == MatchPhase::Live && self.zone_clock <= Self::ZONE_WARNING
    }

    /// Moves the clocks on by `dt` seconds. The authority does this every tick. A network client can
    /// do it between two updates, so that the state only has to be sent when
    /// [`MatchState::differs_beyond_time`] says so, and now and then to correct the clocks.
    pub fn advance(&mut self, dt: f32) {
        if matches!(self.phase, MatchPhase::Countdown | MatchPhase::Live) {
            self.clock = (self.clock - dt).max(0.0);
        }
        if self.phase == MatchPhase::Live {
            self.elapsed += dt;
            self.zone_clock = (self.zone_clock - dt).max(0.0);
        }
    }

    /// Whether anything except the running clocks is different.
    pub fn differs_beyond_time(&self, other: &Self) -> bool {
        let still = |state: &Self| Self {
            clock: 0.0,
            elapsed: 0.0,
            zone_clock: 0.0,
            ..state.clone()
        };
        still(self) != still(other)
    }
}

/// A seat in the match: one per human or bot, alive for the whole match. The vehicle comes and goes.
/// The entity also carries the seat's [`Loadout`].
#[derive(Component, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
#[require(Score, RespawnTimer, SeatStats, SeatBook)]
pub struct Combatant {
    pub slot: SlotId,
    pub name: String,
    /// 0 or 1. Only means something when [`MatchConfig::has_teams`]; elsewhere it just alternates.
    pub team: u8,
    pub bot: Option<BotSkill>,
}

impl Combatant {
    /// Whether `other` is on the same side. Always false in a match without teams.
    pub fn is_ally(&self, other: &Self, config: &MatchConfig) -> bool {
        config.has_teams() && self.slot != other.slot && self.team == other.team
    }
}

/// The seat of the person at this computer.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct LocalPlayer;

/// How a seat is doing. What counts towards winning depends on the mode, but the general fields are
/// kept in every mode, so one scoreboard fits all.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Score {
    /// Wrecks, or whole seconds held in the zone (King of the Dresser).
    pub points: u32,
    pub wrecks: u16,
    pub deaths: u16,
    pub assists: u16,
    /// Wrecks since the last time this seat was wrecked.
    pub streak: u8,
    pub best_streak: u8,
    /// Seconds spent scoring in the capture zone.
    pub zone_seconds: f32,
    /// Race: laps finished.
    pub lap: u8,
    /// Race: next gate to pass, index into
    /// [`ArenaInfo::checkpoints`](crate::arena::ArenaInfo::checkpoints).
    pub gate: u8,
    /// Race: seconds of the best lap, 0 = none yet.
    pub best_lap: f32,
    /// Race: [`MatchState::elapsed`] when the current lap began.
    pub lap_started: f32,
    /// Race: seconds behind the leader at the last gate this seat passed.
    pub gap: f32,
    /// Race: place at the finish line, 0 = still racing.
    pub finish: u8,
    /// Race: [`MatchState::elapsed`] at the finish line.
    pub finish_time: f32,
    /// Race: driving against the course.
    pub wrong_way: bool,
    /// Race position or leaderboard rank, 1 = first. No two seats share one.
    pub rank: u8,
}

/// Seconds until this seat gets a new vehicle. Only counts while it has none.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct RespawnTimer(pub f32);

/// A car that is out of the contest: a racer on the victory lap after the finish line. It touches
/// no other car, cannot be hurt, cannot shoot and picks nothing up. Every copy of the game puts this
/// on by itself from [`Score::finish`].
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct Ghost;

/// Tag for everything that belongs to the running match and goes away with it.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
pub struct MatchEntity;

/// Starts a match, replacing one that is running. `seats` are the humans (and any hand-picked bots)
/// and get the slots 0, 1, 2 and so on in this order; empty seats up to [`MatchConfig::combatants`]
/// are filled with bots driving hand-made builds.
#[derive(Message, Clone, Debug)]
pub struct StartMatch {
    pub config: MatchConfig,
    pub seats: Vec<Seat>,
}

/// Ends the match and clears the arena of vehicles.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct EndMatch;

/// A person (or a hand-picked bot) who wants a seat.
#[derive(Clone, Debug)]
pub struct Seat {
    pub name: String,
    pub loadout: Loadout,
    pub bot: Option<BotSkill>,
    /// Drives on this computer.
    pub local: bool,
}

/// A person arrives while a match is running. They take over the seat of the bot who is doing worst,
/// or get a new seat when no bot is left and there is room. The answer is a [`SeatAssigned`] with
/// the same `token`.
#[derive(Message, Clone, Debug)]
pub struct JoinMatch {
    /// Anything that lets the sender recognise the answer.
    pub token: u64,
    pub seat: Seat,
}

/// The answer to a [`JoinMatch`]: the seat the newcomer drives, or `None` when people hold all of
/// them or no match is running.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatAssigned {
    pub token: u64,
    pub slot: Option<SlotId>,
}

/// A person leaves a running match. A bot takes over the seat with its car and score.
#[derive(Message, Clone, Copy, Debug)]
pub struct LeaveMatch {
    pub slot: SlotId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_can_run_the_clocks_between_updates() {
        let sent = MatchState {
            phase: MatchPhase::Live,
            clock: 100.0,
            zone_clock: 10.0,
            ..default()
        };
        let mut shown = sent.clone();
        for _ in 0..60 {
            shown.advance(1.0 / 60.0);
        }
        assert!((shown.clock - 99.0).abs() < 1e-3 && (shown.elapsed - 1.0).abs() < 1e-3);
        assert!(!shown.differs_beyond_time(&sent));
        shown.zone_contested = true;
        assert!(shown.differs_beyond_time(&sent));
    }

    #[test]
    fn clocks_stand_still_outside_a_match() {
        let mut state = MatchState {
            phase: MatchPhase::Over,
            clock: 3.0,
            ..default()
        };
        state.advance(1.0);
        assert_eq!((state.clock, state.elapsed), (3.0, 0.0));
    }

    #[test]
    fn only_a_race_starts_with_a_truce() {
        let mut state = MatchState {
            phase: MatchPhase::Countdown,
            clock: 2.0,
            ..default()
        };
        let race = MatchConfig::for_mode(GameMode::RaceToKill);
        assert_eq!(state.weapons_locked_for(&race), MatchState::RACE_TRUCE);
        assert_eq!(state.weapons_locked_for(&MatchConfig::default()), 0.0);
        state.phase = MatchPhase::Live;
        state.elapsed = 3.0;
        assert_eq!(
            state.weapons_locked_for(&race),
            MatchState::RACE_TRUCE - 3.0
        );
        assert_eq!(state.weapons_locked_for(&MatchConfig::default()), 0.0);
        state.elapsed = MatchState::RACE_TRUCE + 1.0;
        assert_eq!(state.weapons_locked_for(&race), 0.0);
    }

    #[test]
    fn only_a_team_match_doubles_its_last_minute() {
        let mut state = MatchState {
            phase: MatchPhase::Live,
            clock: 59.0,
            ..default()
        };
        let teams = MatchConfig::for_mode(GameMode::TeamDemolition);
        assert_eq!(state.wreck_value(&teams), 2);
        assert_eq!(state.wreck_value(&MatchConfig::default()), 1);
        state.clock = 61.0;
        assert_eq!(state.wreck_value(&teams), 1);
        // In a match of one minute the whole match would be the last minute.
        state.clock = 30.0;
        let sprint = MatchConfig {
            minutes: 1.0,
            ..teams
        };
        assert_eq!(state.wreck_value(&sprint), 1);
    }
}
