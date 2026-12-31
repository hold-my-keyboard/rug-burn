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

use bevy::prelude::*;
use client_base::state::AppState;
use render_rt::prelude::KeepQuiet;

pub use client_base::flow::{Curtain, Go, LoadProgress, Playing, config_from, with_command_line};
pub use session::begin;

pub fn plugin(app: &mut App) {
    app.init_state::<AppState>()
        .add_sub_state::<client_base::state::MenuPage>()
        .add_sub_state::<client_base::state::MatchView>()
        .add_sub_state::<client_base::state::PauseState>()
        .add_sub_state::<client_base::state::LoadPhase>()
        // So that tests can ask the running game where it is.
        .register_type_state::<AppState>()
        .register_type_state::<client_base::state::MenuPage>()
        .register_type_state::<client_base::state::MatchView>()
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
