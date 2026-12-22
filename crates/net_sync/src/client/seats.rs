//! Seats, scores, the match and its clocks, for the HUD, the scoreboard and the results.

use super::connect::Session;
use super::{Show, joined};
use crate::protocol::components::*;
use crate::protocol::messages::Results;
use crate::session::replaying;
use bevy::prelude::*;
use core_sim::prelude::*;
use lightyear::prelude::*;

type SeatNews<'a> = (Entity, &'a NetSeat, Option<&'a Combatant>);

fn seats(mut commands: Commands, news: Query<SeatNews, Changed<NetSeat>>) {
    for (entity, net, before) in &news {
        let mut seat = commands.entity(entity);
        seat.insert((
            Name::new(format!(
                "Seat {}: {}",
                net.combatant.slot.0, net.combatant.name
            )),
            net.combatant.clone(),
        ));
        seat.insert(Loadout::decode(&net.loadout).unwrap_or_default());
        if before.is_none() {
            seat.insert(MatchEntity);
        }
    }
}

/// Marks the seat of the person at this computer.
fn our_seat(
    mut commands: Commands,
    session: Res<Session>,
    seats: Query<(Entity, &Combatant, Has<LocalPlayer>), With<NetSeat>>,
) {
    let ours = session.slot();
    for (entity, seat, marked) in &seats {
        let wanted = Some(seat.slot) == ours;
        if wanted && !marked {
            commands.entity(entity).insert(LocalPlayer);
        } else if marked && !wanted {
            commands.entity(entity).remove::<LocalPlayer>();
        }
    }
}

fn scores(mut news: Query<(&NetScore, &mut Score, &mut RespawnTimer), Changed<NetScore>>) {
    for (net, mut score, mut respawn) in &mut news {
        *score = net.score;
        *respawn = net.respawn;
    }
}

/// Only counts while the seat has no car, like on the server.
fn count_down(
    cars: Query<&Vehicle>,
    mut seats: Query<(&Combatant, &mut RespawnTimer), With<NetSeat>>,
) {
    for (seat, mut timer) in &mut seats {
        if timer.0 > 0.0 && !cars.iter().any(|car| car.slot == seat.slot) {
            timer.0 = (timer.0 - TICK).max(0.0);
        }
    }
}

/// The match at the tick that is being simulated, first time or again. It is worked out from the
/// last word of the server, so the green light is green in the same tick on both sides, and the
/// moving parts of the arena are where the server has them.
fn match_now(
    tick: Res<LocalTimeline>,
    net: Query<Ref<NetMatch>>,
    mut state: ResMut<MatchState>,
    mut config: ResMut<MatchConfig>,
    mut clock: ResMut<ArenaClock>,
) {
    let Ok(net) = net.single() else { return };
    let since = tick.tick().0.wrapping_sub(net.tick) as i32 as f32 * TICK;
    state.set_if_neq(state_after(&net, since.max(0.0)));
    if *config != net.config {
        *config = net.config.clone();
    }
    // `tick_clock` adds this tick itself.
    clock.0 = net.arena_clock + since - TICK;
}

/// The match so many seconds after the server described it.
fn state_after(net: &NetMatch, seconds: f32) -> MatchState {
    let mut state = net.state.clone();
    if state.phase == MatchPhase::Countdown && seconds >= state.clock {
        let live = seconds - state.clock;
        state.phase = MatchPhase::Live;
        state.clock = net.config.time_limit();
        state.advance(live);
    } else {
        state.advance(seconds);
    }
    state
}

fn results(
    mut links: Query<&mut MessageReceiver<Results>>,
    mut results: ResMut<MatchResults>,
    state: Res<MatchState>,
) {
    for mut link in &mut links {
        if let Some(Results(last)) = link.receive().last() {
            *results = last;
        }
    }
    let running = matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live);
    if running && !results.is_empty() {
        *results = MatchResults::default();
    }
}

/// The server has gone back to the lobby: the numbers are gone, and so is the match.
fn over(mut state: ResMut<MatchState>, net: Query<(), With<NetMatch>>, session: Res<Session>) {
    if net.is_empty() || !session.in_match() {
        state.set_if_neq(MatchState::default());
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            seats.in_set(Show::Build),
            (scores, our_seat, results, over)
                .in_set(Show::Follow)
                .run_if(resource_exists::<Session>),
        ),
    )
    .add_systems(
        FixedUpdate,
        (match_now, count_down.run_if(not(replaying)))
            .chain()
            .before(SimSet::Flow)
            .run_if(joined),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_turns_green_without_a_message() {
        let net = NetMatch {
            state: MatchState {
                phase: MatchPhase::Countdown,
                clock: 2.0,
                ..default()
            },
            config: MatchConfig {
                minutes: 5.0,
                ..default()
            },
            ..default()
        };
        assert_eq!(state_after(&net, 1.99).phase, MatchPhase::Countdown);
        let live = state_after(&net, 2.5);
        assert_eq!(live.phase, MatchPhase::Live);
        assert!((live.clock - 299.5).abs() < 1e-3 && (live.elapsed - 0.5).abs() < 1e-3);
    }
}
