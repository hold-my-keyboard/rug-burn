//! The music of the game by its purpose. The songs are files, see docs/notes/sounds.md.

/// A piece of music that goes on until it is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tune {
    Menu,
    GarageBuggy,
    GarageMuscle,
    GarageCrawler,
    GarageBigRig,
    GarageTank,
    GarageLoader,
    /// A match has a song in two halves that run in step. The calm one is the bare groove, for a match in
    /// which little happens...
    WreckCalm,
    /// ...and the hot one the whole band, in the middle of a fight.
    WreckHot,
    TeamsCalm,
    TeamsHot,
    KingCalm,
    KingHot,
    RaceCalm,
    RaceHot,
    /// The last minute and sudden death, whatever is played.
    LastMinute,
}

impl Tune {
    pub const ALL: [Self; 16] = [
        Self::Menu,
        Self::GarageBuggy,
        Self::GarageMuscle,
        Self::GarageCrawler,
        Self::GarageBigRig,
        Self::GarageTank,
        Self::GarageLoader,
        Self::WreckCalm,
        Self::WreckHot,
        Self::TeamsCalm,
        Self::TeamsHot,
        Self::KingCalm,
        Self::KingHot,
        Self::RaceCalm,
        Self::RaceHot,
        Self::LastMinute,
    ];

    /// Name of the song.
    pub fn name(self) -> &'static str {
        match self {
            Self::Menu => "music/menu",
            Self::GarageBuggy => "music/garage_buggy",
            Self::GarageMuscle => "music/garage_muscle",
            Self::GarageCrawler => "music/garage_crawler",
            Self::GarageBigRig => "music/garage_big_rig",
            Self::GarageTank => "music/garage_tank",
            Self::GarageLoader => "music/garage_loader",
            Self::WreckCalm => "music/deathmatch_calm",
            Self::WreckHot => "music/deathmatch_hot",
            Self::TeamsCalm => "music/teams_calm",
            Self::TeamsHot => "music/teams_hot",
            Self::KingCalm => "music/king_calm",
            Self::KingHot => "music/king_hot",
            Self::RaceCalm => "music/race_calm",
            Self::RaceHot => "music/race_hot",
            Self::LastMinute => "music/last_minute",
        }
    }

    /// The song that is played when there is none for this purpose alone: all ways to play share one.
    pub fn stand_in(self) -> Option<&'static str> {
        match self {
            Self::WreckCalm | Self::TeamsCalm | Self::KingCalm | Self::RaceCalm => {
                Some("music/match_calm")
            }
            Self::WreckHot | Self::TeamsHot | Self::KingHot | Self::RaceHot => {
                Some("music/match_hot")
            }
            _ => None,
        }
    }

    /// Average loudness in dB. In a fight the band plays as loud as the player's own motor. Blasts
    /// and the commentator push it aside for as long as they last.
    pub fn level(self) -> f32 {
        match self {
            Self::Menu => -17.0,
            Self::GarageBuggy
            | Self::GarageMuscle
            | Self::GarageCrawler
            | Self::GarageBigRig
            | Self::GarageTank
            | Self::GarageLoader => -20.0,
            Self::WreckCalm | Self::TeamsCalm | Self::KingCalm | Self::RaceCalm => -18.5,
            Self::WreckHot | Self::TeamsHot | Self::KingHot | Self::RaceHot => -16.5,
            Self::LastMinute => -15.5,
        }
    }
}
