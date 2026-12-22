//! Adds up what a series of matches of one kind was like.

use avian3d::prelude::Position;
use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::BTreeMap;
use std::time::Duration;

/// Put backs closer together than this count as one place.
const PLACE: f32 = 25.0;
/// A car that lasts no longer than this had no chance.
const NO_CHANCE: f32 = 5.0;
/// Standing within this many units for this many seconds is worth a look.
const STILL: f32 = 5.0;
const STILL_SECONDS: f32 = 15.0;

/// What one kind of match added up to.
#[derive(Resource, Default)]
pub struct Tally {
    /// Print calls, wrecks and put backs as they happen.
    story: bool,
    lengths: Vec<f32>,
    ends: BTreeMap<&'static str, u32>,
    /// Places where cars were put back or fell out of the room.
    trouble: Vec<Vec3>,
    /// Where every car stands and for how long, and who stood too long: seconds, place, car.
    anchors: BTreeMap<SlotId, (Vec3, f32)>,
    naps: Vec<(f32, Vec3, &'static str)>,
    /// Seconds the capture zone was held, contested and empty.
    zone: [f32; 3],
    /// Per weapon: wrecks, damage, shots, hits.
    weapons: BTreeMap<String, (u32, f32, u32, u32)>,
    /// Per class: seats, sum of places, wrecks, deaths, units driven.
    classes: BTreeMap<&'static str, (u32, u32, u32, u32, f32)>,
    best_laps: Vec<(f32, &'static str)>,
    home: Vec<u32>,
    winning_scores: Vec<u32>,
    team_wins: [u32; 2],
    /// Points between the winner and the runner-up.
    margins: Vec<u32>,
    /// When the present car of every slot appeared, and how long the wrecked ones lasted.
    born: BTreeMap<SlotId, f32>,
    lives: Vec<f32>,
    calls: BTreeMap<String, u32>,
}

pub fn watch(
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    mut tally: ResMut<Tally>,
    seats: Query<(&Combatant, &Score, &Loadout)>,
    cars: Query<(&Vehicle, &Position, &DriveInput)>,
    mut cues: MessageReader<FxCue>,
) {
    if state.phase == MatchPhase::Live && config.mode == GameMode::KingOfTheDresser {
        let kind = match (state.zone_contested, state.zone_owner) {
            (true, _) => 1,
            (false, Some(_)) => 0,
            (false, None) => 2,
        };
        tally.zone[kind] += TICK;
    }
    let story = tally.story;
    if state.phase == MatchPhase::Live {
        for (vehicle, position, input) in &cars {
            let shell = vehicle.shell.spec().name;
            let (anchor, still) = tally
                .anchors
                .entry(vehicle.slot)
                .or_insert((position.0, 0.0));
            if anchor.distance(position.0) < STILL {
                *still += TICK;
                if story && (*still / 10.0).fract() < TICK / 10.0 && *still > 9.0 {
                    println!(
                        "  {:6.1}  {shell} (seat {}) stands at {:.0?} for {still:.0} s, throttle {:.1}",
                        state.elapsed, vehicle.slot.0, position.0, input.throttle
                    );
                }
                continue;
            }
            let nap = (*still, *anchor, shell);
            (*anchor, *still) = (position.0, 0.0);
            if nap.0 > STILL_SECONDS {
                tally.naps.push(nap);
            }
        }
    }
    for cue in cues.read() {
        if story {
            tell(cue, state.elapsed, &seats);
        }
        match *cue {
            FxCue::PutBack { from, .. } => tally.trouble.push(from),
            FxCue::Spawned { slot, .. } => {
                tally.born.insert(slot, state.elapsed);
            }
            FxCue::Wrecked { slot, .. } => {
                if let Some((place, still)) = tally.anchors.remove(&slot)
                    && still > STILL_SECONDS
                {
                    tally.naps.push((still, place, "wrecked there"));
                }
                if let Some(born) = tally.born.remove(&slot) {
                    tally.lives.push(state.elapsed - born);
                }
            }
            FxCue::Announce(call) => {
                let text = format!("{call:?}");
                let name = text.split([' ', '(']).next().unwrap_or_default();
                *tally.calls.entry(name.to_owned()).or_default() += 1;
            }
            _ => {}
        }
    }
}

/// One line for everything that matters to the course of the match.
fn tell(cue: &FxCue, now: f32, seats: &Query<(&Combatant, &Score, &Loadout)>) {
    let who = |slot: SlotId| {
        seats.iter().find(|s| s.0.slot == slot).map_or_else(
            || format!("seat {}", slot.0),
            |(seat, score, loadout)| {
                let shell = loadout.shell.spec().name;
                format!("{} ({shell}, gate {})", seat.name, score.gate)
            },
        )
    };
    let at = |p: Vec3| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z);
    let line = match *cue {
        FxCue::PutBack { slot, from, point } => {
            format!("{} put back from {} to {}", who(slot), at(from), at(point))
        }
        FxCue::Wrecked {
            slot,
            by,
            source,
            point,
        } => {
            let by = by.map_or("nobody".to_owned(), who);
            format!("{} wrecked by {by}, {source:?}, {}", who(slot), at(point))
        }
        FxCue::Announce(call) => format!("{call:?}"),
        _ => return,
    };
    println!("  {now:6.1}  {line}");
}

/// The most frequent places in a list of points.
fn places(points: impl Iterator<Item = Vec3>) -> Vec<(Vec3, u32)> {
    let mut places: Vec<(Vec3, u32)> = Vec::new();
    for p in points {
        match places.iter_mut().find(|(q, _)| q.distance(p) < PLACE) {
            Some((_, count)) => *count += 1,
            None => places.push((p, 1)),
        }
    }
    places.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    places
}

impl Tally {
    pub fn new(story: bool) -> Self {
        Self { story, ..default() }
    }

    pub fn add(&mut self, config: &MatchConfig, results: &MatchResults) {
        self.born.clear();
        for (_, (place, still)) in std::mem::take(&mut self.anchors) {
            if still > STILL_SECONDS {
                self.naps.push((still, place, "until the end"));
            }
        }
        self.lengths.push(results.seconds);
        let limit = config.score_limit;
        let points = |place: usize| results.seats.get(place).map_or(0, |s| s.score.points);
        let (best, second) = if results.has_teams {
            let [a, b] = results.team_score;
            (a.max(b), a.min(b))
        } else {
            (points(0), points(1))
        };
        self.winning_scores.push(best);
        if let Some(team) = results.winning_team {
            self.team_wins[team as usize & 1] += 1;
        }
        self.margins.push(best.saturating_sub(second));
        let home = results.seats.iter().filter(|s| s.score.finish > 0).count();
        self.home.push(home as u32);
        let end = if results.sudden_death {
            "sudden death"
        } else if config.mode == GameMode::RaceToKill && home > 0 {
            "finish line"
        } else if limit > 0 && best >= limit {
            "score limit"
        } else {
            "time"
        };
        *self.ends.entry(end).or_default() += 1;
        for seat in &results.seats {
            let class = seat.loadout.shell.class().label();
            let row = self.classes.entry(class).or_default();
            row.0 += 1;
            row.1 += u32::from(seat.place);
            row.2 += u32::from(seat.score.wrecks);
            row.3 += u32::from(seat.score.deaths);
            row.4 += seat.stats.distance;
            if seat.score.best_lap > 0.0 {
                self.best_laps.push((seat.score.best_lap, class));
            }
            for weapon in &seat.stats.weapons {
                let name = match weapon.source {
                    DamageSource::Primary(w) => format!("{w:?}"),
                    DamageSource::Secondary(w) => format!("{w:?}"),
                    other => format!("{other:?}"),
                };
                let row = self.weapons.entry(name).or_default();
                row.0 += u32::from(weapon.wrecks);
                row.1 += weapon.damage;
                row.2 += weapon.shots;
                row.3 += weapon.hits;
            }
        }
    }

    pub fn print(&self, name: &str, took: Duration) {
        let seconds: f32 = self.lengths.iter().sum();
        let minutes = seconds / 60.0;
        println!(
            "\n{name}: {} matches, {seconds:.0} s of play in {:.0} s",
            self.lengths.len(),
            took.as_secs_f32()
        );
        println!("  length    {} s", spread(self.lengths.iter().copied()));
        println!("  ended by  {:?}", self.ends);
        println!(
            "  winner    {} points, ahead by {}",
            spread(self.winning_scores.iter().map(|s| *s as f32)),
            spread(self.margins.iter().map(|s| *s as f32))
        );
        if self.team_wins != [0, 0] {
            println!("  teams     won {:?}", self.team_wins);
        }
        let wrecks: u32 = self.classes.values().map(|c| c.3).sum();
        let seats: u32 = self.classes.values().map(|c| c.0).sum();
        let per_match = seats as f32 / self.lengths.len().max(1) as f32;
        println!(
            "  wrecks    {:.1} a minute, a car lasts {:.0} s",
            wrecks as f32 / minutes,
            seconds * per_match / wrecks.max(1) as f32
        );
        let short = self.lives.iter().filter(|life| **life < NO_CHANCE).count();
        println!(
            "  bad luck  {:.0} % of the wrecks within {NO_CHANCE:.0} s of a new car",
            100.0 * short as f32 / self.lives.len().max(1) as f32
        );
        if self.zone[0] + self.zone[1] > 0.0 {
            let total: f32 = self.zone.iter().sum();
            let [held, contested, empty] = self.zone.map(|z| z / total * 100.0);
            println!(
                "  zone      held {held:.0} %, contested {contested:.0} %, empty {empty:.0} %"
            );
        }
        if !self.best_laps.is_empty() {
            println!(
                "  best laps {} s, {} home at the end",
                spread(self.best_laps.iter().map(|l| l.0)),
                spread(self.home.iter().map(|h| *h as f32))
            );
        }
        println!("  class              place  wrecks  deaths  units/min  best lap");
        for (class, (seats, places, wrecks, deaths, distance)) in &self.classes {
            let each = |sum: f32| sum / *seats as f32;
            let laps = self.best_laps.iter().filter(|l| l.1 == *class);
            let lap = laps.map(|l| l.0).fold(f32::INFINITY, f32::min);
            println!(
                "    {class:16} {:5.1} {:7.1} {:7.1} {:10.0} {:9}",
                each(*places as f32),
                each(*wrecks as f32),
                each(*deaths as f32),
                each(*distance) * self.lengths.len() as f32 / minutes,
                if lap.is_finite() {
                    format!("{lap:.1}")
                } else {
                    String::new()
                }
            );
        }
        println!("  weapon             wrecks   damage   shots  hits");
        let mut weapons: Vec<_> = self.weapons.iter().collect();
        weapons.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.total_cmp(&a.1.1)));
        for (weapon, (wrecks, damage, shots, hits)) in weapons {
            let share = if *shots > 0 {
                format!("{:.0} %", 100.0 * *hits as f32 / *shots as f32)
            } else {
                String::new()
            };
            println!("    {weapon:16} {wrecks:6} {damage:8.0} {shots:7} {share:>5}");
        }
        let calls: Vec<String> = self
            .calls
            .iter()
            .map(|(name, count)| format!("{name} {:.1}", *count as f32 / minutes))
            .collect();
        println!("  calls     a minute: {}", calls.join(", "));
        println!("  put back  {} times", self.trouble.len());
        for (p, count) in places(self.trouble.iter().copied()).iter().take(8) {
            println!("    {count:3}x near ({:.0}, {:.0}, {:.0})", p.x, p.y, p.z);
        }
        let mut naps = self.naps.clone();
        naps.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!(
            "  stood     still for {STILL_SECONDS:.0} s {} times",
            naps.len()
        );
        for (seconds, p, shell) in naps.iter().take(8) {
            println!(
                "    {seconds:4.0} s at ({:.0}, {:.0}, {:.0}), {shell}",
                p.x, p.y, p.z
            );
        }
    }
}

/// Average, least and most.
fn spread(values: impl Iterator<Item = f32> + Clone) -> String {
    let count = values.clone().count().max(1) as f32;
    let sum: f32 = values.clone().sum();
    let least = values.clone().fold(f32::INFINITY, f32::min);
    let most = values.fold(f32::NEG_INFINITY, f32::max);
    format!("{:.0} ({least:.0} to {most:.0})", sum / count)
}

pub fn table(results: &MatchResults) {
    if results.has_teams {
        println!("    {:?}", results.team_score);
    }
    for seat in &results.seats {
        let (score, stats) = (&seat.score, &seat.stats);
        println!(
            "    {:2} {} {:18} {:16} {:3} pts {:3} w {:3} d {:2} a  streak {:2}  dealt {:5.0}  aim {:3.0} %  {:6.0} u  air {:4.1} s",
            seat.place,
            if results.has_teams {
                ["O", "B"][seat.team as usize & 1]
            } else {
                " "
            },
            seat.name,
            seat.loadout.name,
            score.points,
            score.wrecks,
            score.deaths,
            score.assists,
            score.best_streak,
            stats.damage_dealt,
            stats.accuracy().unwrap_or_default() * 100.0,
            stats.distance,
            stats.air_time,
        );
    }
    for award in &results.awards {
        let name = results.seat(award.slot).map_or("?", |s| &s.name);
        println!("    {}: {name}. {}", award.title(), award.line);
    }
}
