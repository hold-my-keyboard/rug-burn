//! King of the Dresser: a zone that moves around the furniture and pays by the second.

use super::book::{Ledger, ZoneHolder};
use super::config::{GameMode, MatchConfig};
use super::state::{Combatant, Ghost, MatchPhase, MatchState, Score};
use crate::arena::{ArenaInfo, ZoneSpot};
use crate::combat::Health;
use crate::fx::{Announcement, FxCue};
use crate::rng::SimRng;
use crate::units::TICK;
use crate::vehicle::{SlotId, Vehicle};
use avian3d::prelude::Position;
use bevy::prelude::*;

/// Seconds the zone stays in one place, in teams and when everybody plays for themselves. Every move
/// costs all of them the way there, and among twelve rivals nobody came near the 60 seconds.
const STAY_TEAMS: f32 = 38.0;
const STAY_ALONE: f32 = 50.0;
/// How far below and above the middle of the zone a car counts as inside. A jump through it does,
/// the shelf above does not.
const BELOW: f32 = 5.0;
const ABOVE: f32 = 14.0;
/// Somebody has to hold the zone this long before it is worth a call.
const CALL_AFTER: f32 = 1.0;

fn stay(config: &MatchConfig) -> f32 {
    if config.has_teams() {
        STAY_TEAMS
    } else {
        STAY_ALONE
    }
}

/// Chooses where the zone starts. From there it visits the spots in the arena's order.
pub(super) fn place_first_zone(
    state: &mut MatchState,
    config: &MatchConfig,
    arena: &ArenaInfo,
    rng: &mut SimRng,
) {
    let count = arena.zones.len();
    if count == 0 {
        warn!("this arena has no capture zones");
        return;
    }
    state.zone = rng.index(count) as u8;
    state.next_zone = (state.zone + 1) % count as u8;
    state.zone_clock = stay(config);
}

/// Moves the zone on when its time is up.
pub(super) fn move_zone(
    arena: Res<ArenaInfo>,
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut ledger: ResMut<Ledger>,
    mut fx: MessageWriter<FxCue>,
) {
    let count = arena.zones.len() as u8;
    if config.mode != GameMode::KingOfTheDresser || state.phase != MatchPhase::Live || count == 0 {
        return;
    }
    if count == 1 {
        // It has nowhere to go, so there is nothing to warn about.
        state.zone_clock = stay(&config);
        return;
    }
    let before = state.zone_clock + TICK;
    if before > MatchState::ZONE_WARNING && state.zone_clock <= MatchState::ZONE_WARNING {
        fx.write(FxCue::Announce(Announcement::ZoneMoving));
    }
    if state.zone_clock <= 0.0 {
        state.zone = state.next_zone % count;
        state.next_zone = (state.zone + 1) % count;
        state.zone_clock = stay(&config);
        ledger.zone_called = None;
        ledger.zone_held = 0.0;
        fx.write(FxCue::Announce(Announcement::ZoneMoved {
            spot: state.zone,
        }));
    }
}

/// Whether a car at this position is in the zone.
pub fn is_inside(spot: &ZoneSpot, position: Vec3) -> bool {
    let offset = position - spot.position;
    offset.xz().length() <= spot.radius && offset.y > -BELOW && offset.y < ABOVE
}

/// Who holds a zone, given everybody inside as (slot, team) in slot order. `before` is the seat that
/// held it last tick: the first one in keeps the crown while team mates come and go.
fn holder(inside: &[(SlotId, u8)], teams: bool, before: Option<SlotId>) -> (Option<SlotId>, bool) {
    let Some((first, team)) = inside.first() else {
        return (None, false);
    };
    let alone = if teams {
        inside.iter().all(|(_, t)| t == team)
    } else {
        inside.len() == 1
    };
    if !alone {
        return (None, true);
    }
    let stays = before.filter(|b| inside.iter().any(|(slot, _)| slot == b));
    (Some(stays.unwrap_or(*first)), false)
}

/// Pays whoever holds the zone.
pub(super) fn pay_zone(
    arena: Res<ArenaInfo>,
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut ledger: ResMut<Ledger>,
    cars: Query<(&Vehicle, &Position, &Health), Without<Ghost>>,
    mut seats: Query<(&Combatant, &mut Score)>,
    mut fx: MessageWriter<FxCue>,
) {
    if config.mode != GameMode::KingOfTheDresser || state.phase != MatchPhase::Live {
        return;
    }
    let Some(spot) = arena.zones.get(state.zone as usize) else {
        return;
    };
    let teams = config.has_teams();
    let mut inside: Vec<(SlotId, u8)> = seats
        .iter()
        .filter(|(seat, _)| {
            cars.iter().any(|(vehicle, position, health)| {
                vehicle.slot == seat.slot && health.alive() && is_inside(spot, position.0)
            })
        })
        .map(|(seat, _)| (seat.slot, seat.team & 1))
        .collect();
    inside.sort();
    let (owner, contested) = holder(&inside, teams, state.zone_owner);
    let team = inside
        .first()
        .filter(|_| teams && owner.is_some())
        .map(|(_, team)| *team);
    state.zone_owner = owner;
    state.zone_team = team;
    state.zone_contested = contested;

    let Some(owner) = owner else {
        ledger.zone_held = 0.0;
        return;
    };
    for (seat, mut score) in &mut seats {
        // Without teams the owner is the only one inside.
        if inside.iter().any(|(slot, _)| *slot == seat.slot) {
            score.zone_seconds += TICK;
            score.points = score.zone_seconds as u32;
        }
    }
    let holder = match team {
        Some(team) => {
            let seconds = &mut ledger.team_seconds[team as usize];
            *seconds += TICK;
            state.team_score[team as usize] = *seconds as u32;
            ZoneHolder::Team(team)
        }
        None => ZoneHolder::Seat(owner),
    };
    if ledger.zone_holder != Some(holder) {
        ledger.zone_holder = Some(holder);
        ledger.zone_held = 0.0;
    }
    ledger.zone_held += TICK;
    if ledger.zone_held >= CALL_AFTER && ledger.zone_called != Some(holder) {
        ledger.zone_called = Some(holder);
        fx.write(FxCue::Announce(match holder {
            ZoneHolder::Team(team) => Announcement::ZoneTaken { team },
            ZoneHolder::Seat(by) => Announcement::ZoneCaptured { by },
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: SlotId = SlotId(1);
    const B: SlotId = SlotId(4);
    const C: SlotId = SlotId(7);

    #[test]
    fn only_one_rival_at_a_time_holds_the_zone() {
        assert_eq!(holder(&[], false, None), (None, false));
        assert_eq!(holder(&[(A, 0)], false, None), (Some(A), false));
        assert_eq!(holder(&[(A, 0), (C, 0)], false, Some(A)), (None, true));
    }

    #[test]
    fn team_mates_share_the_zone_and_the_first_one_in_owns_it() {
        assert_eq!(holder(&[(B, 0)], true, None), (Some(B), false));
        assert_eq!(holder(&[(A, 0), (B, 0)], true, Some(B)), (Some(B), false));
        assert_eq!(holder(&[(A, 0)], true, Some(B)), (Some(A), false));
        assert_eq!(holder(&[(A, 0), (C, 1)], true, Some(A)), (None, true));
    }

    #[test]
    fn the_zone_has_a_height() {
        let spot = ZoneSpot {
            name: "Shelf",
            position: Vec3::new(0.0, 40.0, 0.0),
            radius: 20.0,
        };
        let at = |x: f32, y: f32| is_inside(&spot, Vec3::new(x, y, 0.0));
        assert!(at(19.0, 40.0) && at(0.0, 50.0));
        assert!(!at(21.0, 40.0) && !at(0.0, 0.0) && !at(0.0, 60.0));
    }
}
