//! Shows things one at a time in good light, for looking at them and for screenshots.
//!
//! ```text
//! --scene viewer                                   a random vehicle (--seed picks another)
//! --scene viewer --shell dustmite                  the stock build of a shell
//! --scene viewer --model build:dustmite,treads,torch,emp_shock     any build
//! --scene viewer --model build:dustmite,hurt       also lights, wreck, shield, flat (tyres)
//! --scene viewer --model sheet:dustmite            the same from four sides, below included
//! --scene viewer --model lineup                    all twelve shells
//! --scene viewer --model showroom                  the scene of our reference render
//! --scene viewer --model vehicles/dustmite.glb     a model file as it is
//! --scene viewer --model wheels:big_gulch:knobby   running gear alone
//! --scene viewer --model clearances[:dustmite]     lists what does not fit, in the log
//! --scene viewer --model piece:dresser             furniture and toys in the room (piece_view.rs)
//! --scene viewer --model studio:dresser            the same on the table
//! --scene viewer --model materials:3               page 3 of the wall with every surface
//! --scene viewer --model <name>[:<rest>]           a scene added with `add_viewer_scene`
//! ```

mod builds;
mod clearances;
mod materials;
mod showroom;
mod studio;

pub use studio::{Studio, Turntable};

use bevy::ecs::system::SystemId;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::state::AppState;

/// Every scene by its name.
#[derive(Resource, Default)]
struct ViewerScenes(Vec<(&'static str, SystemId)>);

/// Lets other modules show their things in the viewer.
pub trait AddViewerScene {
    /// Runs `show` once for `--scene viewer --model <name>` and `--model <name>:<anything>`. The
    /// system finds the rest of the name in [`Args::model`]. Take a [`Studio`] for floor, lights and
    /// camera, and spawn your things on the ground at the origin.
    fn add_viewer_scene<M>(
        &mut self,
        name: &'static str,
        show: impl IntoSystem<(), (), M> + 'static,
    ) -> &mut Self;
}

impl AddViewerScene for App {
    fn add_viewer_scene<M>(
        &mut self,
        name: &'static str,
        show: impl IntoSystem<(), (), M> + 'static,
    ) -> &mut Self {
        let id = self.register_system(show);
        self.init_resource::<ViewerScenes>();
        self.world_mut()
            .resource_mut::<ViewerScenes>()
            .0
            .push((name, id));
        self
    }
}

/// The part of `--model` after the name of the scene.
pub fn scene_details(args: &Args) -> &str {
    args.model
        .as_deref()
        .and_then(|m| m.split_once(':'))
        .map_or("", |(_, rest)| rest)
}

fn open(mut commands: Commands, args: Res<Args>, scenes: Res<ViewerScenes>) {
    let model = args.model.as_deref().unwrap_or("build");
    let name = match model.split_once(':') {
        Some((name, _)) => name,
        None if model.ends_with(".glb") => "file",
        None => model,
    };
    match scenes.0.iter().find(|(known, _)| *known == name) {
        Some((_, show)) => commands.run_system(*show),
        None => {
            let known: Vec<_> = scenes.0.iter().map(|(name, _)| *name).collect();
            error!(
                "the viewer has no scene `{name}`; it knows {}",
                known.join(", ")
            );
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ViewerScenes>()
        .add_plugins((builds::plugin, materials::plugin))
        .add_viewer_scene("clearances", clearances::show)
        .add_viewer_scene("showroom", showroom::show)
        .add_systems(OnEnter(AppState::Viewer), open)
        .add_systems(Update, studio::turn.run_if(in_state(AppState::Viewer)));
}
