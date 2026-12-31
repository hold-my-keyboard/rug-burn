//! What the cues of a tick mean for the match: who wrecked whom, who helped, streaks, and the numbers
//! for the results screen.

use super::book::{Ledger, SeatBook};
use super::config::{GameMode, MatchConfig};
use super::state::{Combatant, MatchPhase, MatchState, RespawnTimer, Score};
use super::stats::SeatStats;
use crate::combat::{DamageSource, Health, SecondaryState};
use crate::fx::{Announcement, FxCue};
use crate::loadout::PrimaryWeapon;
use crate::pickups::PickupKind;
use crate::vehicle::{SlotId, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;

/// Seconds between a wreck and the next car.
const RESPAWN_SECONDS: f32 = 3.0;
/// King of the Dresser in teams: whoever holds the zone waits longer, so that the others get their
/// chance to take it. Six cars that come back one by one would never let go of it.
const HOLDER_RESPAWN_SECONDS: f32 = 5.0;
/// A race does not wait: coming back at the last gate costs enough.
const RACE_RESPAWN_SECONDS: f32 = 2.0;
/// An assist takes this share of the victim's hit points, done in the last so many seconds, and no
/// more than this many people get one.
const ASSIST_SHARE: f32 = 0.18;
const ASSIST_SECONDS: f32 = 15.0;
const ASSIST_LIMIT: usize = 2;
/// Streaks worth an announcement. Beyond the last one, every fifth wreck.
const STREAKS: [u8; 4] = [3, 5, 7, 10];
/// What a wreck pays in a race, besides the free lane: a full boost tank, a cold engine, this share
/// of the hit points, and a round for the tactical item.
const RACE_REPAIR: f32 = 0.3;

/// A car that is gone, as the cues of the tick tell it.
#[derive(Clone, Copy, Debug)]
struct Wreck {
    victim: SlotId,
    by: Option<SlotId>,
    source: DamageSource,
    /// What the car could take when it was new.
    hit_points: f32,
}

/// A flame is one long shot: its cue only says that it starts, and it says nothing about aim.
fn is_stream(source: DamageSource) -> bool {
    source == DamageSource::Primary(PrimaryWeapon::Torch)
}

type SeatRow<'a> = (
    &'a Combatant,
    &'a mut Score,
    &'a mut SeatStats,
    &'a mut SeatBook,
    &'a mut RespawnTimer,
);

/// Reads the cues of the tick in the order they happened.
pub(super) fn read_cues(
    mut commands: Commands,
    config: Res<MatchConfig>,
    mut state: ResMut<MatchState>,
    mut ledger: ResMut<Ledger>,
    mut cues: ParamSet<(MessageReader<FxCue>, MessageWriter<FxCue>)>,
    mut cars: Query<(
        Entity,
        &Vehicle,
        &Position,
        &mut Health,
        &mut VehicleState,
        &mut SecondaryState,
    )>,
    mut seats: Query<SeatRow>,
) {
    let live = state.phase == MatchPhase::Live;
    let now = state.elapsed;
    let mut wrecks: Vec<Wreck> = Vec::new();
    for cue in cues.p0().read() {
        match *cue {
            FxCue::Fired { slot, weapon, .. } if live => {
                if let Some((_, _, mut stats, ..)) = seat(&mut seats, slot)
                    && !is_stream(weapon)
                {
                    if matches!(weapon, DamageSource::Primary(_)) {
                        stats.shots += 1;
                    }
                    stats.tally(weapon).shots += 1;
                }
            }
            FxCue::PickedUp { slot, kind, .. } if live && kind != PickupKind::Fuel => {
                if let Some((_, _, mut stats, ..)) = seat(&mut seats, slot) {
                    stats.pickups += 1;
                }
            }
            FxCue::Hit {
                victim,
                by,
                source,
                amount,
                ..
            } if live => {
                let team = seat(&mut seats, victim).map(|(owner, _, mut stats, mut book, _)| {
                    stats.damage_taken += amount;
                    if let Some(by) = by.filter(|by| *by != victim) {
                        book.note_hit(by, amount, now);
                    }
                    owner.team
                });
                let Some((attacker, _, mut stats, ..)) = by.and_then(|by| seat(&mut seats, by))
                else {
                    continue;
                };
                let friend = config.has_teams() && team == Some(attacker.team);
                if attacker.slot != victim && !friend {
                    if matches!(source, DamageSource::Primary(_)) && !is_stream(source) {
                        stats.hits += 1;
                    }
                    stats.damage_dealt += amount;
                    let tally = stats.tally(source);
                    tally.hits += 1;
                    tally.damage += amount;
                }
            }
            // The same car can be reported twice in a tick, by two shells that land together.
            FxCue::Wrecked {
                slot, by, source, ..
            } if !wrecks.iter().any(|w| w.victim == slot) => wrecks.push(Wreck {
                victim: slot,
                by,
                source,
                hit_points: 0.0,
            }),
            _ => {}
        }
    }
    let mut news: Vec<FxCue> = Vec::new();
    for (entity, vehicle, position, health, ..) in &cars {
        if health.alive() {
            continue;
        }
        // Whatever took the last hit point, a dead car leaves the arena.
        match wrecks.iter_mut().find(|w| w.victim == vehicle.slot) {
            Some(wreck) => wreck.hit_points = health.max,
            None => wrecks.push(Wreck {
                victim: vehicle.slot,
                by: None,
                source: DamageSource::Hazard,
                hit_points: health.max,
            }),
        }
        if let Some((.., mut book, _)) = seat(&mut seats, vehicle.slot) {
            book.died_at = Some(position.0);
        }
        commands.entity(entity).despawn();
    }
    for wreck in wrecks {
        if let Some((owner, _, _, _, mut timer)) = seat(&mut seats, wreck.victim) {
            timer.0 = match config.mode {
                GameMode::RaceToKill => RACE_RESPAWN_SECONDS,
                GameMode::KingOfTheDresser if state.zone_team == Some(owner.team) => {
                    HOLDER_RESPAWN_SECONDS
                }
                _ => RESPAWN_SECONDS,
            };
        }
        if !live {
            continue;
        }
        let paid = settle(
            &config,
            &mut state,
            &mut ledger,
            &mut seats,
            wreck,
            &mut news,
        );
        if let Some(winner) = paid.filter(|_| config.mode == GameMode::RaceToKill)
            && let Some((_, _, position, mut health, mut motion, mut item)) =
                cars.iter_mut().find(|c| c.1.slot == winner && c.3.alive())
        {
            health.current = (health.current + health.max * RACE_REPAIR).min(health.max);
            motion.boost = 1.0;
            motion.heat = 0.0;
            motion.overheated = false;
            item.ammo = (item.ammo + 1).min(item.max_ammo);
            news.push(FxCue::PickedUp {
                slot: winner,
                kind: PickupKind::Boost,
                point: position.0,
            });
        }
    }
    cues.p1().write_batch(news);
}

fn seat<'q>(
    seats: &'q mut Query<SeatRow>,
    slot: SlotId,
) -> Option<(
    &'q Combatant,
    Mut<'q, Score>,
    Mut<'q, SeatStats>,
    Mut<'q, SeatBook>,
    Mut<'q, RespawnTimer>,
)> {
    seats.iter_mut().find(|s| s.0.slot == slot)
}

/// Books one wreck: deaths, points, streaks, assists. Returns who gets paid for it.
fn settle(
    config: &MatchConfig,
    state: &mut MatchState,
    ledger: &mut Ledger,
    seats: &mut Query<SeatRow>,
    wreck: Wreck,
    news: &mut Vec<FxCue>,
) -> Option<SlotId> {
    let Wreck {
        victim, by, source, ..
    } = wreck;
    let teams = config.has_teams();
    let (victim_team, helpers, ended) = {
        let (owner, mut score, mut stats, mut book, _) = seat(seats, victim)?;
        score.deaths += 1;
        if source == DamageSource::Fall {
            stats.falls += 1;
        }
        let ended = std::mem::take(&mut score.streak);
        let enough = wreck.hit_points * ASSIST_SHARE;
        let mut helpers: Vec<(f32, SlotId)> = book
            .hits
            .iter()
            .filter(|h| Some(h.by) != by && h.damage >= enough)
            .filter(|h| state.elapsed - h.last < ASSIST_SECONDS)
            .map(|h| (h.damage, h.by))
            .collect();
        helpers.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        book.hits.clear();
        (owner.team, helpers, ended)
    };

    let mut paid = None;
    if let Some(by) = by.filter(|by| *by != victim)
        && let Some((attacker, mut score, mut stats, mut book, _)) = seat(seats, by)
    {
        if teams && attacker.team == victim_team {
            // With friendly fire on this costs the team a point and the driver the streak. With it
            // off nobody is to blame, whatever pushed whom off the shelf.
            if config.friendly_fire {
                stats.team_wrecks += 1;
                score.streak = 0;
                score.points = score.points.saturating_sub(1);
                if config.mode == GameMode::TeamDemolition {
                    let own = &mut state.team_score[attacker.team as usize & 1];
                    *own = own.saturating_sub(1);
                }
            }
        } else {
            paid = Some(by);
            score.wrecks += 1;
            score.streak = score.streak.saturating_add(1);
            score.best_streak = score.best_streak.max(score.streak);
            stats.tally(source).wrecks += 1;
            if let Some(times) = book.victims.get_mut(victim.0 as usize) {
                *times += 1;
                if stats.victim.is_none_or(|(_, most)| *times > most) {
                    stats.victim = Some((victim, *times));
                }
            }
            match config.mode {
                // Here points are seconds in the zone.
                GameMode::KingOfTheDresser => {}
                GameMode::TeamDemolition => {
                    let value = state.wreck_value(config);
                    score.points += value;
                    state.team_score[attacker.team as usize & 1] += value;
                }
                GameMode::Deathmatch | GameMode::RaceToKill => score.points += 1,
            }
            if !ledger.first_wreck {
                ledger.first_wreck = true;
                news.push(FxCue::Announce(Announcement::FirstWreck { by }));
            }
            let count = score.streak;
            if STREAKS.contains(&count) || (count > STREAKS[3] && count.is_multiple_of(5)) {
                news.push(FxCue::Announce(Announcement::Streak { by, count }));
            }
        }
    }
    if ended >= STREAKS[0] {
        news.push(FxCue::Announce(Announcement::StreakEnded {
            of: victim,
            by: paid,
            count: ended,
        }));
    }
    let mut assists = 0;
    for (_, helper) in helpers {
        let Some((friend, mut score, ..)) = seat(seats, helper) else {
            continue;
        };
        if assists == ASSIST_LIMIT || (teams && friend.team == victim_team) {
            continue;
        }
        assists += 1;
        score.assists += 1;
        news.push(FxCue::Assist {
            slot: helper,
            victim,
        });
    }
    paid
}
