//! Who sits where: the grid at the start, bot backfill, balanced teams, and people who come and go
//! while the match runs.

use super::book::{Ledger, SeatBook};
use super::builds;
use super::config::{BotSkill, GameMode, MatchConfig};
use super::names::{self, NamePool};
use super::state::{
    Combatant, JoinMatch, LeaveMatch, LocalPlayer, MatchEntity, MatchPhase, MatchState,
    RespawnTimer, Score, Seat, SeatAssigned, TEAM_COLORS,
};
use super::stats::SeatStats;
use crate::fx::{Announcement, FxCue};
use crate::loadout::{Loadout, PaintJob};
use crate::rng::SimRng;
use crate::shells::VehicleClass;
use crate::vehicle::{MAX_SLOTS, SlotId, Vehicle};
use bevy::prelude::*;

/// Second colour for cars whose own would disappear on the team colour.
const NEUTRAL_ACCENT: [u8; 3] = [245, 240, 226];

/// Two colours closer than this (the three differences added up) look the same across the room.
const ALIKE: u32 = 85;

/// One seat of the grid, decided but not yet in the world.
#[derive(Clone, Debug)]
pub struct Planned {
    pub name: String,
    pub loadout: Loadout,
    pub bot: Option<BotSkill>,
    pub local: bool,
    pub team: u8,
}

/// Decides who sits where. People keep the first seats, in the order they were given; bots fill up
/// to `config.combatants`. In a team match the people are split evenly, and the bots fill the smaller
/// team in such a way that both teams end up with the same mix of classes.
pub fn plan(config: &MatchConfig, requested: &[Seat], rng: &mut SimRng) -> Vec<Planned> {
    let requested = &requested[..requested.len().min(MAX_SLOTS)];
    let total = (config.combatants as usize).clamp(requested.len().max(1), MAX_SLOTS);
    let teams = config.has_teams();

    let typed: Vec<String> = requested.iter().map(|s| s.name.clone()).collect();
    let mut pool = NamePool::new(rng, &typed);
    let mut taken: Vec<String> = Vec::new();
    let mut seats: Vec<Planned> = Vec::with_capacity(total);
    for seat in requested {
        let name = if seat.bot.is_some() && seat.name.trim().is_empty() {
            pool.draw()
        } else {
            names::clean(&seat.name, &taken)
        };
        taken.push(name.clone());
        seats.push(Planned {
            name,
            loadout: seat.loadout.clone().sanitized(),
            bot: seat.bot,
            local: seat.local,
            team: 0,
        });
    }

    let mut sizes = [0usize; 2];
    let people_first = [true, false];
    for people in people_first {
        for seat in seats.iter_mut().filter(|s| s.bot.is_none() == people) {
            seat.team = u8::from(sizes[0] > sizes[1]);
            sizes[seat.team as usize] += 1;
        }
    }

    let mut order = VehicleClass::ALL;
    shuffle(&mut order, rng);
    // How many of each class a side has. Without teams there is one side.
    let side_of = |team: u8| if teams { team as usize } else { 0 };
    let mut classes = [[0u8; 6]; 2];
    let mut shells = [0u8; 12];
    let mut on_grid: Vec<String> = Vec::new();
    let mut numbers: Vec<u8> = Vec::new();
    for seat in &seats {
        classes[side_of(seat.team)][seat.loadout.shell.class() as usize] += 1;
        shells[seat.loadout.shell as usize] += 1;
        on_grid.push(seat.loadout.name.clone());
        numbers.push(seat.loadout.paint.number);
    }
    while seats.len() < total {
        let team = match sizes[0].cmp(&sizes[1]) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => rng.index(2) as u8,
        };
        sizes[team as usize] += 1;
        let class = draft(&classes, side_of(team), teams, &order);
        let [first, second] = class.shells();
        let shell = match shells[first as usize].cmp(&shells[second as usize]) {
            std::cmp::Ordering::Less => first,
            std::cmp::Ordering::Greater => second,
            std::cmp::Ordering::Equal => [first, second][rng.index(2)],
        };
        classes[side_of(team)][class as usize] += 1;
        shells[shell as usize] += 1;

        let mut loadout = builds::pick(shell, config.skill, &on_grid, rng)
            .map_or_else(|| Loadout::stock(shell), builds::Build::loadout);
        on_grid.push(loadout.name.clone());
        loadout.paint.number = loop {
            let number = 1 + rng.index(99) as u8;
            if !numbers.contains(&number) {
                break number;
            }
        };
        numbers.push(loadout.paint.number);
        stand_out(&mut loadout.paint, &seats);
        seats.push(Planned {
            name: pool.draw(),
            loadout: loadout.sanitized(),
            bot: Some(config.skill),
            local: false,
            team,
        });
    }
    if teams {
        for seat in &mut seats {
            wear_team(&mut seat.loadout.paint, seat.team);
        }
    }
    seats
}

/// The class a side needs next: the one it has least of and the other side has more of, so that the
/// two sides mirror each other. Ties go by the shuffled class order of the match.
fn draft(
    classes: &[[u8; 6]; 2],
    side: usize,
    mirror: bool,
    order: &[VehicleClass; 6],
) -> VehicleClass {
    order
        .iter()
        .copied()
        .min_by_key(|class| {
            let own = i32::from(classes[side][*class as usize]);
            let other = if mirror {
                i32::from(classes[1 - side][*class as usize])
            } else {
                0
            };
            own * 2 - other
        })
        .unwrap_or_default()
}

fn difference(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum()
}

/// Gives a bot the colours of another build when somebody on the grid is already painted like it: of the
/// build that looks least like any of them.
fn stand_out(paint: &mut PaintJob, seats: &[Planned]) {
    let gap = |color: [u8; 3]| {
        let worn = seats
            .iter()
            .map(|s| difference(color, s.loadout.paint.base));
        worn.min().unwrap_or(u32::MAX)
    };
    if gap(paint.base) >= ALIKE {
        return;
    }
    if let Some(other) = builds::all().iter().max_by_key(|b| gap(b.base)) {
        for sticker in &mut paint.decals {
            if sticker.color == paint.accent {
                sticker.color = other.accent;
            }
        }
        (paint.base, paint.accent) = (other.base, other.accent);
    }
}

/// Repaints a car in its team's colour. Pattern, stickers and number stay its own.
fn wear_team(paint: &mut PaintJob, team: u8) {
    paint.base = TEAM_COLORS[team as usize & 1];
    if difference(paint.accent, paint.base) < 150 {
        paint.accent = NEUTRAL_ACCENT;
    }
}

fn shuffle<T>(list: &mut [T], rng: &mut SimRng) {
    for i in (1..list.len()).rev() {
        list.swap(i, rng.index(i + 1));
    }
}

/// Places on the starting grid of a race: seat `i` starts from `result[i]`, 0 is pole. People start
/// in the middle of the pack, with somebody to chase and somebody to run from.
pub fn grid_order(seats: &[Planned], rng: &mut SimRng) -> Vec<u8> {
    let of = |bots: bool| -> Vec<usize> {
        (0..seats.len())
            .filter(|i| seats[*i].bot.is_some() == bots)
            .collect()
    };
    let (mut line, mut people) = (of(true), of(false));
    shuffle(&mut line, rng);
    shuffle(&mut people, rng);
    let middle = line.len() / 2;
    line.splice(middle..middle, people);
    let mut grid = vec![0; seats.len()];
    for (place, seat) in line.into_iter().enumerate() {
        grid[seat] = place as u8;
    }
    grid
}

/// Everything a seat entity needs. `gate` is the first gate of a race, past the start line.
pub(super) fn spawn_seat(
    commands: &mut Commands,
    slot: SlotId,
    planned: Planned,
    grid: u8,
    gate: u8,
) {
    let mut entity = commands.spawn((
        Name::new(format!("Seat {}: {}", slot.0, planned.name)),
        MatchEntity,
        Combatant {
            slot,
            name: planned.name,
            team: planned.team,
            bot: planned.bot,
        },
        planned.loadout,
        SeatBook { grid, ..default() },
        Score { gate, ..default() },
    ));
    if planned.local {
        entity.insert(LocalPlayer);
    }
}

pub(super) type SeatRow<'a> = (
    Entity,
    &'a mut Combatant,
    &'a mut Loadout,
    &'a mut Score,
    &'a mut SeatStats,
    &'a mut SeatBook,
    &'a mut RespawnTimer,
);

/// People who leave hand their seat to a bot; people who arrive take one over.
pub(super) fn change_seats(
    mut commands: Commands,
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    mut ledger: ResMut<Ledger>,
    mut requests: (MessageReader<JoinMatch>, MessageReader<LeaveMatch>),
    mut answers: MessageWriter<SeatAssigned>,
    mut fx: MessageWriter<FxCue>,
    mut seats: Query<SeatRow>,
    cars: Query<(Entity, &Vehicle)>,
) {
    let (joins, leaves) = &mut requests;
    for leave in leaves.read() {
        let taken: Vec<String> = seats.iter().map(|s| s.1.name.clone()).collect();
        let Some((entity, mut seat, ..)) = seats
            .iter_mut()
            .find(|s| s.1.slot == leave.slot && s.1.bot.is_none())
        else {
            continue;
        };
        seat.bot = Some(config.skill);
        seat.name = NamePool::new(&mut ledger.rng, &taken).draw();
        commands
            .entity(entity)
            .remove::<LocalPlayer>()
            .insert(Name::new(format!("Seat {}: {}", seat.slot.0, seat.name)));
        fx.write(FxCue::Announce(Announcement::Left { slot: seat.slot }));
    }
    let running = matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live);
    // Seats made in this tick are not in the query yet.
    let mut added: Vec<(SlotId, u8, String)> = Vec::new();
    for join in joins.read() {
        let slot = running
            .then(|| {
                take_over(&mut commands, &config, &mut seats, &cars, join).or_else(|| {
                    let gate = ledger.course.first_gate();
                    add_seat(&mut commands, &config, &seats, &mut added, join, gate)
                })
            })
            .flatten();
        if let Some(slot) = slot {
            fx.write(FxCue::Announce(Announcement::Joined { slot }));
        }
        answers.write(SeatAssigned {
            token: join.token,
            slot,
        });
    }
}

/// Puts a newcomer in the seat of the bot who is doing worst, on the team that has fewer people.
fn take_over(
    commands: &mut Commands,
    config: &MatchConfig,
    seats: &mut Query<SeatRow>,
    cars: &Query<(Entity, &Vehicle)>,
    join: &JoinMatch,
) -> Option<SlotId> {
    let people = |team: u8| {
        seats
            .iter()
            .filter(|s| s.1.bot.is_none() && s.1.team == team)
            .count()
    };
    let wanted_team = u8::from(people(0) > people(1));
    let slot = seats
        .iter()
        .filter(|s| s.1.bot.is_some())
        .max_by_key(|s| {
            let fits = !config.has_teams() || s.1.team == wanted_team;
            (fits, s.3.rank, s.1.slot)
        })
        .map(|s| s.1.slot)?;

    let taken: Vec<String> = seats
        .iter()
        .filter(|s| s.1.slot != slot)
        .map(|s| s.1.name.clone())
        .collect();
    let (entity, mut seat, mut loadout, mut score, mut stats, mut book, mut timer) =
        seats.iter_mut().find(|s| s.1.slot == slot)?;
    seat.name = names::clean(&join.seat.name, &taken);
    seat.bot = join.seat.bot;
    *loadout = join.seat.loadout.clone().sanitized();
    if config.has_teams() {
        wear_team(&mut loadout.paint, seat.team);
    }
    *stats = SeatStats::default();
    // A race goes on from where the bot was, or nobody could join one. Everywhere else the newcomer
    // starts from nothing.
    let bot_score = *score;
    *score = Score {
        rank: bot_score.rank,
        ..default()
    };
    if config.mode == GameMode::RaceToKill {
        *score = Score {
            lap: bot_score.lap,
            gate: bot_score.gate,
            lap_started: bot_score.lap_started,
            gap: bot_score.gap,
            finish: bot_score.finish,
            finish_time: bot_score.finish_time,
            ..*score
        };
    }
    *book = SeatBook {
        cars: book.cars,
        grid: book.grid,
        ..default()
    };
    timer.0 = 0.0;
    for (car, vehicle) in cars {
        if vehicle.slot == slot {
            commands.entity(car).despawn();
        }
    }
    let mut entity = commands.entity(entity);
    entity.insert(Name::new(format!("Seat {}: {}", slot.0, seat.name)));
    if join.seat.local {
        entity.insert(LocalPlayer);
    }
    Some(slot)
}

/// A new seat for a newcomer when no bot is left, as long as the arena has room.
fn add_seat(
    commands: &mut Commands,
    config: &MatchConfig,
    seats: &Query<SeatRow>,
    added: &mut Vec<(SlotId, u8, String)>,
    join: &JoinMatch,
    gate: u8,
) -> Option<SlotId> {
    let all: Vec<(SlotId, u8, String)> = seats
        .iter()
        .map(|s| (s.1.slot, s.1.team, s.1.name.clone()))
        .chain(added.iter().cloned())
        .collect();
    let slot = (0..MAX_SLOTS as u8)
        .map(SlotId)
        .find(|slot| all.iter().all(|s| s.0 != *slot))?;
    let size = |team: u8| all.iter().filter(|s| s.1 == team).count();
    let team = u8::from(size(0) > size(1));
    let taken: Vec<String> = all.iter().map(|s| s.2.clone()).collect();
    let mut loadout = join.seat.loadout.clone().sanitized();
    if config.has_teams() {
        wear_team(&mut loadout.paint, team);
    }
    let planned = Planned {
        name: names::clean(&join.seat.name, &taken),
        loadout,
        bot: join.seat.bot,
        local: join.seat.local,
        team,
    };
    added.push((slot, team, planned.name.clone()));
    spawn_seat(commands, slot, planned, all.len() as u8, gate);
    Some(slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;
    use std::collections::HashSet;

    fn config(mode: GameMode, combatants: u8, seed: u64) -> MatchConfig {
        MatchConfig {
            combatants,
            seed,
            ..MatchConfig::for_mode(mode)
        }
    }

    fn person(name: &str, shell: Shell) -> Seat {
        Seat {
            name: name.to_owned(),
            loadout: Loadout::stock(shell),
            bot: None,
            local: false,
        }
    }

    fn roster(mode: GameMode, combatants: u8, seed: u64, people: &[Seat]) -> Vec<Planned> {
        plan(
            &config(mode, combatants, seed),
            people,
            &mut SimRng::seeded(seed),
        )
    }

    #[test]
    fn bots_fill_every_empty_seat_after_the_people() {
        let robin = Seat {
            local: true,
            ..person("Robin", Shell::Brickhouse)
        };
        let seats = roster(GameMode::Deathmatch, 12, 1, &[robin]);
        assert_eq!(seats.len(), 12);
        assert!(seats[0].bot.is_none() && seats[0].local && seats[0].name == "Robin");
        assert!(seats[1..].iter().all(|s| s.bot.is_some() && !s.local));
        let names: HashSet<_> = seats.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), 12, "names repeat");
        let numbers: HashSet<_> = seats[1..].iter().map(|s| s.loadout.paint.number).collect();
        assert_eq!(numbers.len(), 11, "race numbers repeat");
        let builds: HashSet<_> = seats.iter().map(|s| &s.loadout.name).collect();
        assert_eq!(builds.len(), 12, "builds repeat");
        assert!(seats.iter().all(|s| s.loadout.is_legal()));
    }

    #[test]
    fn no_two_cars_on_a_grid_are_painted_alike() {
        for seed in 0..200 {
            let you = person("You", Shell::ALL[seed as usize % 12]);
            let seats = roster(GameMode::Deathmatch, 12, seed, &[you]);
            for (i, a) in seats.iter().enumerate() {
                for b in &seats[..i] {
                    let (one, other) = (a.loadout.paint.base, b.loadout.paint.base);
                    let gap = difference(one, other);
                    assert!(gap >= ALIKE, "seed {seed}: {one:?} and {other:?}");
                }
            }
        }
    }

    #[test]
    fn a_full_grid_has_every_class_twice_and_both_shells() {
        for seed in 0..20 {
            let seats = roster(GameMode::Deathmatch, 12, seed, &[]);
            let shells: HashSet<_> = seats.iter().map(|s| s.loadout.shell).collect();
            assert_eq!(shells.len(), 12, "seed {seed}");
        }
    }

    #[test]
    fn people_are_split_between_the_teams_and_bots_even_them_out() {
        for people in 1..=8usize {
            let seats: Vec<Seat> = (0..people)
                .map(|i| person(&format!("P{i}"), Shell::ALL[(i * 5) % 12]))
                .collect();
            let seats = roster(GameMode::TeamDemolition, 12, 9, &seats);
            let on = |t: u8| seats.iter().filter(move |s| s.team == t);
            assert_eq!((on(0).count(), on(1).count()), (6, 6), "{people} people");
            let humans = |t: u8| on(t).filter(|s| s.bot.is_none()).count();
            assert!(humans(0).abs_diff(humans(1)) <= 1, "{people} people");
        }
        // An odd number leaves one team a car short, not two.
        let seats = roster(GameMode::TeamDemolition, 7, 2, &[]);
        let first = seats.iter().filter(|s| s.team == 0).count();
        assert!(first == 3 || first == 4);
    }

    #[test]
    fn teams_mirror_each_others_classes_and_wear_their_colours() {
        for seed in 0..20 {
            let people = [person("A", Shell::Thimble), person("B", Shell::Dustmite)];
            let seats = roster(GameMode::TeamDemolition, 12, seed, &people);
            let mix = |t: u8| {
                let mut counts = [0; 6];
                for s in seats.iter().filter(|s| s.team == t) {
                    counts[s.loadout.shell.class() as usize] += 1;
                }
                counts
            };
            assert_eq!(mix(0), mix(1), "seed {seed}");
            for seat in &seats {
                let paint = &seat.loadout.paint;
                assert_eq!(paint.base, TEAM_COLORS[seat.team as usize]);
                assert_ne!(paint.accent, paint.base);
            }
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_grid() {
        let grid = |seed| {
            roster(GameMode::Deathmatch, 12, seed, &[])
                .into_iter()
                .map(|s| (s.name, s.loadout))
                .collect::<Vec<_>>()
        };
        assert_eq!(grid(7), grid(7));
        assert_ne!(grid(7), grid(8));
    }

    #[test]
    fn too_many_people_are_cut_and_clashing_names_are_numbered() {
        let seats: Vec<Seat> = (0..15).map(|_| person("Same", Shell::Skiff)).collect();
        let seats = roster(GameMode::Deathmatch, 4, 1, &seats);
        assert_eq!(seats.len(), MAX_SLOTS);
        let names: HashSet<_> = seats.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), MAX_SLOTS);
    }

    #[test]
    fn people_start_a_race_in_the_middle_of_the_pack() {
        for seed in 0..10 {
            let mut rng = SimRng::seeded(seed);
            let people = [person("A", Shell::Thimble), person("B", Shell::Dustmite)];
            let seats = plan(&config(GameMode::RaceToKill, 12, seed), &people, &mut rng);
            let grid = grid_order(&seats, &mut rng);
            let places: HashSet<u8> = grid.iter().copied().collect();
            assert_eq!(places.len(), 12);
            assert!(grid[..2].iter().all(|p| (5..=6).contains(p)), "{grid:?}");
        }
    }
}
