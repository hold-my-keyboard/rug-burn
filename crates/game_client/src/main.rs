//! Rug Burn, the game.

mod app;
mod audio;
mod camera;
mod capture;
mod cli;
mod crash;
mod film;
mod flow;
mod garage;
mod hud;
mod input;
mod items;
mod menus;
mod piece_view;
mod prefs;
mod projectiles;
mod state;
mod ui;
mod vehicles;
mod vfx;
mod viewer;

fn main() -> std::process::ExitCode {
    let args: cli::Args = argh::from_env();
    crash::guard(args.scripted(), || app::build(args).run())
}
