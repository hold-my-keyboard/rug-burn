//! Follows the connection to a server: into its match, and out again when it is over or lost.

use super::{Go, Playing};
use bevy::prelude::*;
use client_base::prefs::PlayerBuild;
use client_base::state::{AppState, MatchView};
use core_sim::prelude::*;
use net_sync::{NetCommand, NetStatus};

/// What was seen of the match on the server so far.
#[derive(Default)]
struct Seen {
    in_match: bool,
    /// This match was seen before its end. Until then a final whistle is the one of the match
    /// before it, whose numbers can still be around.
    running: bool,
    /// The final whistle of this match was heard and the numbers are here.
    over: bool,
    /// The player sits in a match that the server knows nothing about any more.
    stranded: bool,
}

fn follow(
    net: Res<NetStatus>,
    playing: Res<Playing>,
    view: Option<Res<State<MatchView>>>,
    state: Res<MatchState>,
    results: Res<MatchResults>,
    mut seen: Local<Seen>,
    mut go: MessageWriter<Go>,
) {
    let in_match = matches!(*net, NetStatus::InMatch { .. });
    let was_in = std::mem::replace(&mut seen.in_match, in_match);
    if in_match {
        if !was_in {
            (seen.running, seen.over) = (false, false);
            go.write(Go::NetMatch);
        }
        let whistle = state.phase == MatchPhase::Over;
        seen.running |= !whistle;
        seen.over |= seen.running && whistle && !results.is_empty();
    }
    let driving = view.is_some_and(|v| *v.get() == MatchView::Driving);
    let stranded = driving && *playing == Playing::Online && !in_match;
    let was_stranded = std::mem::replace(&mut seen.stranded, stranded);
    if stranded && !was_stranded {
        // The host may be quicker than the last slow motion: the podium still comes first. After a
        // match that was called off, or a lost connection, the lobby says what happened.
        go.write(if seen.over { Go::Results } else { Go::Lobby });
    }
}

/// Whatever room or match the player walks into knows what they drive. It is said before anybody
/// knocks: whoever joins in the middle of a match gets a seat at once, without seeing the lobby.
fn bring_the_car(build: Res<PlayerBuild>, mut commands: MessageWriter<NetCommand>) {
    if build.is_changed() {
        commands.write(NetCommand::SetLoadout(Box::new(build.0.clone())));
    }
}

/// The main menu is where nothing is connected.
fn hang_up(net: Res<NetStatus>, mut commands: MessageWriter<NetCommand>) {
    if *net != NetStatus::Offline {
        commands.write(NetCommand::Leave);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, bring_the_car)
        .add_systems(Update, follow.run_if(not(in_state(AppState::Loading))))
        .add_systems(OnEnter(AppState::Menu), hang_up);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cars that are announced in the next frame.
    fn announced(app: &mut App) -> Vec<Shell> {
        app.update();
        app.world_mut()
            .resource_mut::<Messages<NetCommand>>()
            .drain()
            .filter_map(|command| match command {
                NetCommand::SetLoadout(car) => Some(car.shell),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_network_knows_the_car_before_anybody_knocks() {
        let mut app = App::new();
        app.init_resource::<PlayerBuild>()
            .add_message::<NetCommand>()
            .add_systems(Update, bring_the_car);
        assert_eq!(announced(&mut app), [PlayerBuild::default().0.shell]);
        assert!(announced(&mut app).is_empty(), "once is enough");
        app.world_mut().resource_mut::<PlayerBuild>().0 = Loadout::stock(Shell::Skiff);
        assert_eq!(announced(&mut app), [Shell::Skiff]);
    }
}
