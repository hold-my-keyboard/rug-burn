//! What the command line says about matches: `--host` and `--join` go into a network game without
//! anybody pressing a button, `--mode`, `--minutes` and the like fill in the match setup, and `--shell`
//! puts the player into another car.

use super::{Go, config_from, with_command_line};
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::prefs::{PlayerBuild, Profile};
use client_base::state::AppState;
use core_sim::prelude::*;
use net_sync::server::ServerSettings;
use net_sync::{NetCommand, NetStatus};

/// The match setup starts with the rules of the command line. For this run only: the file keeps the
/// ones the player picked.
fn take_rules(args: Res<Args>, mut profile: ResMut<Profile>) {
    let rules = with_command_line(&profile.rules, &args);
    if rules != profile.rules {
        let own = std::mem::replace(&mut profile.rules, rules);
        profile.kept_rules = Some(own);
    }
}

/// The car of the command line, for this run only as well. Before anybody looks: menus, garage,
/// matches and the network all take it for the player's own.
fn take_car(args: Res<Args>, mut profile: ResMut<Profile>, mut build: ResMut<PlayerBuild>) {
    if let Some(shell) = args.shell {
        let own = std::mem::replace(&mut build.0, Loadout::stock(shell));
        profile.kept_build = Some(PlayerBuild(own));
    }
}

fn knock(
    args: Res<Args>,
    profile: Res<Profile>,
    mut settings: ResMut<ServerSettings>,
    mut net: MessageWriter<NetCommand>,
    mut go: MessageWriter<Go>,
) {
    let start = if let Some(port) = args.host {
        settings.config = config_from(&args);
        settings.autostart_players = args.autostart;
        NetCommand::Host { port }
    } else if let Some(address) = &args.join {
        NetCommand::Join {
            address: address.clone(),
        }
    } else {
        return;
    };
    net.write(NetCommand::SetName(
        args.name.clone().unwrap_or_else(|| profile.name.clone()),
    ));
    net.write(start);
    go.write(Go::Lobby);
}

/// Whoever starts like this wants to play. Said once per visit to the lobby, so that a person can
/// still take it back.
fn ready_at_once(
    args: Res<Args>,
    status: Res<NetStatus>,
    mut net: MessageWriter<NetCommand>,
    mut said: Local<bool>,
) {
    if args.host.is_none() && args.join.is_none() {
        return;
    }
    let NetStatus::Lobby { players, .. } = &*status else {
        *said = false;
        return;
    };
    let Some(you) = players.iter().find(|p| p.is_you) else {
        return;
    };
    if !you.ready && !*said {
        net.write(NetCommand::SetReady(true));
    }
    *said = true;
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, take_car)
        .add_systems(OnExit(AppState::Loading), (take_rules, knock))
        .add_systems(Update, ready_at_once);
}

#[cfg(test)]
mod tests {
    use super::*;
    use argh::FromArgs;

    /// What somebody with a Skiff drives after a start with this command line, and what is kept for
    /// the file.
    fn cars(line: &[&str]) -> (Shell, Option<Shell>) {
        let mut app = App::new();
        app.insert_resource(Args::from_args(&["rug_burn"], line).unwrap())
            .insert_resource(PlayerBuild(Loadout::stock(Shell::Skiff)))
            .init_resource::<Profile>()
            .add_systems(Startup, take_car);
        app.update();
        let kept = app.world().resource::<Profile>().kept_build.as_ref();
        let kept = kept.map(|own| own.0.shell);
        (app.world().resource::<PlayerBuild>().0.shell, kept)
    }

    #[test]
    fn the_car_of_the_command_line_is_for_this_run_only() {
        let asked = cars(&["--shell", "dustmite"]);
        assert_eq!(asked, (Shell::Dustmite, Some(Shell::Skiff)));
        assert_eq!(cars(&[]), (Shell::Skiff, None));
    }
}
