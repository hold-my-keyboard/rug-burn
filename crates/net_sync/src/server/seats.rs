//! Brings together who is in the lobby and who sits in the match while it runs: newcomers get a
//! seat, and leavers' seats go to bots.
//!
//! Who gives way to a newcomer and what happens to an empty seat is a rule of the match, so
//! `core_sim` decides it. This module only asks. The one thing it does by itself is to give a seat back
//! to the person who had it before: for the match that is the same seat with the same car and score.

use super::ServerSystems;
use super::lobby::Lobby;
use crate::protocol::messages::ServerPhase;
use bevy::prelude::*;
use core_sim::prelude::*;

fn ask(
    mut commands: Commands,
    mut lobby: ResMut<Lobby>,
    state: Res<MatchState>,
    mut seats: Query<(Entity, &mut Combatant)>,
    mut requests: MessageWriter<JoinMatch>,
    mut fx: MessageWriter<FxCue>,
) {
    let open = matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live);
    if lobby.phase != ServerPhase::Match || !open {
        return;
    }
    let standing = |m: &super::Member| m.slot.is_none() && !m.waiting;
    if !lobby.members.iter().any(standing) {
        return;
    }
    let taken: Vec<SlotId> = lobby.members.iter().filter_map(|m| m.slot).collect();
    for member in lobby.members.iter_mut().filter(|m| standing(m)) {
        let own = member.returns_to.filter(|slot| !taken.contains(slot));
        let own = own.and_then(|slot| seats.iter_mut().find(|(_, seat)| seat.slot == slot));
        if let Some((entity, mut seat)) = own {
            if seat.bot.is_none() {
                // The match hears in its next tick that they were gone.
                continue;
            }
            let slot = seat.slot;
            seat.bot = None;
            seat.name = member.name.clone();
            commands
                .entity(entity)
                .insert(Name::new(format!("Seat {}: {}", slot.0, seat.name)));
            fx.write(FxCue::Announce(Announcement::Joined { slot }));
            info!("{} is back in seat {}", member.name, slot.0);
            member.slot = Some(slot);
            member.returns_to = None;
            continue;
        }
        member.waiting = true;
        requests.write(JoinMatch {
            token: u64::from(member.peer),
            seat: member.seat(),
        });
    }
}

fn answer(
    mut lobby: ResMut<Lobby>,
    mut answers: MessageReader<SeatAssigned>,
    mut leave: MessageWriter<LeaveMatch>,
) {
    for answer in answers.read() {
        let member = lobby
            .members
            .iter_mut()
            .find(|m| u64::from(m.peer) == answer.token && m.waiting);
        match (member, answer.slot) {
            // Without a seat they wait in the lobby for the next match.
            (Some(member), None) => member.slot = None,
            (Some(member), slot) => {
                member.slot = slot;
                member.waiting = false;
                info!("{} drives seat {}", member.name, slot.map_or(0, |s| s.0));
            }
            // Gone before the answer came.
            (None, Some(slot)) => {
                leave.write(LeaveMatch { slot });
            }
            (None, None) => {}
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        (answer, ask).chain().in_set(ServerSystems::Seats),
    );
}
