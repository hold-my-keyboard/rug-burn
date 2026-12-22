//! The rules of a match: which mode, how long, how many cars, how good the bots are.

use crate::vehicle::MAX_SLOTS;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum GameMode {
    /// Everyone against everyone. Most wrecks wins.
    #[default]
    Deathmatch,
    /// Two teams, shared score.
    TeamDemolition,
    /// Hold the zone. It moves around the furniture.
    KingOfTheDresser,
    /// Laps around the room with weapons hot.
    RaceToKill,
}

impl GameMode {
    pub const ALL: [Self; 4] = [
        Self::Deathmatch,
        Self::TeamDemolition,
        Self::KingOfTheDresser,
        Self::RaceToKill,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Deathmatch => "Deathmatch",
            Self::TeamDemolition => "Team Demolition",
            Self::KingOfTheDresser => "King of the Dresser",
            Self::RaceToKill => "Race-to-Kill",
        }
    }

    /// True for the mode that is always played in two teams. King of the Dresser can be played in
    /// teams as well, so for a running match ask [`MatchConfig::has_teams`].
    pub fn has_teams(self) -> bool {
        self == Self::TeamDemolition
    }

    /// Whether [`MatchConfig::teams`] does anything in this mode, for the setup screen.
    pub fn teams_are_optional(self) -> bool {
        self == Self::KingOfTheDresser
    }

    /// What [`MatchConfig::score_limit`] counts. Empty for a race, which is won at the line.
    pub fn score_label(self) -> &'static str {
        match self {
            Self::Deathmatch | Self::TeamDemolition => "Wrecks",
            Self::KingOfTheDresser => "Seconds",
            Self::RaceToKill => "",
        }
    }

    /// One line for the setup screen: how the match is won.
    pub fn rules(self) -> &'static str {
        match self {
            Self::Deathmatch => "Most wrecks wins. A tie at the buzzer goes to sudden death.",
            Self::TeamDemolition => {
                "Two teams, one score. Every wreck counts double in the last minute."
            }
            Self::KingOfTheDresser => {
                "Hold the moving zone alone to score. Contested ground scores nothing."
            }
            Self::RaceToKill => {
                "First across the line wins. Weapons unlock after 8 seconds, a wreck refuels your boost."
            }
        }
    }
}

/// How good the bots are.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize,
)]
pub enum BotSkill {
    Rookie,
    #[default]
    Regular,
    Veteran,
    Nightmare,
}

impl BotSkill {
    pub const ALL: [Self; 4] = [Self::Rookie, Self::Regular, Self::Veteran, Self::Nightmare];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rookie => "Rookie",
            Self::Regular => "Regular",
            Self::Veteran => "Veteran",
            Self::Nightmare => "Nightmare",
        }
    }
}

/// Race-to-Kill: share of the usual damage. The road is the opponent, guns only cost time.
const RACE_DAMAGE: f32 = 0.5;

/// Rules of a match, chosen in the menu or by the server.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
pub struct MatchConfig {
    pub mode: GameMode,
    /// Humans plus bots, at most [`MAX_SLOTS`].
    pub combatants: u8,
    pub skill: BotSkill,
    /// Time limit. A race ends earlier, a little while after the winner is home.
    pub minutes: f32,
    /// Wrecks, team wrecks or zone seconds that end the match. 0 = play the full time.
    /// [`MatchConfig::for_mode`] has a fitting number for every mode.
    pub score_limit: u32,
    /// Race-to-Kill only.
    pub laps: u8,
    /// Team mates can hurt each other. Wrecking one costs the team a point.
    pub friendly_fire: bool,
    /// The same seed and the same inputs give the same match.
    pub seed: u64,
    /// King of the Dresser in two teams (the zone scores for a team that holds it alone).
    /// Team Demolition is always a team game and ignores this; the other modes never are.
    #[serde(default)]
    pub teams: bool,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            mode: GameMode::Deathmatch,
            combatants: MAX_SLOTS as u8,
            skill: BotSkill::Regular,
            minutes: 6.0,
            score_limit: 20,
            laps: 3,
            friendly_fire: false,
            seed: 64,
            teams: false,
        }
    }
}

impl MatchConfig {
    /// Length, limit and laps that make a good match of this mode.
    pub fn for_mode(mode: GameMode) -> Self {
        let base = Self {
            mode,
            ..Self::default()
        };
        match mode {
            GameMode::Deathmatch => base,
            // Enough that most matches go into the last minute, where wrecks count double.
            GameMode::TeamDemolition => Self {
                score_limit: 50,
                ..base
            },
            GameMode::KingOfTheDresser => base.with_teams(false),
            // Only a safety net for slow fields: a race is over soon after the winner is home.
            GameMode::RaceToKill => Self {
                minutes: 8.0,
                score_limit: 0,
                ..base
            },
        }
    }

    /// The same rules with or without teams, where the mode leaves the choice. Six cars that take
    /// turns hold a zone for longer than a single one ever could, so they play for more seconds.
    pub fn with_teams(self, teams: bool) -> Self {
        if !self.mode.teams_are_optional() {
            return self;
        }
        Self {
            teams,
            score_limit: if teams { 120 } else { 60 },
            ..self
        }
    }

    /// Whether this match is played in two teams.
    pub fn has_teams(&self) -> bool {
        self.mode.has_teams() || (self.mode.teams_are_optional() && self.teams)
    }

    /// Share of its usual damage that a hit between cars does under these rules.
    pub fn damage_share(&self) -> f32 {
        match self.mode {
            GameMode::RaceToKill => RACE_DAMAGE,
            _ => 1.0,
        }
    }

    /// Seconds on the clock when the green light shows.
    pub fn time_limit(&self) -> f32 {
        self.minutes * 60.0
    }

    /// Long enough that the last minute is worth announcing (and paying double for).
    pub fn has_last_minute(&self) -> bool {
        self.time_limit() >= 90.0
    }

    /// The same rules with every number brought into a range the match code can work with. The
    /// server runs every configuration it receives through this.
    pub fn normalized(mut self) -> Self {
        self.combatants = self.combatants.clamp(1, MAX_SLOTS as u8);
        self.minutes = if self.minutes.is_finite() {
            self.minutes.clamp(0.25, 60.0)
        } else {
            Self::default().minutes
        };
        self.laps = self.laps.clamp(1, 20);
        self.teams = self.teams && self.mode.teams_are_optional();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_its_own_sensible_rules() {
        for mode in GameMode::ALL {
            let config = MatchConfig::for_mode(mode);
            assert_eq!(config.mode, mode);
            assert!(config.minutes >= 4.0 && config.laps >= 1);
            assert!(!mode.rules().is_empty() && !mode.label().is_empty());
        }
        assert!(MatchConfig::for_mode(GameMode::TeamDemolition).has_teams());
        assert!(!MatchConfig::for_mode(GameMode::Deathmatch).has_teams());
    }

    #[test]
    fn guns_only_disturb_a_race() {
        for mode in GameMode::ALL {
            let share = MatchConfig::for_mode(mode).damage_share();
            assert_eq!(share < 1.0, mode == GameMode::RaceToKill, "{mode:?}");
            assert!(share > 0.3, "still worth a shot");
        }
    }

    #[test]
    fn only_king_can_switch_teams_on() {
        let king = MatchConfig {
            mode: GameMode::KingOfTheDresser,
            teams: true,
            ..default()
        };
        assert!(king.has_teams() && king.normalized().has_teams());
        let race = MatchConfig {
            mode: GameMode::RaceToKill,
            teams: true,
            ..default()
        };
        assert!(!race.has_teams() && !race.clone().normalized().teams);
        assert_eq!(race.clone().with_teams(false), race);
        let alone = MatchConfig::for_mode(GameMode::KingOfTheDresser);
        let together = alone.clone().with_teams(true);
        assert!(together.has_teams() && together.score_limit > alone.score_limit);
        assert_eq!(together.with_teams(false), alone);
    }

    #[test]
    fn nonsense_numbers_are_brought_into_range() {
        let wild = MatchConfig {
            combatants: 99,
            minutes: f32::NAN,
            laps: 0,
            ..default()
        }
        .normalized();
        assert_eq!(wild.combatants as usize, MAX_SLOTS);
        assert!(wild.minutes > 1.0 && wild.laps == 1);
        let tiny = MatchConfig {
            combatants: 0,
            minutes: -3.0,
            ..default()
        }
        .normalized();
        assert_eq!(tiny.combatants, 1);
        assert!(tiny.minutes >= 0.25);
    }
}
