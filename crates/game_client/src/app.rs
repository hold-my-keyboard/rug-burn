//! Puts all the plugins together.

use crate::capture::CapturePlugin;
use crate::{crash, film, flow, piece_view};
use avian3d::prelude::*;
use bevy::app::{ScheduleRunnerPlugin, TaskPoolOptions, TaskPoolThreadAssignmentPolicy};
use bevy::log::{DEFAULT_FILTER, Level, LogPlugin};
use bevy::prelude::*;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use client_base::cli::{Args, Scene};
use client_base::prefs::{Saved, WindowPlan};
use client_base::{input, prefs};
use client_cars::{items, projectiles, vehicles, viewer};
use core_sim::CoreSimPlugin;
use render_rt::prelude::*;
use std::path::Path;
use std::time::Duration;

pub fn build(args: Args) -> App {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK));

    let scripted = args.scripted();
    let saved = if scripted {
        Saved::default()
    } else {
        Saved::read()
    };
    let cards = GraphicsCards::find();
    let card = prefs::card(&args, &saved.graphics, &cards);
    let mut plugins = DefaultPlugins
        .set(render_plugin(card, scripted))
        .set(AssetPlugin {
            file_path: asset_gen::assets_dir().to_string_lossy().into_owned(),
            ..default()
        })
        .set(log_plugin())
        .set(thread_plan());
    if args.offscreen {
        plugins = plugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>();
    } else {
        plugins = plugins.set(WindowPlugin {
            primary_window: Some(WindowPlan::new(&saved.graphics, &args).window()),
            ..default()
        });
    }
    app.add_plugins(plugins);
    if args.offscreen {
        app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    }

    #[cfg(feature = "dev")]
    app.add_plugins(bevy_brp_extras::BrpExtrasPlugin);

    app.insert_resource(prefs::first_settings(&args, &saved.graphics));
    app.insert_resource(cards);
    app.insert_resource(args.clone());
    saved.insert(&mut app);
    if !scripted {
        app.insert_resource(prefs::Remember);
    }
    app.add_plugins((
        RoomRenderPlugin,
        PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
        CoreSimPlugin,
        bot_ai::BotPlugin,
        net_sync::NetPlugin,
    ));
    if let Some(folder) = &args.shaders {
        use_shaders(&app, Path::new(folder));
    }
    if !matches!(args.scene, Scene::Viewer | Scene::Ui) {
        app.add_plugins(arena_bedroom::ArenaPlugin);
    }
    app.add_plugins((
        crash::plugin,
        prefs::plugin,
        flow::plugin,
        input::plugin,
        client_camera::plugin,
        vehicles::plugin,
        projectiles::plugin,
        items::plugin,
        client_vfx::plugin,
        viewer::plugin,
        piece_view::plugin,
    ));
    if !args.no_ui {
        app.add_plugins((
            client_ui::plugin,
            client_menus::plugin,
            client_garage::plugin,
            client_hud::plugin,
        ));
    }
    if !args.mute || args.sound.is_some() {
        app.add_plugins(client_audio::plugin);
    }
    if scripted || args.frames.is_some() || args.fixed_step {
        app.add_plugins((CapturePlugin, film::plugin));
    }
    app
}

/// Textures, models and shaders are made by the threads for long jobs. Bevy gives them four at most,
/// which keeps players waiting in front of the loading screen; afterwards they sleep.
fn thread_plan() -> TaskPoolPlugin {
    TaskPoolPlugin {
        task_pool_options: TaskPoolOptions {
            async_compute: TaskPoolThreadAssignmentPolicy {
                min_threads: 2,
                max_threads: 12,
                percent: 0.4,
                on_thread_spawn: None,
                on_thread_destroy: None,
            },
            ..default()
        },
    }
}

/// Developers read what the game does. Everybody else only hears about trouble. `RUST_LOG` overrides
/// both.
fn log_plugin() -> LogPlugin {
    // The gamepad library complains about every keyboard that looks like a pad.
    const NOISE: &str = "gilrs=error,gilrs_core=error";
    LogPlugin {
        level: if cfg!(feature = "dev") {
            Level::INFO
        } else {
            Level::WARN
        },
        filter: format!("{DEFAULT_FILTER},{NOISE},{}", net_sync::LOG_FILTER),
        ..default()
    }
}
