//! Prizes nobody asked for. Handed out on the results screen for the numbers in
//! [`SeatStats`](super::SeatStats).

use super::config::GameMode;
use super::results::{MatchResults, SeatResult};
use crate::combat::DamageSource;
use crate::loadout::SecondaryWeapon;
use crate::units::{SCALE, scale_kmh};
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// More than this and nobody reads them.
const MOST_AWARDS: usize = 8;
const MOST_PER_SEAT: usize = 2;
/// People want to read about themselves: their awards move up the list by this factor.
const PEOPLE_FIRST: f32 = 1.3;

/// One prize, ready to show.
#[derive(Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
pub struct Award {
    pub kind: AwardKind,
    pub slot: SlotId,
    /// The reason in one sentence, with the numbers in it.
    pub line: String,
}

impl Award {
    pub fn title(&self) -> &'static str {
        self.kind.title()
    }
}

/// What a prize is for. The results screen can pick an icon by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum AwardKind {
    Nap,
    Carpet,
    Flying,
    Falling,
    MostWrecked,
    Assists,
    WorstAim,
    BestAim,
    DamageTaken,
    BesideThePoint,
    Peaceful,
    Crushing,
    Ramming,
    TopSpeed,
    Pickups,
    WrongWay,
    UpsideDown,
    Grudge,
    FriendlyFire,
    Streak,
    Loitering,
    Fire,
    Mines,
    Untouched,
    Mileage,
    FastestLap,
}

impl AwardKind {
    pub const ALL: [Self; 26] = [
        Self::Nap,
        Self::Carpet,
        Self::Flying,
        Self::Falling,
        Self::MostWrecked,
        Self::Assists,
        Self::WorstAim,
        Self::BestAim,
        Self::DamageTaken,
        Self::BesideThePoint,
        Self::Peaceful,
        Self::Crushing,
        Self::Ramming,
        Self::TopSpeed,
        Self::Pickups,
        Self::WrongWay,
        Self::UpsideDown,
        Self::Grudge,
        Self::FriendlyFire,
        Self::Streak,
        Self::Loitering,
        Self::Fire,
        Self::Mines,
        Self::Untouched,
        Self::Mileage,
        Self::FastestLap,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Nap => "Longest Nap",
            Self::Carpet => "Most Carpet Eaten",
            Self::Flying => "Frequent Flyer",
            Self::Falling => "Gravity Inspector",
            Self::MostWrecked => "Welcome Mat",
            Self::Assists => "Always the Bridesmaid",
            Self::WorstAim => "Interior Decorator",
            Self::BestAim => "Steady Hands",
            Self::DamageTaken => "Crash Test Dummy",
            Self::BesideThePoint => "Missed the Point",
            Self::Peaceful => "Here for the Scenery",
            Self::Crushing => "Flat-Pack Specialist",
            Self::Ramming => "Personal Space Issues",
            Self::TopSpeed => "School Zone Offender",
            Self::Pickups => "Finders Keepers",
            Self::WrongWay => "The Scenic Route",
            Self::UpsideDown => "Turtle Impression",
            Self::Grudge => "It Got Personal",
            Self::FriendlyFire => "Team Player, Allegedly",
            Self::Streak => "Do Not Disturb",
            Self::Loitering => "Loitering With Intent",
            Self::Fire => "Smoke Alarm Tester",
            Self::Mines => "Never Tidies Up",
            Self::Untouched => "Mint in Box",
            Self::Mileage => "Long Way to Nowhere",
            Self::FastestLap => "Late for Dinner",
        }
    }
}

/// Distance in kilometres of the full-size world the toys believe in.
fn scale_km(units: f32) -> f32 {
    units * SCALE / 100_000.0
}

/// Whether a seat did enough of something to be told about it: how remarkable it is (1 = clearly, and
/// more of the same is always more remarkable), and the line for the results screen.
fn claim(kind: AwardKind, seat: &SeatResult, results: &MatchResults) -> Option<(f32, String)> {
    let (score, stats) = (&seat.score, &seat.stats);
    let race = results.mode == GameMode::RaceToKill;
    let king = results.mode == GameMode::KingOfTheDresser;
    // Remarkable from `least` on, clearly so at `clear`.
    let enough = |value: f32, least: f32, clear: f32| (value >= least).then_some(value / clear);
    let (wrecks, deaths) = (f32::from(score.wrecks), f32::from(score.deaths));
    match kind {
        AwardKind::Nap => {
            let nap = stats.longest_nap;
            enough(nap, 6.0, 12.0)
                .map(|i| (i, format!("{nap:.0} seconds without turning a wheel.")))
        }
        AwardKind::Carpet => {
            let km = scale_km(stats.carpet);
            enough(km, 1.0, 4.0).map(|i| {
                (
                    i,
                    format!("{km:.1} scale kilometres of shag. None of it vacuumed."),
                )
            })
        }
        AwardKind::Flying => {
            let air = stats.air_time;
            enough(air, 12.0, 40.0).map(|i| {
                let line = format!("{air:.0} seconds in the air. The landings are under review.");
                (i, line)
            })
        }
        AwardKind::Falling => {
            let falls = stats.falls;
            enough(f32::from(falls), 2.0, 3.0).map(|i| {
                (
                    i,
                    format!("Fell {falls} times. The floor was there every time."),
                )
            })
        }
        AwardKind::MostWrecked => enough(deaths, 5.0, 9.0).map(|i| {
            let line = format!("{} cars used up. The warranty is void.", score.deaths);
            (i, line)
        }),
        AwardKind::Assists => enough(f32::from(score.assists), 3.0, 4.0)
            .filter(|_| score.assists > score.wrecks)
            .map(|i| {
                let line = format!(
                    "{} assists, {}. Somebody else always caught the bouquet.",
                    score.assists,
                    count(score.wrecks, "wreck")
                );
                (i, line)
            }),
        AwardKind::WorstAim => stats
            .accuracy()
            .filter(|a| stats.shots >= 60 && *a < 0.25)
            .map(|a| {
                let line = format!("{:.0} % on target. The wallpaper took the rest.", a * 100.0);
                (1.5 - 4.0 * a, line)
            }),
        AwardKind::BestAim => stats
            .accuracy()
            .filter(|a| stats.shots >= 30 && *a > 0.45)
            .map(|a| {
                let line = format!(
                    "{:.0} % on target. Nobody asks about the others.",
                    a * 100.0
                );
                (a * 1.6, line)
            }),
        AwardKind::DamageTaken => {
            let taken = stats.damage_taken;
            enough(taken, 400.0, 1000.0).map(|i| {
                let line = format!("Took {taken:.0} damage and learned nothing from it.");
                (i, line)
            })
        }
        AwardKind::BesideThePoint => {
            (king && score.wrecks >= 4 && score.zone_seconds < 5.0).then(|| {
                let line = format!(
                    "{} wrecks, {:.0} seconds in the zone. The zone was the other thing.",
                    score.wrecks, score.zone_seconds
                );
                (wrecks / 4.0, line)
            })
        }
        AwardKind::Peaceful => {
            let calm = !race && score.wrecks == 0 && stats.damage_dealt < 60.0;
            (calm && results.seconds >= 90.0).then(|| {
                let line = format!(
                    "{:.0} damage dealt all match. Lovely room, though.",
                    stats.damage_dealt
                );
                (1.4 - stats.damage_dealt / 100.0, line)
            })
        }
        AwardKind::Crushing => by_weapon(seat, DamageSource::Crush)
            .map(|(i, n)| (i, format!("{n} opponents now fit in an envelope."))),
        AwardKind::Ramming => by_weapon(seat, DamageSource::Ram).map(|(i, n)| {
            (
                i,
                format!("{n} wrecks by bumper. Shooting felt impersonal."),
            )
        }),
        AwardKind::Fire => by_weapon(seat, DamageSource::Fire).map(|(i, n)| {
            (
                i,
                format!("{n} wrecks by fire. The alarm has no batteries."),
            )
        }),
        AwardKind::Mines => by_weapon(seat, DamageSource::Secondary(SecondaryWeapon::CapMines))
            .map(|(i, n)| {
                (
                    i,
                    format!("{n} wrecks with things left lying on the floor."),
                )
            }),
        AwardKind::TopSpeed => {
            let speed = stats.top_speed;
            enough(speed, 85.0, 130.0).map(|i| {
                let line = format!("{:.0} scale km/h, indoors.", scale_kmh(speed));
                (i, line)
            })
        }
        AwardKind::Pickups => enough(f32::from(stats.pickups), 6.0, 12.0).map(|i| {
            (
                i,
                format!("{} pickups. Left a receipt for none.", stats.pickups),
            )
        }),
        AwardKind::WrongWay => {
            let wrong = stats.wrong_way;
            enough(wrong, 5.0, 12.0).map(|i| {
                let line = format!("{wrong:.0} seconds the wrong way. Good views, though.");
                (i, line)
            })
        }
        AwardKind::UpsideDown => {
            let roof = stats.upside_down;
            enough(roof, 6.0, 14.0)
                .map(|i| (i, format!("{roof:.0} seconds on the roof, wheels turning.")))
        }
        AwardKind::Grudge => stats.victim.and_then(|(victim, times)| {
            let name = &results.seat(victim)?.name;
            enough(f32::from(times), 3.0, 4.0).map(|i| {
                (
                    i,
                    format!("Wrecked {name} {times} times. They should talk."),
                )
            })
        }),
        AwardKind::FriendlyFire => enough(f32::from(stats.team_wrecks), 1.0, 1.0).map(|i| {
            let line = format!(
                "{} wrecked. They wore the right colour and the wrong face.",
                count(stats.team_wrecks, "team mate")
            );
            (i, line)
        }),
        AwardKind::Streak => enough(f32::from(score.best_streak), 4.0, 5.0).map(|i| {
            (
                i,
                format!("{} wrecks without stopping for repairs.", score.best_streak),
            )
        }),
        AwardKind::Loitering => {
            let held = score.zone_seconds;
            enough(held, 20.0, 45.0).filter(|_| king).map(|i| {
                (
                    i,
                    format!("{held:.0} seconds in the zone. Should be paying rent."),
                )
            })
        }
        AwardKind::Untouched => (score.deaths == 0 && results.seconds >= 120.0).then(|| {
            let line = "Never wrecked. Worth more with the original box.".to_owned();
            (1.6 + wrecks / 20.0, line)
        }),
        AwardKind::Mileage => {
            let km = scale_km(stats.distance);
            enough(km, 6.0, 14.0)
                .filter(|_| !race && score.wrecks <= 1)
                .map(|i| {
                    let line = format!(
                        "{km:.1} scale kilometres and {} to show for it.",
                        count(score.wrecks, "wreck")
                    );
                    (i, line)
                })
        }
        AwardKind::FastestLap => (race && score.best_lap > 0.0).then(|| {
            let line = format!(
                "One lap in {:.1} seconds. Dinner was getting cold.",
                score.best_lap
            );
            // The shortest time has to come first.
            (1.0 + 10.0 / score.best_lap.max(1.0), line)
        }),
    }
}

/// Wrecks by one weapon or effect. Two are a hobby.
fn by_weapon(seat: &SeatResult, source: DamageSource) -> Option<(f32, u16)> {
    let wrecks = seat.stats.wrecks_by(source);
    (wrecks >= 2).then_some((f32::from(wrecks) / 2.0, wrecks))
}

/// "no wrecks", "1 wreck", "3 wrecks".
fn count(number: u16, what: &str) -> String {
    match number {
        0 => format!("no {what}s"),
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

/// Every award goes to the seat that did most of its thing, or to nobody. The most remarkable ones
/// make the list.
pub(super) fn hand_out(results: &MatchResults) -> Vec<Award> {
    let mut winners: Vec<(f32, Award)> = AwardKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let mut best: Option<(f32, Award, bool)> = None;
            for seat in &results.seats {
                let Some((interest, line)) = claim(kind, seat, results) else {
                    continue;
                };
                if best.as_ref().is_none_or(|(most, ..)| interest > *most) {
                    let slot = seat.slot;
                    best = Some((interest, Award { kind, slot, line }, seat.is_bot));
                }
            }
            best.map(|(interest, award, is_bot)| {
                let weight = if is_bot { 1.0 } else { PEOPLE_FIRST };
                (interest * weight, award)
            })
        })
        .collect();
    winners.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut awards: Vec<Award> = Vec::new();
    for (_, award) in winners {
        let had = awards.iter().filter(|a| a.slot == award.slot).count();
        if had < MOST_PER_SEAT && awards.len() < MOST_AWARDS {
            awards.push(award);
        }
    }
    awards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::Loadout;
    use crate::modes::{Score, SeatStats};

    fn seat(slot: u8, stats: SeatStats, score: Score) -> SeatResult {
        SeatResult {
            place: slot + 1,
            slot: SlotId(slot),
            name: format!("Driver {slot}"),
            team: 0,
            is_bot: slot > 0,
            loadout: Loadout::default(),
            score,
            stats,
        }
    }

    fn after(mode: GameMode, seats: Vec<SeatResult>) -> MatchResults {
        MatchResults {
            mode,
            seconds: 300.0,
            seats,
            ..default()
        }
    }

    /// Somebody who did nothing worth a word.
    fn plain() -> (SeatStats, Score) {
        let stats = SeatStats {
            damage_dealt: 200.0,
            ..default()
        };
        let score = Score {
            deaths: 2,
            wrecks: 2,
            ..default()
        };
        (stats, score)
    }

    #[test]
    fn an_ordinary_match_gets_no_awards() {
        let seats = (0..12).map(|i| seat(i, plain().0, plain().1)).collect();
        assert_eq!(hand_out(&after(GameMode::Deathmatch, seats)), []);
    }

    #[test]
    fn the_longest_nap_wins_the_longest_nap() {
        let nap = |slot, seconds| {
            let (stats, score) = plain();
            let stats = SeatStats {
                longest_nap: seconds,
                ..stats
            };
            seat(slot, stats, score)
        };
        let seats = vec![nap(0, 12.0), nap(1, 41.2), nap(2, 3.0)];
        let awards = hand_out(&after(GameMode::Deathmatch, seats));
        assert_eq!(awards.len(), 1);
        assert_eq!(awards[0].slot, SlotId(1));
        assert_eq!(awards[0].title(), "Longest Nap");
        assert_eq!(awards[0].line, "41 seconds without turning a wheel.");
    }

    #[test]
    fn nobody_takes_home_more_than_two() {
        let stats = SeatStats {
            longest_nap: 50.0,
            carpet: 9000.0,
            air_time: 90.0,
            falls: 9,
            upside_down: 60.0,
            top_speed: 150.0,
            ..default()
        };
        let (_, score) = plain();
        let seats = vec![seat(0, stats, score), seat(1, plain().0, score)];
        let awards = hand_out(&after(GameMode::Deathmatch, seats));
        assert_eq!(awards.len(), 2);
    }

    #[test]
    fn every_kind_can_be_won_and_reads_well() {
        let mut stats = SeatStats {
            damage_dealt: 10.0,
            damage_taken: 5000.0,
            shots: 100,
            hits: 10,
            distance: 90_000.0,
            carpet: 50_000.0,
            air_time: 100.0,
            longest_air: 3.0,
            top_speed: 140.0,
            longest_nap: 60.0,
            upside_down: 60.0,
            pickups: 30,
            falls: 9,
            resets: 3,
            team_wrecks: 2,
            wrong_way: 60.0,
            victim: Some((SlotId(0), 7)),
            weapons: Vec::new(),
        };
        for source in [
            DamageSource::Crush,
            DamageSource::Ram,
            DamageSource::Fire,
            DamageSource::Secondary(SecondaryWeapon::CapMines),
        ] {
            stats.tally(source).wrecks = 3;
        }
        let busy = Score {
            assists: 9,
            wrecks: 8,
            deaths: 12,
            best_streak: 6,
            zone_seconds: 90.0,
            best_lap: 33.3,
            ..default()
        };
        let quiet = Score {
            best_lap: 33.3,
            ..default()
        };
        let mut sharp = stats.clone();
        sharp.hits = 80;
        let mut won: Vec<(AwardKind, String)> = Vec::new();
        for mode in GameMode::ALL {
            for (stats, score) in [(&stats, busy), (&sharp, busy), (&stats, quiet)] {
                for zone_seconds in [score.zone_seconds, 0.0] {
                    let score = Score {
                        zone_seconds,
                        ..score
                    };
                    let results = after(mode, vec![seat(0, stats.clone(), score)]);
                    won.extend(AwardKind::ALL.into_iter().filter_map(|kind| {
                        claim(kind, &results.seats[0], &results).map(|(_, line)| (kind, line))
                    }));
                }
            }
        }
        for kind in AwardKind::ALL {
            let Some((_, line)) = won.iter().find(|(k, _)| *k == kind) else {
                panic!("nobody can win {kind:?}");
            };
            assert!(line.ends_with('.') && line.len() < 80, "{line}");
        }
    }
}
