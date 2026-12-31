//! The change from one screen to the next.
//!
//! `flow` decides when the curtain moves and what happens while it is closed; `menus::curtain` draws
//! it. Without an interface (`--no-ui`) or in a scripted run there is no curtain and every change
//! happens at once. The menu and the lobby share one scene, so nothing closes between them.

use super::{Curtain, Go, Playing, begin};
use bevy::app::AppExit;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::flow::CurtainStage as Stage;
use client_base::state::{AppState, MatchView, PauseState};
use client_ui::{Toast, UiModal};
use net_sync::NetStatus;

/// Seconds to close and to open.
const CLOSE: f32 = 0.34;
const OPEN: f32 = 0.42;
/// Frames the new screen gets behind the closed curtain before it opens: enough for its first
/// layout, its first lighting samples and the hitch of spawning it.
const SETTLE_FRAMES: u32 = 12;

/// Moves the curtain and changes the state once it is closed.
fn advance(world: &mut World, requests: &mut SystemState<MessageReader<Go>>) {
    let wanted = requests
        .get(world)
        .ok()
        .and_then(|mut messages| messages.read().last().cloned())
        .filter(|go| may_go(world, go));
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.05);
    if wanted.is_none() && world.resource::<Curtain>().stage == Stage::Open {
        return;
    }
    let mut curtain = world.resource::<Curtain>().clone();
    if let Some(go) = wanted {
        if curtain.drawn && !same_scene(world, &go) {
            curtain.leaving = false;
            curtain.stage = Stage::Closing(go);
        } else {
            enter(world, &go);
        }
    }
    let mut entered = None;
    curtain.stage = match curtain.stage {
        Stage::Open => Stage::Open,
        Stage::Closing(go) => {
            curtain.cover = (curtain.cover + dt / CLOSE).min(1.0);
            if curtain.cover >= 1.0 {
                entered = Some(go);
                Stage::Closed { frames: 0 }
            } else {
                Stage::Closing(go)
            }
        }
        Stage::Closed { frames } if frames < SETTLE_FRAMES || !curtain.holds.is_empty() => {
            Stage::Closed { frames: frames + 1 }
        }
        Stage::Closed { .. } => {
            curtain.leaving = true;
            Stage::Opening
        }
        Stage::Opening => {
            curtain.cover = (curtain.cover - dt / OPEN).max(0.0);
            if curtain.cover <= 0.0 {
                Stage::Open
            } else {
                Stage::Opening
            }
        }
    };
    world.insert_resource(curtain);
    if let Some(go) = entered {
        enter(world, &go);
    }
}

/// This computer cannot run a match of its own while it is in somebody's lobby.
fn may_go(world: &mut World, go: &Go) -> bool {
    let connected = *world.resource::<NetStatus>() != NetStatus::Offline;
    if connected && matches!(go, Go::TestDrive | Go::Match(_)) {
        if let Some(mut toasts) = world.get_resource_mut::<Messages<Toast>>() {
            toasts.write(Toast::error("Not while the others are waiting"));
        }
        return false;
    }
    true
}

/// Both screens stand in front of the same picture.
fn same_scene(world: &World, go: &Go) -> bool {
    let now = *world.resource::<State<AppState>>().get();
    matches!(
        (now, go),
        (AppState::Menu | AppState::Lobby, Go::Menu | Go::Lobby)
    )
}

/// What lies on top of the old screen goes with it: the pause and every open question. "Leave the
/// lobby?" makes no sense any more once the host has started the match.
fn clear_the_table(world: &mut World) {
    if let Some(mut pause) = world.get_resource_mut::<NextState<PauseState>>() {
        pause.set_if_different(PauseState::Running);
    }
    let questions: Vec<Entity> = world
        .query_filtered::<Entity, With<UiModal>>()
        .iter(world)
        .collect();
    for dialog in questions {
        world.despawn(dialog);
    }
}

/// The change itself.
fn enter(world: &mut World, go: &Go) {
    clear_the_table(world);
    let (waiting, playing) = match world.resource::<NetStatus>() {
        NetStatus::Lobby { .. } => (true, false),
        NetStatus::InMatch { .. } => (false, true),
        _ => (false, false),
    };
    let in_garage = *world.resource::<State<AppState>>().get() == AppState::Garage;
    let next = match go {
        // Somebody who changes the car while the others wait comes back to them.
        Go::Menu if waiting && in_garage => AppState::Lobby,
        Go::Menu => AppState::Menu,
        Go::Garage => AppState::Garage,
        Go::Lobby => AppState::Lobby,
        Go::Match(config) => return begin(world, Playing::Solo(config.clone())),
        Go::TestDrive => return begin(world, Playing::TestDrive),
        Go::NetMatch if playing => return begin(world, Playing::Online),
        // The line broke while the curtain was closing, or the host called the match off: there is
        // nothing to go into any more, and the lobby says why.
        Go::NetMatch => AppState::Lobby,
        Go::Results => {
            if let Some(mut view) = world.get_resource_mut::<NextState<MatchView>>() {
                view.set_if_different(MatchView::Results);
            }
            return;
        }
        Go::Quit => {
            world.write_message(AppExit::Success);
            return;
        }
    };
    world
        .resource_mut::<NextState<AppState>>()
        .set_if_different(next);
}

pub(super) fn plugin(app: &mut App) {
    let args = app.world().resource::<Args>();
    let drawn = !args.no_ui && !args.scripted();
    // The game starts behind it: the loading screen is the closed curtain.
    let curtain = Curtain {
        drawn,
        cover: if drawn { 1.0 } else { 0.0 },
        ..default()
    };
    app.insert_resource(curtain)
        .add_systems(PostUpdate, advance);
}
