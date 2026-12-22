//! Which screen the game is on.
//!
//! To go somewhere else write a [`Go`](crate::flow::Go) message instead of setting the state: it
//! closes the curtain first, so nobody sees one scene being swapped for another.

use bevy::prelude::*;

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
pub enum AppState {
    /// Generating or loading textures and models.
    #[default]
    Loading,
    Menu,
    Garage,
    /// Hosting or joining a network game.
    Lobby,
    /// Driving, and the results afterwards; see [`MatchView`].
    Match,
    /// One model on a turntable, for developers.
    Viewer,
    /// Every widget of the interface kit on one screen, for developers.
    UiKit,
}

/// The pages of [`AppState::Menu`].
#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
#[source(AppState = AppState::Menu)]
pub enum MenuPage {
    #[default]
    Home,
    /// Choosing the rules of an offline match.
    Setup,
}

/// The two halves of [`AppState::Match`].
#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
#[source(AppState = AppState::Match)]
pub enum MatchView {
    /// From the countdown to a moment after the final whistle.
    #[default]
    Driving,
    /// The podium. The match and its vehicles are gone; the numbers are in the match report.
    Results,
}

/// Whether the game is paused. Exists only while in a match. Offline the simulation stands still;
/// in a network game only the menu is open.
#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
#[source(AppState = AppState::Match)]
pub enum PauseState {
    #[default]
    Running,
    Paused,
}

/// The steps of [`AppState::Loading`].
#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
#[source(AppState = AppState::Loading)]
pub enum LoadPhase {
    /// The loading screen gets into the window. Nobody begins a long job before: the shaders are
    /// compiled by the same threads, and the window stays black until its own have had their turn.
    #[default]
    Window,
    /// Textures, models and the room are being made or read. Ask for yours in
    /// `OnEnter(LoadPhase::Assets)`.
    Assets,
    /// One of everything is drawn behind the loading screen, so that its shaders are compiled
    /// before the first match. Spawn yours in `OnEnter(LoadPhase::WarmUp)` around
    /// [`WARM_UP_SPOT`] with a [`WarmUpEntity`]; they are removed by themselves.
    WarmUp,
}

/// The camera looks at this point during [`LoadPhase::WarmUp`].
pub const WARM_UP_SPOT: Vec3 = Vec3::new(10.0, 8.0, 6.0);

/// Goes away at the end of [`LoadPhase::WarmUp`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct WarmUpEntity;
