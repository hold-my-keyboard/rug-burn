//! Everything you hear.
//!
//! * The crate `sound_gen` is the sound machine: it makes the sounds and mixes them, and knows nothing
//!   about the game.
//! * [`bank`]: all sounds, made or loaded at the start.
//! * [`ears`]: where the player listens from; distance, direction, Doppler.
//! * [`stage`]: decides every frame which sounds are heard and tells the mixer.
//! * [`commentator`], [`music`] and [`rooms`] look after a voice, the tunes and the echo, [`alarm`]
//!   after warnings that have been heard often enough.
//! * The other files watch one part of the game each and tell the stage what makes noise.
//! * [`output`]: the sound card, or a WAV file (`--sound FILE.wav`).

mod alarm;
mod announcer;
mod arms;
mod bank;
mod cars;
mod changes;
mod commentator;
mod conditions;
mod cues;
mod ears;
mod flight;
mod hits;
mod library;
mod music;
mod output;
mod props;
mod rooms;
mod screen;
mod stage;
mod world;

pub use bank::Bank;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use client_base::cli::Args;
use client_base::music::{GarageClass, GaragePlayback, TitleBar};
use client_base::prefs::AudioPrefs;
use client_base::state::{AppState, MatchView, PauseState};
use commentator::Commentator;
use core_sim::layers::sight_filter;
use core_sim::space::Space;
use ears::Ears;
use sound_gen::mix::{Command, Group, OPEN};
use stage::Stage;

/// Behind the pause menu the room is this quiet, as a factor.
const PAUSED: f32 = 0.12;

/// Order within a frame, in `PostUpdate` after everything has moved.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SoundSet {
    Listen,
    /// Everybody tells the stage what makes noise.
    Collect,
    /// The stage decides.
    Settle,
}

pub fn plugin(app: &mut App) {
    let args = app.world().resource::<Args>().clone();
    let (handle, feed) = sound_gen::mix::channel();
    let bank = Bank::open();
    match &args.sound {
        Some(path) => {
            // A recording must not depend on how fast this computer makes the sounds.
            bank.wait();
            output::to_file(app, feed, path.as_ref(), args.stems);
        }
        None => output::to_speakers(app, feed),
    }
    app.insert_resource(Stage::new(handle))
        .insert_resource(bank)
        .init_resource::<Ears>()
        .init_resource::<Commentator>()
        .init_resource::<TitleBar>()
        .init_resource::<GarageClass>()
        .init_resource::<GaragePlayback>()
        .init_resource::<rooms::Walls>()
        .add_plugins(screen::plugin)
        .add_systems(OnExit(AppState::Match), commentator::hush)
        .add_systems(OnEnter(AppState::Garage), commentator::welcome)
        .configure_sets(
            PostUpdate,
            (SoundSet::Listen, SoundSet::Collect, SoundSet::Settle)
                .chain()
                .after(TransformSystems::Propagate),
        )
        .add_systems(
            PostUpdate,
            (
                ears::follow.in_set(SoundSet::Listen),
                (
                    (cars::engines, cars::tyres, cars::springs, changes::changes),
                    (arms::weapons, arms::own_weapons, conditions::conditions),
                    (
                        flight::projectiles,
                        flight::things,
                        flight::zone,
                        props::toys,
                    ),
                    (cues::cues, announcer::announce),
                    (announcer::watch, announcer::low_health),
                    (rooms::feel, rooms::tone).chain(),
                    (world::hums, world::moments),
                )
                    .run_if(driving)
                    .in_set(SoundSet::Collect),
                (
                    world::at_the_workbench.run_if(in_state(AppState::Garage)),
                    (screen::listen, screen::bench, screen::platter),
                    music::music,
                    (commentator::title, commentator::speak).chain(),
                )
                    .in_set(SoundSet::Collect),
                (volumes, settle).chain().in_set(SoundSet::Settle),
            ),
        );
}

/// Run condition: the player is in the room, not in a menu or on the podium.
fn driving(app: Res<State<AppState>>, view: Option<Res<State<MatchView>>>) -> bool {
    *app.get() == AppState::Match && view.is_some_and(|v| *v.get() == MatchView::Driving)
}

/// Volume sliders. Their defaults are the mix as designed; the ear needs the square to hear equal
/// steps.
fn volumes(
    prefs: Res<AudioPrefs>,
    pause: Option<Res<State<PauseState>>>,
    window: Query<&Window, With<PrimaryWindow>>,
    stage: Res<Stage>,
    mut last: Local<Option<(AudioPrefs, bool, bool)>>,
) {
    let paused = pause.is_some_and(|p| *p.get() == PauseState::Paused);
    let away = prefs.mute_in_background && window.single().is_ok_and(|w| !w.focused);
    let now = (*prefs, paused, away);
    if *last == Some(now) {
        return;
    }
    let ramp = if last.is_some() { 0.18 } else { 0.0 };
    *last = Some(now);
    let designed = AudioPrefs::default();
    let gain = |value: f32, default: f32| (value.clamp(0.0, 1.0) / default).powi(2);
    for group in Group::ALL {
        let volume = match group {
            Group::Own | Group::Cars => gain(prefs.engines, designed.engines),
            Group::Mine | Group::Sfx => gain(prefs.effects, designed.effects),
            Group::Ambience => gain(prefs.world, designed.world),
            Group::Music => gain(prefs.music, designed.music),
            Group::Ui | Group::Announcer => gain(prefs.interface, designed.interface),
        };
        // Behind the pause menu the room is far away.
        let muffled = if paused && group.in_the_room() {
            PAUSED
        } else {
            1.0
        };
        stage.tell(Command::Group {
            group,
            gain: volume * muffled,
            ramp,
        });
    }
    stage.tell(Command::Master {
        gain: if away {
            0.0
        } else {
            gain(prefs.master, designed.master)
        },
        cutoff: if paused { 480.0 } else { OPEN },
        ramp,
    });
}

fn settle(
    time: Res<Time<Real>>,
    mut stage: ResMut<Stage>,
    ears: Res<Ears>,
    bank: Res<Bank>,
    space: Space,
) {
    let filter = sight_filter();
    let from = ears.point;
    // Sound bends around small things, so look past the direct line too: over the top, and from a
    // little higher up.
    let mut look = |point: Vec3| {
        let lift = Vec3::Y * 9.0;
        let paths = [
            (from, point + Vec3::Y * 1.5),
            (from, point + lift),
            (from + lift, point + Vec3::Y * 1.5),
        ];
        let blocked = paths
            .into_iter()
            .filter(|(a, b)| {
                let way = *b - *a;
                let length = way.length();
                Dir3::new(way).is_ok_and(|direction| {
                    length > 6.0
                        && space
                            .cast_ray(*a, direction, length - 3.0, true, &filter)
                            .is_some()
                })
            })
            .count();
        blocked as f32 / 3.0
    };
    stage.settle(&ears, &bank, time.delta_secs(), &mut look);
}
