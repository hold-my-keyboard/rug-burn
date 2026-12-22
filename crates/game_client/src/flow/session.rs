//! The match that is being played: starts it, ends it, pauses it.

use super::shaders::ShaderBacklog;
use super::{Curtain, Go};
use crate::cli::Args;
use crate::prefs::{PlayerBuild, Profile};
use crate::state::{AppState, MatchView, PauseState};
use crate::vehicles::VehicleAssets;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::SurfaceLibrary;

/// Seconds between the final whistle and the podium: time to see the last wreck fly.
const FINAL_MOMENT: f32 = 3.5;
/// A test drive ends by leaving it, or after this long.
const TEST_DRIVE_MINUTES: f32 = 60.0;
/// The curtain stays closed until the cars are in place and complete, but no longer than this many
/// seconds.
const LONGEST_WAIT: f32 = 10.0;
/// Frames in a row with nothing missing before that is believed: a car asks for its models a moment
/// after it has appeared.
const QUIET_FRAMES: u32 = 4;
/// The name under which this module holds the curtain.
const HOLD: &str = "match";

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

/// Goes into a match, or starts the next one if there is one already.
pub fn begin(world: &mut World, playing: Playing) {
    world.insert_resource(playing);
    if *world.resource::<State<AppState>>().get() == AppState::Match {
        world
            .resource_mut::<NextState<MatchView>>()
            .set_if_different(MatchView::Driving);
        if let Err(error) = world.run_system_cached(start) {
            error!("cannot start the match: {error}");
        }
    } else {
        world
            .resource_mut::<NextState<AppState>>()
            .set_if_different(AppState::Match);
    }
}

/// Fills in the player's seat. In a network game the server does all of this.
fn start(
    playing: Res<Playing>,
    profile: Res<Profile>,
    build: Res<PlayerBuild>,
    mut curtain: ResMut<Curtain>,
    mut state: ResMut<MatchState>,
    mut matches: MessageWriter<StartMatch>,
) {
    curtain.hold(HOLD);
    let config = match &*playing {
        Playing::Solo(config) => config.clone(),
        Playing::TestDrive => MatchConfig {
            mode: GameMode::Deathmatch,
            combatants: 1,
            score_limit: 0,
            minutes: TEST_DRIVE_MINUTES,
            ..default()
        },
        Playing::Nothing | Playing::Online => return,
    };
    // Whatever was played before does not count any more, so nobody takes it for the new match.
    *state = MatchState::default();
    matches.write(StartMatch {
        config,
        seats: vec![Seat {
            name: profile.name.clone(),
            loadout: build.0.clone(),
            bot: None,
            local: true,
        }],
    });
}

/// Lets go of the curtain once the match stands and everything in it can be drawn.
fn show_the_match(
    time: Res<Time<Real>>,
    state: Res<MatchState>,
    models: Res<VehicleAssets>,
    surfaces: Res<SurfaceLibrary>,
    shaders: Res<ShaderBacklog>,
    mut waited: Local<f32>,
    mut quiet: Local<u32>,
    mut curtain: ResMut<Curtain>,
) {
    if !curtain.is_held_by(HOLD) {
        (*waited, *quiet) = (0.0, 0);
        return;
    }
    *waited += time.delta_secs().min(0.1);
    let complete = state.phase != MatchPhase::Idle
        && models.progress().done()
        && surfaces.pending() == 0
        && shaders.waiting() == 0;
    *quiet = if complete { *quiet + 1 } else { 0 };
    if *quiet >= QUIET_FRAMES || *waited > LONGEST_WAIT {
        curtain.release(HOLD);
    }
}

/// The countdown of an offline match begins when somebody can see it, not behind the curtain.
fn wait_for_the_curtain(
    curtain: Res<Curtain>,
    playing: Res<Playing>,
    state: Res<MatchState>,
    mut waiting: Local<bool>,
    mut time: ResMut<Time<Virtual>>,
) {
    let wait = curtain.cover >= 1.0
        && playing.is_offline()
        && *playing != Playing::Nothing
        && state.phase == MatchPhase::Countdown;
    if wait == *waiting {
        return;
    }
    *waiting = wait;
    if wait {
        time.pause();
    } else {
        time.unpause();
    }
}

/// The podium stands in an empty room. The numbers have been copied by then. In a network game the
/// server decides when the match goes.
fn clear_the_room(playing: Res<Playing>, mut end: MessageWriter<EndMatch>) {
    if playing.is_offline() {
        end.write(EndMatch);
    }
}

/// Everything of an offline match goes away with its state. In a network game the server decides.
fn stop(
    mut playing: ResMut<Playing>,
    mut end: MessageWriter<EndMatch>,
    mut curtain: ResMut<Curtain>,
) {
    if playing.is_offline() {
        end.write(EndMatch);
    }
    curtain.release(HOLD);
    *playing = Playing::Nothing;
}

/// Offline, a paused game really stands still: virtual time stops, and with it the simulation,
/// the physics, particles and animations. The interface runs on real time.
fn hold_time(playing: Res<Playing>, mut time: ResMut<Time<Virtual>>) {
    if playing.is_offline() {
        time.pause();
    }
}

fn resume_time(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

/// The results follow the final whistle by themselves.
fn watch_the_end(
    time: Res<Time<Real>>,
    state: Res<MatchState>,
    results: Res<MatchResults>,
    playing: Res<Playing>,
    mut waited: Local<f32>,
    mut go: MessageWriter<Go>,
) {
    if state.phase != MatchPhase::Over {
        *waited = 0.0;
        return;
    }
    let before = *waited;
    *waited += time.delta_secs().min(0.1);
    if before < FINAL_MOMENT && *waited >= FINAL_MOMENT {
        go.write(match *playing {
            Playing::TestDrive => Go::Garage,
            // Joined after the final whistle: there is nothing to show.
            Playing::Online if results.is_empty() => Go::Lobby,
            _ => Go::Results,
        });
    }
}

fn autopilot(
    mut commands: Commands,
    args: Res<Args>,
    players: Query<Entity, (With<LocalPlayer>, Without<bot_ai::Autopilot>)>,
) {
    if args.autoplay {
        for seat in &players {
            commands.entity(seat).insert(bot_ai::Autopilot::default());
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    // Known from the beginning, so that starting over for the first time adds nothing to the world.
    app.world_mut().register_system_cached(start);
    app.init_resource::<Playing>()
        .add_systems(OnEnter(AppState::Match), start)
        .add_systems(OnExit(AppState::Match), (stop, resume_time))
        .add_systems(OnEnter(MatchView::Results), clear_the_room)
        .add_systems(OnEnter(PauseState::Paused), hold_time)
        .add_systems(OnExit(PauseState::Paused), resume_time)
        .add_systems(
            Update,
            (
                wait_for_the_curtain,
                (autopilot, show_the_match).run_if(in_state(AppState::Match)),
                watch_the_end.run_if(in_state(MatchView::Driving)),
            ),
        );
}
