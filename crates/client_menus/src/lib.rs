//! Loading screen, main menu, match setup, multiplayer lobby, settings, pause and results.
//!
//! * [`stage`] is the 3D scene behind all of them: toy cars in the bedroom and a slow camera.
//! * [`tour`] is where the cars of the title screen stand, and what the camera does while the song plays.
//! * [`rows`] are the lines that settings and match rules are made of.
//! * [`curtain`] covers the change from one scene to the next; closed, it is the loading screen.
//! * Every screen is one root entity that goes away with its state. Buttons write
//!   [`Go`](client_base::flow::Go) or change the page; nothing here changes the match by itself.

mod curtain;
mod home;
mod lobby;
mod pause;
mod results;
mod rows;
mod rules;
#[cfg(feature = "dev")]
mod samples;
mod settings;
mod setup;
mod stage;
mod tags;
mod tour;

use bevy::prelude::*;
use client_base::cli::Args;
use client_base::flow::{Curtain, Go};
use client_base::state::{AppState, MenuPage};

/// Goes straight to the page the command line names.
fn first_page(
    args: Res<Args>,
    curtain: Res<Curtain>,
    mut commands: Commands,
    mut done: Local<bool>,
    mut page: ResMut<NextState<MenuPage>>,
    mut go: MessageWriter<Go>,
) {
    let wanted = args.page.as_deref();
    let inside = wanted.and_then(settings::Page::named);
    let settings = wanted == Some("settings") || inside.is_some();
    // The settings do not open behind the closed curtain, whoever asks for them.
    if *done || (settings && !curtain.lets_see()) {
        return;
    }
    *done = true;
    if let Some(page) = inside {
        commands.insert_resource(settings::OpenPage(page));
    }
    match wanted {
        _ if settings => commands.trigger(settings::Open),
        Some("setup") => page.set(MenuPage::Setup),
        Some("lobby") => {
            go.write(Go::Lobby);
        }
        #[cfg(feature = "dev")]
        Some("room") => {
            commands.queue(samples::show_room);
            go.write(Go::Lobby);
        }
        #[cfg(feature = "dev")]
        Some("results") => {
            samples::show_results(
                client_base::flow::config_from(&args),
                &mut commands,
                &mut go,
            );
        }
        None | Some("home") => {}
        Some(other) => warn!("no menu page `{other}`"),
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((
        curtain::plugin,
        stage::plugin,
        home::plugin,
        lobby::plugin,
        pause::plugin,
        results::plugin,
        rows::plugin,
        rules::plugin,
        settings::plugin,
        setup::plugin,
        tags::plugin,
    ))
    .add_systems(Update, first_page.run_if(in_state(AppState::Menu)));
    #[cfg(feature = "dev")]
    app.add_plugins(samples::plugin);
}
