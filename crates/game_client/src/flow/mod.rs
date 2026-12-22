//! Moves between screens and starts matches.
//!
//! [`Go`] is the one way to get anywhere: menu buttons, the garage, the pause screen and the network
//! all write it. The [`Curtain`] closes, the state changes behind it, and it opens again once the
//! new screen has drawn a few frames.

mod by_command;
mod curtain;
mod loading;
mod online;
mod session;
mod shaders;
#[cfg(test)]
mod tests;

use crate::cli::Args;
use crate::state::AppState;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::KeepQuiet;

pub use curtain::Curtain;
pub use loading::LoadProgress;
pub use session::{Playing, begin};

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
    /// Alone in the arena with the current [`PlayerBuild`](crate::prefs::PlayerBuild), without an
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
fn with_command_line(rules: &MatchConfig, args: &Args) -> MatchConfig {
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

pub fn plugin(app: &mut App) {
    app.init_state::<AppState>()
        .add_sub_state::<crate::state::MenuPage>()
        .add_sub_state::<crate::state::MatchView>()
        .add_sub_state::<crate::state::PauseState>()
        .add_sub_state::<crate::state::LoadPhase>()
        // So that tests can ask the running game where it is.
        .register_type_state::<AppState>()
        .register_type_state::<crate::state::MenuPage>()
        .register_type_state::<crate::state::MatchView>()
        .add_message::<Go>()
        // Whatever is still worked on in the background leaves the processor to the match.
        .add_systems(OnEnter(AppState::Match), |mut commands: Commands| {
            commands.insert_resource(KeepQuiet);
        })
        .add_systems(OnExit(AppState::Match), |mut commands: Commands| {
            commands.remove_resource::<KeepQuiet>();
        })
        .add_plugins((
            by_command::plugin,
            curtain::plugin,
            loading::plugin,
            online::plugin,
            session::plugin,
            shaders::plugin,
        ));
}
