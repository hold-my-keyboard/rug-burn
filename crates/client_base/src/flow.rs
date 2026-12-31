//! Going from screen to screen: what to ask for, and how far it is. The systems that do it are in the game itself.

use crate::cli::Args;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Asks for another screen.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Go {
    /// The main menu. Ends whatever is running and leaves the server. From the garage it goes back
    /// to the lobby if that is where the player came from.
    Menu,
    Garage,
    /// The page for hosting and joining network games.
    Lobby,
    /// An offline match with these rules. Also starts the next one from the results screen.
    Match(MatchConfig),
    /// Alone in the arena with the current [`PlayerBuild`](client_base::prefs::PlayerBuild), without an
    /// end. Leaving it goes back to the garage.
    TestDrive,
    /// Into the match the server is running.
    NetMatch,
    /// From the finished match to the podium.
    Results,
    /// Out of the game.
    Quit,
}

/// The rules the command line picked for the next match.
pub fn config_from(args: &Args) -> MatchConfig {
    with_command_line(&MatchConfig::default(), args)
}

/// These rules, changed by what the command line says about them. Another mode brings its own length
/// and limit.
pub fn with_command_line(rules: &MatchConfig, args: &Args) -> MatchConfig {
    let mode = args.mode.unwrap_or(rules.mode);
    let usual = if mode == rules.mode {
        rules.clone()
    } else {
        MatchConfig::for_mode(mode)
    };
    MatchConfig {
        skill: args.skill.unwrap_or(rules.skill),
        combatants: args.combatants.unwrap_or(rules.combatants),
        seed: args.seed.unwrap_or(rules.seed),
        minutes: args.minutes.unwrap_or(usual.minutes),
        ..usual
    }
}

/// Where the curtain is on its way. `flow` moves it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CurtainStage {
    #[default]
    Open,
    Closing(Go),
    Closed {
        frames: u32,
    },
    Opening,
}

/// How far the screen is covered.
#[derive(Resource, Clone, Debug, Default)]
pub struct Curtain {
    /// 0 = open, 1 = closed.
    pub cover: f32,
    /// It is on its way out: the bands leave on the other side than they came from.
    pub leaving: bool,
    pub stage: CurtainStage,
    /// Whether it is there at all.
    pub drawn: bool,
    /// Reasons to stay closed, by who asked. A screen that needs time to build can hold it.
    pub holds: Vec<&'static str>,
}

impl Curtain {
    /// Nothing is moving: buttons may be pressed.
    pub fn is_open(&self) -> bool {
        self.stage == CurtainStage::Open
    }

    /// It closes on the way back to the menu.
    pub fn goes_home(&self) -> bool {
        matches!(self.stage, CurtainStage::Closing(Go::Menu | Go::Lobby))
    }

    /// Enough of the screen can be seen for something to happen on it.
    pub fn lets_see(&self) -> bool {
        self.cover <= 0.5
    }

    /// Keeps the curtain closed until [`release`](Self::release) with the same name.
    pub fn hold(&mut self, who: &'static str) {
        if !self.holds.contains(&who) {
            self.holds.push(who);
        }
    }

    pub fn is_held_by(&self, who: &'static str) -> bool {
        self.holds.contains(&who)
    }

    pub fn release(&mut self, who: &'static str) {
        self.holds.retain(|h| *h != who);
    }

    /// Starts closed and opens: the end of the loading screen.
    pub fn open_from_closed(&mut self) {
        if self.drawn {
            self.cover = 1.0;
            self.stage = CurtainStage::Closed { frames: 0 };
        }
    }
}

/// How far loading is, for the loading screen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadProgress {
    /// 0 to 1 over everything.
    pub done: f32,
    /// What is being worked on, for people: "Unfolding the rug".
    pub task: &'static str,
    /// The parts of it that are ready and all of them, where there are many.
    pub parts: Option<(usize, usize)>,
    /// This start makes things that the next one finds on the disk, and it takes its time.
    pub fresh: bool,
}

impl LoadProgress {
    /// "Mixing the paint, 120 of 310".
    pub fn line(&self) -> String {
        match self.parts {
            Some((ready, all)) => format!("{}, {ready} of {all}", self.task),
            None => self.task.to_owned(),
        }
    }
}

/// What kind of match is running, and how to start the same one again.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum Playing {
    #[default]
    Nothing,
    /// Offline against bots.
    Solo(MatchConfig),
    /// Alone in the room with the build from the garage.
    TestDrive,
    /// The server decides.
    Online,
}

impl Playing {
    /// This computer runs the simulation, so pausing can stop it.
    pub fn is_offline(&self) -> bool {
        !matches!(self, Self::Online)
    }
}
