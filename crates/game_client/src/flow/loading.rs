//! From the opening of the window to the first screen: shows the loading screen, waits for everything
//! that is made or read in the background, then lets the graphics card see one of everything, so that
//! its shaders are ready before the first match.

use super::shaders::{ShaderBacklog, window_is_ready};
use super::{Curtain, Playing, config_from};
use crate::audio::Bank;
use crate::cli::{Args, Scene};
use crate::items;
use crate::prefs::Remember;
use crate::projectiles::ShotModels;
use crate::state::{AppState, LoadPhase, WARM_UP_SPOT, WarmUpEntity};
use crate::vehicles::VehicleAssets;
use arena_bedroom::Furnishing;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::particles::films_ready;
use render_rt::prelude::{GameCamera, RenderCapabilities, RenderSettings, SurfaceLibrary};
use render_rt::raster::bake::BakeState;
use std::time::{Duration, SystemTime};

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

/// One owner of things that take time. `progress` gives (done, total); done == total is ready. What
/// is not part of this run of the game has nothing to wait for.
struct Job {
    task: &'static str,
    /// Share of the bar compared to the other jobs.
    weight: f32,
    progress: fn(&World) -> (usize, usize),
}

/// The developer scenes have no room and wait for the first job only.
const JOBS: &[Job] = &[
    Job {
        task: "Striking a match",
        weight: 0.5,
        // The films of smoke and fire.
        progress: |world| (usize::from(films_ready(world)), 1),
    },
    Job {
        task: "Unfolding the rug",
        weight: 1.0,
        progress: |world| {
            let ready = world
                .get_resource::<ArenaInfo>()
                .is_some_and(|room| !room.spawns.is_empty());
            (usize::from(ready), 1)
        },
    },
    Job {
        task: "Moving in the furniture",
        weight: 4.0,
        progress: |world| {
            let room = world.get_resource::<Furnishing>();
            room.map_or((1, 1), |room| (room.done, room.all))
        },
    },
    Job {
        task: "Unpacking the cars",
        weight: 3.0,
        progress: |world| {
            let models = world.get_resource::<VehicleAssets>();
            models.map_or((0, 0), |m| (m.progress().ready, m.progress().total))
        },
    },
    Job {
        task: "Loading the launchers",
        weight: 0.5,
        progress: |world| {
            let models = world.get_resource::<ShotModels>();
            models.map_or((0, 0), ShotModels::progress)
        },
    },
    Job {
        task: "Filling the parts bins",
        weight: 0.5,
        progress: |world| {
            let (ready, all) = items::progress(world);
            (ready as usize, all as usize)
        },
    },
    Job {
        task: "Mixing the paint",
        weight: 3.0,
        progress: |world| {
            let textures = world.get_resource::<SurfaceLibrary>();
            textures.map_or((0, 0), SurfaceLibrary::progress)
        },
    },
    Job {
        task: "Letting the sun in",
        weight: 1.0,
        // Only the simpler ways of lighting the room need it before the first picture.
        progress: |world| {
            let (Some(settings), Some(card), Some(bake)) = (
                world.get_resource::<RenderSettings>(),
                world.get_resource::<RenderCapabilities>(),
                world.get_resource::<BakeState>(),
            ) else {
                return (0, 0);
            };
            let needed = settings.effective_rt(card).uses_room_lighting();
            (usize::from(!needed || *bake == BakeState::Done), 1)
        },
    },
    Job {
        task: "Tuning the engines",
        weight: 1.5,
        progress: |world| {
            let sounds = world.get_resource::<Bank>();
            sounds.map_or((0, 0), Bank::progress)
        },
    },
];

/// Jobs with fewer parts than this are named without counting.
const WORTH_COUNTING: usize = 10;
/// Seconds of loading after which the screen says why it takes so long.
const SOON: f32 = 8.0;

/// Whether something new was put on the disk since the loading began `seconds` ago: on the very first
/// start, and on the first one after an update. New files change the date of their folder.
fn makes_new_things(seconds: f32) -> bool {
    let began = SystemTime::now().checked_sub(Duration::from_secs_f32(seconds));
    std::fs::metadata(asset_gen::cache::dir())
        .and_then(|folder| folder.modified())
        .is_ok_and(|changed| began.is_some_and(|began| changed > began))
}

/// Share of the bar for the shaders at the end.
const WARM_UP_SHARE: f32 = 0.35;
/// The view turns this often during the warm-up, so that whatever stands around the room gets its
/// shaders as well, and stays this many frames each time.
const LOOKS: u32 = 8;
const FRAMES_PER_LOOK: u32 = 3;
/// Frames in a row with nothing missing before the warm-up counts as done.
const QUIET_FRAMES: u32 = 6;
/// Seconds after which the game starts whatever is still compiling.
const PATIENCE: f32 = 45.0;

/// The furniture has thousands of parts. It comes when the loading screen stands.
fn hold_furniture(wait: bool) -> impl Fn(Option<ResMut<Furnishing>>) {
    move |room| {
        if let Some(mut room) = room {
            room.wait = wait;
        }
    }
}

fn begin(mut next: ResMut<NextState<LoadPhase>>) {
    next.set_if_different(LoadPhase::Assets);
}

/// Throws away what older versions of the game have left on the disk. Not before everything is loaded:
/// after a long break the files of this version are old too, until they have been read.
fn tidy_up() {
    std::thread::spawn(asset_gen::cache::sweep);
}

/// The developer scenes have no room.
fn is_plain(args: &Args) -> bool {
    matches!(args.scene, Scene::Viewer | Scene::Ui)
}

/// Asks every job how far it is.
fn collect(world: &mut World) {
    let plain = is_plain(world.resource::<Args>());
    let whole: f32 = JOBS.iter().map(|j| j.weight).sum();
    let mut done = 0.0;
    let mut current = None;
    for job in JOBS.iter().take(if plain { 1 } else { JOBS.len() }) {
        let (have, of) = (job.progress)(world);
        let share = if of == 0 {
            1.0
        } else {
            (have as f32 / of as f32).min(1.0)
        };
        done += share * job.weight / whole;
        if share < 1.0 && current.is_none() {
            let parts = (of >= WORTH_COUNTING).then_some((have, of));
            current = Some((job.task, parts));
        }
    }
    let finished = current.is_none();
    let (task, parts) = current.unwrap_or(("Polishing the floor", None));
    let before = *world.resource::<LoadProgress>();
    let seconds = world.resource::<Time<Real>>().elapsed_secs();
    world.insert_resource(LoadProgress {
        // More work can turn up on the way. The bar then waits, it never goes back.
        done: before.done.max(done * (1.0 - WARM_UP_SHARE)),
        task,
        parts,
        fresh: before.fresh || (seconds > SOON && makes_new_things(seconds)),
    });
    if finished {
        world
            .resource_mut::<NextState<LoadPhase>>()
            .set_if_different(LoadPhase::WarmUp);
    }
}

#[derive(Default)]
struct WarmUp {
    frames: u32,
    quiet: u32,
    most: u32,
    seconds: f32,
}

/// Turns the view around and waits until no shader and no texture is missing any more.
fn warm_up(
    time: Res<Time<Real>>,
    backlog: Res<ShaderBacklog>,
    surfaces: Res<SurfaceLibrary>,
    args: Res<Args>,
    mut state: Local<WarmUp>,
    mut progress: ResMut<LoadProgress>,
    mut camera: Query<&mut Transform, With<GameCamera>>,
    mut playing: ResMut<Playing>,
    mut curtain: ResMut<Curtain>,
    mut next: ResMut<NextState<AppState>>,
) {
    let look = state.frames / FRAMES_PER_LOOK;
    if args.camera.is_none()
        && let Ok(mut eye) = camera.single_mut()
    {
        let angle = look as f32 / LOOKS as f32 * std::f32::consts::TAU;
        let back = Vec3::new(angle.sin(), 0.35, angle.cos()) * 45.0;
        *eye = Transform::from_translation(WARM_UP_SPOT + back).looking_at(WARM_UP_SPOT, Vec3::Y);
    }
    // The cars asked for their own textures when they came in.
    let waiting = backlog.waiting() + surfaces.pending() as u32;
    state.frames += 1;
    state.seconds += time.delta_secs();
    state.most = state.most.max(waiting);
    state.quiet = if waiting == 0 { state.quiet + 1 } else { 0 };

    let looked = (look as f32 / LOOKS as f32).min(1.0);
    let compiled = if state.most == 0 {
        1.0
    } else {
        1.0 - waiting as f32 / state.most as f32
    };
    *progress = LoadProgress {
        done: progress
            .done
            .max(1.0 - WARM_UP_SHARE * (1.0 - looked * compiled)),
        task: "Winding up the engines",
        parts: None,
        fresh: progress.fresh,
    };
    let ready = looked >= 1.0 && state.quiet >= QUIET_FRAMES;
    if !ready && state.seconds < PATIENCE {
        return;
    }
    if !ready {
        warn!("starting although {waiting} shaders and textures are not ready");
    }
    debug!(
        "warm-up: {} frames, {:.1} s, up to {} shaders and textures waiting",
        state.frames, state.seconds, state.most
    );
    curtain.open_from_closed();
    next.set_if_different(match args.scene {
        Scene::Menu => AppState::Menu,
        Scene::Match => {
            *playing = Playing::Solo(config_from(&args));
            AppState::Match
        }
        Scene::Garage => AppState::Garage,
        Scene::Viewer => AppState::Viewer,
        Scene::Ui => AppState::UiKit,
    });
}

fn clear_away(mut commands: Commands, models: Query<Entity, With<WarmUpEntity>>) {
    for entity in &models {
        commands.entity(entity).despawn();
    }
}

pub(super) fn plugin(app: &mut App) {
    // The first sentence stands there from the first frame on, long before anybody has counted.
    let progress = LoadProgress {
        task: JOBS[0].task,
        ..default()
    };
    app.insert_resource(progress)
        .add_systems(OnEnter(LoadPhase::Window), hold_furniture(true))
        .add_systems(OnExit(LoadPhase::Window), hold_furniture(false))
        .add_systems(OnExit(LoadPhase::WarmUp), clear_away)
        .add_systems(
            OnExit(AppState::Loading),
            tidy_up.run_if(resource_exists::<Remember>),
        )
        .add_systems(
            Update,
            (
                begin.run_if(in_state(LoadPhase::Window).and_then(window_is_ready)),
                collect.run_if(in_state(LoadPhase::Assets)),
                warm_up.run_if(in_state(LoadPhase::WarmUp)),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_parts_are_counted() {
        let mut progress = LoadProgress {
            task: "Mixing the paint",
            ..default()
        };
        assert_eq!(progress.line(), "Mixing the paint");
        progress.parts = Some((120, 310));
        assert_eq!(progress.line(), "Mixing the paint, 120 of 310");
    }
}
