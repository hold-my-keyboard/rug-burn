//! Match signals: countdown, laps, the zone, who leads, who won. A short sound says it at once, the
//! commentator says it in words.

use super::alarm::{About, Alarm, Nags, quieter};
use super::bank::Bank;
use super::commentator::{Commentator, Wish};
use super::ears::Place;
use super::stage::{Shot, Stage};
use bevy::prelude::*;
use client_base::prefs::AudioPrefs;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{lerp, semitones};

/// Health below which the warning beeps, and how often per second at the very end.
const WORRY: f32 = 0.25;
const PULSE: (f32, f32) = (0.9, 2.2);

/// Seconds in the air that are worth a remark.
const BIG_JUMP: f32 = 1.1;
/// The clock ticks through the last seconds of a match.
const LAST_SECONDS: f32 = 10.0;

/// Who is ahead and who holds the zone, so that losing something sounds different from somebody else
/// gaining it.
#[derive(Default)]
pub struct Leader {
    slot: Option<SlotId>,
    team: Option<u8>,
    zone: Option<SlotId>,
}

/// The seat and the team of the person at this computer.
type Me<'w, 's> = Query<'w, 's, &'static Combatant, With<LocalPlayer>>;

pub fn announce(
    mut cues: MessageReader<FxCue>,
    me: Me,
    config: Res<MatchConfig>,
    (bank, prefs): (Res<Bank>, Res<AudioPrefs>),
    mut stage: ResMut<Stage>,
    mut voice: ResMut<Commentator>,
    mut leader: Local<Leader>,
) {
    // The music counts in by itself.
    let counted = prefs.music > 0.0 && !bank.takes(Sfx::Overture).is_empty();
    let me = me.iter().next().map(|c| (c.slot, c.team));
    let mine = |slot: SlotId| me.is_some_and(|(own, _)| own == slot);
    for cue in cues.read() {
        match cue {
            FxCue::Announce(what) => {
                if let Some(wish) = words(*what, me, &config, &leader) {
                    if wish.weight > 2 {
                        voice.say(wish);
                    } else {
                        voice.maybe(0.5, wish);
                    }
                }
                for (sfx, pitch, level, delay) in signal(*what, me, &mut leader) {
                    if counted && sfx == Sfx::Countdown {
                        continue;
                    }
                    let shot = Shot::new(sfx, Place::Flat);
                    stage.play(shot.pitch(pitch).level(level).delay(delay));
                }
            }
            FxCue::Wrecked { slot, by, .. } => {
                if mine(*slot) {
                    voice.say(Wish::new("own_wreck", 4).after(0.5));
                } else if by.is_some_and(mine) {
                    voice.maybe(0.6, Wish::new("wreck", 3).after(0.4));
                }
            }
            FxCue::Crushed { victim, by, .. } if mine(*victim) || by.is_some_and(mine) => {
                voice.say(Wish::new("crush", 5).after(0.4));
            }
            FxCue::Assist { slot, .. } if mine(*slot) => {
                stage.play(Shot::new(Sfx::Assist, Place::Flat).delay(0.3));
            }
            _ => {}
        }
    }
}

/// What the commentator says about it.
fn words(
    what: Announcement,
    me: Option<(SlotId, u8)>,
    config: &MatchConfig,
    leader: &Leader,
) -> Option<Wish> {
    let mine = |slot: SlotId| me.is_some_and(|(own, _)| own == slot);
    let ours = |team: u8| me.is_some_and(|(_, own)| own == team);
    let by_team = |team: u8, lines: [&'static str; 2]| lines[usize::from(team.min(1))];
    Some(match what {
        Announcement::Countdown(3) => Wish::new("countdown_3", 8).fresh(0.4),
        Announcement::Countdown(2) => Wish::new("countdown_2", 8).fresh(0.4),
        Announcement::Countdown(1) => Wish::new("countdown_1", 8).fresh(0.4),
        Announcement::Countdown(_) => return None,
        Announcement::Go => Wish::new("go", 8).fresh(0.6),
        Announcement::FirstWreck { .. } => Wish::new("first_wreck", 5).after(0.4),
        Announcement::Streak { by, count } if mine(by) => {
            let occasion = match count {
                0..=2 => "streak_2",
                3 => "streak_3",
                4 => "streak_4",
                5 => "streak_5",
                _ => "streak_more",
            };
            Wish::new(occasion, 6).after(0.4)
        }
        Announcement::StreakEnded { of, by, .. } if mine(of) || by.is_some_and(mine) => {
            Wish::new("streak_ended", 5).after(0.5)
        }
        Announcement::LeadTaken { by } if mine(by) => Wish::new("lead_gained", 5).after(0.8),
        Announcement::LeadTaken { .. } if leader.slot.is_some_and(mine) => {
            Wish::new("lead_lost", 5).after(0.8)
        }
        Announcement::LeadTaken { .. } => Wish::new("lead_changed", 2).after(0.8),
        Announcement::TeamLeadTaken { team } => {
            let occasion = by_team(team, ["lead_marmalade", "lead_blueberry"]);
            Wish::new(occasion, 5).after(0.8)
        }
        Announcement::ZoneMoving => Wish::new("zone_moving", 4),
        Announcement::ZoneMoved { .. } => Wish::new("zone_moved", 5).after(0.4),
        Announcement::ZoneTaken { team } => {
            let occasion = by_team(team, ["zone_marmalade", "zone_blueberry"]);
            Wish::new(occasion, 3).after(0.4)
        }
        Announcement::ZoneCaptured { by } if mine(by) => Wish::new("zone_gained", 4).after(0.4),
        Announcement::ZoneCaptured { .. } if leader.zone.is_some_and(mine) => {
            Wish::new("zone_lost", 4).after(0.4)
        }
        Announcement::ZoneCaptured { .. } => Wish::new("zone_captured", 2).after(0.4),
        Announcement::Lap { by, .. } if mine(by) => Wish::new("race_lap", 3).after(0.3),
        Announcement::FastestLap { by } if mine(by) => Wish::new("race_fastest_lap", 5).after(0.5),
        Announcement::FinalLap { by } if mine(by) => Wish::new("race_final_lap", 6).after(0.4),
        Announcement::Finished { by, place } if mine(by) => {
            let occasion = match place {
                1 => "race_finish_1",
                2 => "race_finish_2",
                3 => "race_finish_3",
                _ => "race_finish_other",
            };
            Wish::new(occasion, 8).after(0.5).fresh(4.0)
        }
        Announcement::OneMinuteLeft => {
            let double = config.mode == GameMode::TeamDemolition;
            let occasion = if double {
                "clock_double"
            } else {
                "clock_one_minute"
            };
            Wish::new(occasion, 7).after(0.5)
        }
        Announcement::SuddenDeath => Wish::new("clock_sudden_death", 8).after(0.5),
        Announcement::MatchOver { winner, team } => {
            // After a race the finish line has said it already.
            if config.mode == GameMode::RaceToKill {
                return None;
            }
            let occasion = match (winner, team) {
                (Some(winner), _) if mine(winner) => "result_victory",
                (_, Some(team)) if ours(team) => "result_victory",
                (_, Some(team)) => by_team(team, ["result_marmalade", "result_blueberry"]),
                (Some(_), None) => "result_defeat",
                (None, None) => "result_draw",
            };
            Wish::new(occasion, 9).after(1.0).fresh(6.0)
        }
        Announcement::Joined { slot } if !mine(slot) => Wish::new("joined", 1),
        Announcement::Left { slot } if !mine(slot) => Wish::new("left", 1),
        Announcement::Streak { .. }
        | Announcement::StreakEnded { .. }
        | Announcement::Lap { .. }
        | Announcement::FastestLap { .. }
        | Announcement::FinalLap { .. }
        | Announcement::Finished { .. }
        | Announcement::Joined { .. }
        | Announcement::Left { .. } => return None,
    })
}

/// Sound, pitch, loudness in dB, seconds to wait.
type Signal = (Sfx, f32, f32, f32);

fn signal(what: Announcement, me: Option<(SlotId, u8)>, leader: &mut Leader) -> Vec<Signal> {
    let mine = |slot: SlotId| me.is_some_and(|(own, _)| own == slot);
    let ours = |team: u8| me.is_some_and(|(_, own)| own == team);
    let plain = |sfx| vec![(sfx, 1.0, 0.0, 0.0)];
    match what {
        Announcement::Countdown(_) => plain(Sfx::Countdown),
        Announcement::Go => {
            *leader = Leader::default();
            plain(Sfx::Go)
        }
        Announcement::FirstWreck { by } => {
            vec![(Sfx::Streak, 1.0, if mine(by) { 0.0 } else { -6.0 }, 0.35)]
        }
        Announcement::Streak { by, count } if mine(by) => {
            // Every step of the streak is one note higher.
            let up = f32::from(count.clamp(2, 9) - 2);
            vec![(Sfx::Streak, semitones(up), 0.0, 0.35)]
        }
        Announcement::StreakEnded { by, .. } if by.is_some_and(mine) => {
            vec![(Sfx::Streak, semitones(-3.0), -2.0, 0.35)]
        }
        Announcement::LeadTaken { by } => {
            let lost = leader.slot.is_some_and(mine);
            leader.slot = Some(by);
            if mine(by) {
                vec![(Sfx::LeadWon, 1.0, 0.0, 0.7)]
            } else if lost {
                vec![(Sfx::LeadLost, 1.0, 0.0, 0.7)]
            } else {
                Vec::new()
            }
        }
        Announcement::TeamLeadTaken { team } => {
            let lost = leader.team.is_some_and(ours);
            leader.team = Some(team);
            if ours(team) {
                vec![(Sfx::LeadWon, 1.0, 0.0, 0.7)]
            } else if lost {
                vec![(Sfx::LeadLost, 1.0, 0.0, 0.7)]
            } else {
                Vec::new()
            }
        }
        Announcement::ZoneMoving => plain(Sfx::ZoneWarn),
        Announcement::ZoneMoved { .. } => plain(Sfx::ZoneMove),
        Announcement::ZoneTaken { team } => zone(ours(team)),
        Announcement::ZoneCaptured { by } => {
            let lost = leader.zone.is_some_and(mine) && !mine(by);
            leader.zone = Some(by);
            if lost || mine(by) {
                zone(mine(by))
            } else {
                Vec::new()
            }
        }
        Announcement::Lap { by, .. } if mine(by) => plain(Sfx::Lap),
        Announcement::FastestLap { by } if mine(by) => {
            vec![(Sfx::Lap, semitones(4.0), 0.0, 0.45)]
        }
        Announcement::FinalLap { by } if mine(by) => vec![(Sfx::FinalLap, 1.0, 0.0, 0.15)],
        Announcement::Finished { by, place } if mine(by) => {
            let sfx = if place <= 3 {
                Sfx::Victory
            } else {
                Sfx::LeadLost
            };
            vec![(Sfx::Finish, 1.0, 0.0, 0.0), (sfx, 1.0, 0.0, 1.0)]
        }
        Announcement::OneMinuteLeft => plain(Sfx::OneMinute),
        Announcement::SuddenDeath => plain(Sfx::SuddenDeath),
        Announcement::MatchOver { winner, team } => {
            let won = winner.is_some_and(mine) || team.is_some_and(ours);
            let sfx = match (won, winner, team) {
                (true, ..) => Sfx::Victory,
                (false, None, None) => Sfx::Draw,
                _ => Sfx::Defeat,
            };
            vec![(Sfx::MatchEnd, 1.0, 0.0, 0.0), (sfx, 1.0, 0.0, 1.25)]
        }
        Announcement::Joined { slot } | Announcement::Left { slot } if !mine(slot) => {
            plain(Sfx::UiToast)
        }
        Announcement::Streak { .. }
        | Announcement::StreakEnded { .. }
        | Announcement::Lap { .. }
        | Announcement::FastestLap { .. }
        | Announcement::FinalLap { .. }
        | Announcement::Finished { .. }
        | Announcement::Joined { .. }
        | Announcement::Left { .. } => Vec::new(),
    }
}

fn zone(ours: bool) -> Vec<Signal> {
    if ours {
        vec![(Sfx::ZoneTake, 1.0, 0.0, 0.0)]
    } else {
        vec![(Sfx::ZoneLost, 1.0, 0.0, 0.0)]
    }
}

/// What the player has been through, to notice what is new.
#[derive(Default)]
pub struct Lately {
    gate: u8,
    rank: u8,
    wrong_way: Alarm,
    nags: Nags,
    zone_second: u32,
    clock: f32,
    introduced: bool,
    flying: bool,
    worried: bool,
}

/// Things about the player's own match that nobody announces: gates, places won, the last seconds,
/// long jumps.
pub fn watch(
    time: Res<Time>,
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    me: Query<&Score, With<LocalPlayer>>,
    car: Query<(&VehicleState, &Health), With<LocalVehicle>>,
    mut stage: ResMut<Stage>,
    mut voice: ResMut<Commentator>,
    mut lately: Local<Lately>,
) {
    if state.phase != MatchPhase::Live {
        if matches!(state.phase, MatchPhase::Idle | MatchPhase::Countdown) {
            *lately = Lately::default();
        }
        return;
    }
    let mut signal = |sfx| stage.play(Shot::new(sfx, Place::Flat));
    if !lately.introduced {
        lately.introduced = true;
        let occasion = match config.mode {
            GameMode::Deathmatch => "mode_deathmatch",
            GameMode::TeamDemolition => "mode_teams",
            GameMode::KingOfTheDresser => "mode_king",
            GameMode::RaceToKill => "mode_race",
        };
        // First everybody hears motors and the band.
        voice.say(Wish::new(occasion, 5).after(4.6).fresh(4.0));
    }
    let left = state.clock.ceil();
    if state.clock < LAST_SECONDS && state.clock > 0.0 && left < lately.clock {
        signal(Sfx::ClockTickLoud);
    }
    lately.clock = left;
    if let Some(score) = me.iter().next() {
        if config.mode == GameMode::RaceToKill {
            if score.gate != lately.gate {
                signal(Sfx::Gate);
            }
            if lately.rank > 0 && score.rank < lately.rank && score.finish == 0 {
                voice.maybe(0.5, Wish::new("race_overtake", 2).after(0.2));
            }
            // A car that spins faces the wrong way several times in a second.
            if lately.wrong_way.begins(score.wrong_way, time.delta_secs()) {
                signal(Sfx::WrongWay);
                voice.say(Wish::new("race_wrong_way", 5).after(0.3));
            }
        }
        lately.gate = score.gate;
        lately.rank = score.rank;
        let second = score.zone_seconds as u32;
        // The first points are heard, the rest of a long stay is quiet.
        if second > lately.zone_second
            && let Some(level) = quieter(lately.nags.age(About::Zone, time.elapsed_secs()))
        {
            stage.play(Shot::new(Sfx::ZoneScore, Place::Flat).level(level));
        }
        lately.zone_second = second;
    }
    let Ok((car, health)) = car.single() else {
        return;
    };
    let flying = car.air_time > BIG_JUMP;
    if flying && !lately.flying {
        voice.maybe(0.6, Wish::new("big_jump", 2).fresh(0.6));
    }
    lately.flying = flying;
    let worried = health.current < WORRY * health.max;
    if worried && !lately.worried {
        voice.say(Wish::new("low_health", 3).after(0.6));
    }
    lately.worried = worried;
}

/// The beep of a car that is about to fall apart.
#[derive(Default)]
pub struct Heartbeat {
    alarm: Alarm,
    /// Half of [`WORRY`] is gone, too.
    desperate: bool,
    /// Seconds until the next beep.
    wait: f32,
}

/// Beeps for a few seconds when the player's car is about to fall apart, and once more when half of
/// what was left is gone as well.
pub fn low_health(
    time: Res<Time>,
    car: Query<&Health, With<LocalVehicle>>,
    mut stage: ResMut<Stage>,
    mut heart: Local<Heartbeat>,
) {
    let share = car.single().map_or(0.0, |h| h.current / h.max.max(1.0));
    let weak = share > 0.0 && share <= WORRY;
    let desperate = weak && share <= 0.5 * WORRY;
    if desperate && !heart.desperate {
        heart.alarm = Alarm::default();
    }
    heart.desperate = desperate;
    let dt = time.delta_secs();
    let Some(level) = heart.alarm.follow(weak, dt) else {
        heart.wait = 0.0;
        return;
    };
    heart.wait -= dt;
    if heart.wait <= 0.0 {
        let urgency = 1.0 - share / WORRY;
        heart.wait = 1.0 / lerp(PULSE.0, PULSE.1, urgency);
        let beep = Shot::new(Sfx::LowHealth, Place::Flat);
        stage.play(beep.pitch(1.0 + 0.2 * urgency).level(level));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: Option<(SlotId, u8)> = Some((SlotId(2), 1));

    #[test]
    fn losing_the_lead_sounds_only_if_it_was_mine() {
        let mut leader = Leader::default();
        let mut taken = |slot| {
            let by = SlotId(slot);
            signal(Announcement::LeadTaken { by }, ME, &mut leader)
        };
        assert!(taken(5).is_empty());
        assert_eq!(taken(2)[0].0, Sfx::LeadWon);
        assert_eq!(taken(5)[0].0, Sfx::LeadLost);
        assert!(taken(6).is_empty());
    }

    #[test]
    fn my_team_winning_is_my_victory() {
        let over = |team| {
            let what = Announcement::MatchOver { winner: None, team };
            signal(what, ME, &mut Leader::default())
        };
        assert!(over(Some(1)).iter().any(|s| s.0 == Sfx::Victory));
        assert!(over(Some(0)).iter().any(|s| s.0 == Sfx::Defeat));
    }

    #[test]
    fn other_peoples_laps_are_silent() {
        let lap = |slot| {
            let what = Announcement::Lap {
                by: SlotId(slot),
                lap: 2,
            };
            signal(what, ME, &mut Leader::default())
        };
        assert!(lap(3).is_empty() && lap(2).len() == 1);
    }
}
