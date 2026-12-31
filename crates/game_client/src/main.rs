//! Rug Burn, the game.

mod app;
mod capture;
mod crash;
mod film;
mod flow;
mod piece_view;

fn main() -> std::process::ExitCode {
    let args: client_base::cli::Args = argh::from_env();
    crash::guard(args.scripted(), || app::build(args).run())
}
