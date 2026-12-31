//! What people get to see when the game cannot go on: one sentence that says what happened and what
//! to try, and a file with the details for whoever wants to fix it. A graphics card that is only
//! full does not end the game, see [`relief`].

mod relief;

use bevy::app::AppExit;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::render::error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy};
use client_base::cli::Args;
use core_sim::brand::{FOLDER, TITLE};
use relief::{Answer, Relief};
use std::backtrace::Backtrace;
use std::fmt::Write;
use std::io::IsTerminal;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Mutex, PoisonError};

/// Everything that went wrong so far, first things first. One failure often brings others with it.
static TROUBLE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note(what: String) {
    TROUBLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(what);
}

/// Runs the game. If it breaks down, the reason is written to a file and shown: in the terminal it
/// was started from, or else in a small window. Scripts get no window.
pub fn guard(scripted: bool, game: impl FnOnce() -> AppExit) -> ExitCode {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // The game goes on after these.
        if core_sim::space::asking() {
            return;
        }
        usual(panic);
        note(format!("{panic}\n\n{}", Backtrace::force_capture()));
    }));
    let ended = missing_files().map_or_else(
        || std::panic::catch_unwind(AssertUnwindSafe(game)),
        |missing| {
            note(missing);
            Ok(AppExit::error())
        },
    );
    if matches!(ended, Ok(AppExit::Success)) {
        return ExitCode::SUCCESS;
    }
    let trouble = TROUBLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .join("\n\n----\n\n");
    let mut message = explain(&trouble).to_owned();
    if let Some(path) = write_report(&trouble) {
        let _ = write!(message, "\n\nDetails: {}", path.display());
    }
    eprintln!("\n{TITLE} had to stop.\n{message}");
    if !scripted && !std::io::stderr().is_terminal() {
        show_window(&message);
    }
    ExitCode::FAILURE
}

/// Without its files the game would start into a black room.
fn missing_files() -> Option<String> {
    let folder = asset_gen::assets_dir();
    (!folder.join("fonts").is_dir()).then(|| format!("{MISSING}: {}", folder.display()))
}

const MISSING: &str = "missing game files";

/// What a player can do about it.
fn explain(trouble: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| trouble.contains(w));
    if trouble.starts_with(MISSING) {
        "Files of the game are missing. The folder `assets` has to be next to the program."
    } else if has(&["Unable to find a GPU", "NoAdapter"]) {
        "No graphics card with Vulkan was found, or none with the name given by `--gpu`. Installing or \
         updating the graphics driver helps."
    } else if has(&["OutOfMemory", "Out of memory", "out of memory"]) {
        "The graphics card ran out of memory. Closing other programs helps, or a lower quality: \
         start the game once with `--tier baseline` and pick it in the settings."
    } else if has(&["DeviceLost"]) {
        "The graphics driver gave up. If it happens again, update the driver or start the game with \
         `--tier baseline`."
    } else {
        "Something went wrong that the game could not solve by itself."
    }
}

/// Keeps the last report only.
fn write_report(trouble: &str) -> Option<PathBuf> {
    let folder = dirs::state_dir()
        .or_else(dirs::data_local_dir)?
        .join(FOLDER);
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join("crash.txt");
    let version = env!("CARGO_PKG_VERSION");
    let system = std::env::consts::OS;
    let text = format!("{TITLE} {version} on {system}\n\n{trouble}\n");
    std::fs::write(&path, text).ok()?;
    Some(path)
}

/// Desktops bring one of these along. The game itself may no longer be able to draw anything.
fn show_window(message: &str) {
    let programs: [(&str, &[&str]); 3] = [
        ("kdialog", &["--title", TITLE, "--error", message]),
        ("zenity", &["--error", "--title", TITLE, "--text", message]),
        ("xmessage", &["-center", message]),
    ];
    for (program, arguments) in programs {
        let started = Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if started.is_ok() {
            return;
        }
    }
}

/// The graphics card reports an error. If it is only full, the picture is lowered. Everything else
/// is remembered for the message, and the game ends in good order.
fn on_render_error(
    error: &RenderError,
    world: &mut World,
    _render_world: &mut World,
) -> RenderErrorPolicy {
    let mut relief = world.get_resource::<Relief>().copied().unwrap_or_default();
    let measuring = world
        .get_resource::<Args>()
        .is_some_and(|args| args.bench.is_some());
    let answer = if measuring {
        // Numbers of a picture that was made smaller on the quiet would be worthless.
        Answer::GiveUp
    } else {
        let frame = world.get_resource::<FrameCount>().map_or(0, |f| f.0);
        let seconds = world
            .get_resource::<Time<Real>>()
            .map_or(0.0, |t| t.elapsed_secs());
        relief.answer(error.ty, frame, seconds)
    };
    world.insert_resource(relief);
    match answer {
        Answer::Ignore => return RenderErrorPolicy::Ignore,
        Answer::Lower(step) => {
            relief::lower_the_picture(world, step);
            return RenderErrorPolicy::Ignore;
        }
        Answer::GiveUp => {}
    }
    let kind = match error.ty {
        ErrorType::OutOfMemory => "OutOfMemory",
        ErrorType::DeviceLost => "DeviceLost",
        _ if relief.steps > 0 => "graphics error after OutOfMemory",
        _ => "graphics error",
    };
    note(format!("{kind}: {}", error.description));
    world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Relief>()
        .insert_resource(RenderErrorHandler(on_render_error));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_trouble_gets_advice() {
        assert!(explain("missing game files: /opt/x").contains("next to the program"));
        assert!(explain("panicked: Unable to find a GPU! Make sure").contains("Vulkan"));
        assert!(explain("OutOfMemory: Not enough memory left").contains("--tier baseline"));
        assert!(explain("index out of bounds").contains("Something went wrong"));
    }
}
