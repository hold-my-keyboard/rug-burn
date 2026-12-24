//! Adds up what the logs of some matches say.

use super::watch::{CarLog, Log, kind_name};
use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

pub struct Report<'a> {
    logs: &'a [Log],
}

/// Totals of one group of cars.
#[derive(Default)]
struct Sum {
    cars: f32,
    alive: f32,
    driven: f32,
    stuck: f32,
    flipped: f32,
    air: f32,
    wrecks: f32,
    deaths: f32,
    points: f32,
    damage: f32,
    shots: f32,
    hits: f32,
    zone: f32,
    laps: f32,
    pickups: f32,
    resets: f32,
    falls: f32,
    wins: f32,
}

impl Sum {
    fn add(&mut self, car: &CarLog, won: bool) {
        self.cars += 1.0;
        self.alive += car.alive;
        self.driven += car.driven;
        self.stuck += car.stuck;
        self.flipped += car.flipped;
        self.air += car.air;
        self.wrecks += f32::from(car.score.wrecks);
        self.deaths += f32::from(car.score.deaths);
        self.points += car.score.points as f32;
        self.damage += car.damage;
        self.shots += car.shots as f32;
        self.hits += car.hits as f32;
        self.zone += car.score.zone_seconds;
        self.laps += f32::from(car.score.lap);
        self.pickups += car.pickups.values().sum::<u32>() as f32;
        self.resets += car.resets as f32;
        self.falls += car.falls as f32;
        self.wins += if won { 1.0 } else { 0.0 };
    }

    fn line(&self, name: &str) {
        let share = |part: f32| 100.0 * part / self.alive.max(1.0);
        let each = |part: f32| part / self.cars.max(1.0);
        println!(
            "{name:<12} {:4.0} | {:5.1} u/s | stuck {:4.1}% flipped {:4.1}% air {:4.1}% | wrecks {:5.2} deaths \
             {:5.2} dmg {:6.0} hit {:3.0}% | pads {:4.1} zone {:5.1} s laps {:4.2} | put back {:4.2} \
             fell {:4.2} | wins {:3.0}",
            self.cars,
            self.driven / self.alive.max(1.0),
            share(self.stuck),
            share(self.flipped),
            share(self.air),
            each(self.wrecks),
            each(self.deaths),
            each(self.damage),
            100.0 * self.hits / self.shots.max(1.0),
            each(self.pickups),
            each(self.zone),
            each(self.laps),
            each(self.resets),
            each(self.falls),
            self.wins,
        );
    }
}

impl<'a> Report<'a> {
    pub fn of(logs: &'a [Log]) -> Self {
        Self { logs }
    }

    /// Every car with the information whether it won its match.
    fn cars(&self) -> impl Iterator<Item = (&'a CarLog, bool)> {
        self.logs.iter().flat_map(|log| {
            log.cars.iter().enumerate().filter_map(|(slot, car)| {
                let won = match log.winning_team {
                    Some(team) => slot as u8 % 2 == team,
                    None => log.winner == Some(SlotId(slot as u8)),
                };
                car.as_ref().map(|car| (car, won))
            })
        })
    }

    fn table(&self, key: impl Fn(&CarLog) -> String) {
        let mut groups: BTreeMap<String, Sum> = BTreeMap::new();
        for (car, won) in self.cars() {
            groups.entry(key(car)).or_default().add(car, won);
        }
        for (name, sum) in &groups {
            sum.line(name.trim_start_matches(char::is_numeric));
        }
    }

    pub fn print(&self) {
        let mut all = Sum::default();
        for (car, won) in self.cars() {
            all.add(car, won);
        }
        all.line("everybody");
        println!("-- by skill");
        self.table(|car| format!("{}{:?}", car.skill as u8, car.skill));
        println!("-- by shell");
        self.table(|car| format!("{:02}{}", car.shell as u8, car.shell.spec().name));
        println!("-- by main weapon");
        self.table(|car| format!("{:?}", car.primary));
        println!("-- by temper");
        self.table(|car| format!("{:?}", car.temper));

        self.shares("goals", |car| {
            car.goals
                .iter()
                .map(|(k, v)| ((*k).to_owned(), *v))
                .collect()
        });
        self.shares("zones", |car| {
            car.zones
                .iter()
                .map(|(zone, seconds)| (zone_name(*zone), *seconds))
                .collect()
        });
        self.wrecks();
        self.roads();
        self.troubles();
        self.falls();
        self.costs();
    }

    fn shares(&self, title: &str, of: impl Fn(&CarLog) -> Vec<(String, f32)>) {
        let mut sums: BTreeMap<String, f32> = BTreeMap::new();
        for (car, _) in self.cars() {
            for (name, seconds) in of(car) {
                *sums.entry(name).or_default() += seconds;
            }
        }
        let total: f32 = sums.values().sum::<f32>().max(1.0);
        let mut list: Vec<_> = sums.into_iter().collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        let text: Vec<String> = list
            .iter()
            .map(|(name, seconds)| format!("{name} {:.1}%", 100.0 * seconds / total))
            .collect();
        println!("-- {title}: {}", text.join(", "));
    }

    fn wrecks(&self) {
        let mut by: BTreeMap<String, u32> = BTreeMap::new();
        let mut table: BTreeMap<(String, String), u32> = BTreeMap::new();
        for (source, winner, loser) in self.logs.iter().flat_map(|l| &l.wrecks) {
            *by.entry(format!("{source:?}")).or_default() += 1;
            let winner = winner.map_or("nobody".to_owned(), |s| format!("{:?}", s.class()));
            *table
                .entry((winner, format!("{:?}", loser.class())))
                .or_default() += 1;
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!(
            "-- wrecks: {}",
            by.iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut winners: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for ((winner, loser), count) in &table {
            winners
                .entry(winner)
                .or_default()
                .push(format!("{loser} {count}"));
        }
        for (winner, losers) in winners {
            println!("   {winner:<8} beat {}", losers.join(", "));
        }
    }

    fn roads(&self) {
        let mut kinds: BTreeMap<String, (u32, u32, BTreeSet<u32>)> = BTreeMap::new();
        let mut built: BTreeMap<String, u32> = BTreeMap::new();
        let mut bad: BTreeMap<u32, (u32, u32, String)> = BTreeMap::new();
        for log in self.logs {
            for (kind, count) in &log.road_counts {
                built.insert(kind.clone(), *count);
            }
            for (id, usage) in &log.roads {
                let Some((kind, from, to)) = log.road_names.get(id) else {
                    continue;
                };
                let entry = kinds.entry(kind_name(*kind)).or_default();
                entry.0 += usage.tries;
                entry.1 += usage.done;
                entry.2.insert(*id);
                let entry = bad.entry(*id).or_insert_with(|| {
                    let name = format!(
                        "{kind:?} ({:.0} {:.0} {:.0}) to ({:.0} {:.0} {:.0})",
                        from.x, from.y, from.z, to.x, to.y, to.z
                    );
                    (0, 0, name)
                });
                entry.0 += usage.tries;
                entry.1 += log
                    .road_failures
                    .iter()
                    .filter(|((road, _), _)| road == id)
                    .map(|(_, count)| *count)
                    .sum::<u32>();
            }
        }
        if kinds.is_empty() {
            println!("-- roads: none");
            return;
        }
        let text: Vec<String> = kinds
            .iter()
            .map(|(kind, (tries, done, used))| {
                format!(
                    "{kind} {tries} ({:.0}% arrived, {} of {} used)",
                    100.0 * *done as f32 / (*tries).max(1) as f32,
                    used.len(),
                    built.get(kind).copied().unwrap_or_default(),
                )
            })
            .collect();
        println!("-- roads: {}", text.join(", "));
        let mut bad: Vec<_> = bad
            .into_values()
            .filter(|(_, fails, _)| *fails > 1)
            .collect();
        bad.sort_by_key(|(_, fails, _)| std::cmp::Reverse(*fails));
        for (tries, fails, name) in bad.iter().take(12) {
            println!("   {fails:3} of {tries:3} failed: {name}");
        }
    }

    /// Places where cars lose time, on a coarse grid.
    fn troubles(&self) {
        let mut places: BTreeMap<(i32, i32, i32), (u32, u32, BTreeMap<String, u32>)> =
            BTreeMap::new();
        for trouble in self.logs.iter().flat_map(|l| &l.troubles) {
            let cell = (trouble.at / Vec3::new(20.0, 12.0, 20.0))
                .round()
                .as_ivec3();
            let entry = places.entry((cell.x, cell.y, cell.z)).or_default();
            entry.0 += 1;
            entry.1 += u32::from(trouble.flipped);
            let who = format!("{} {}", trouble.shell.spec().name, trouble.goal.label());
            *entry.2.entry(who).or_default() += 1;
        }
        let mut places: Vec<_> = places.into_iter().collect();
        places.sort_by_key(|(_, (count, ..))| std::cmp::Reverse(*count));
        println!("-- trouble spots (seconds, of these flipped)");
        for ((x, y, z), (count, flipped, who)) in places.iter().take(10) {
            let mut who: Vec<_> = who.iter().collect();
            who.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
            let who: Vec<String> = who
                .iter()
                .take(3)
                .map(|(w, c)| format!("{w} {c}"))
                .collect();
            println!(
                "   ({:4}, {:3}, {:4}) {count:3} s, {flipped:3} flipped: {}",
                x * 20,
                y * 12,
                z * 20,
                who.join(", ")
            );
        }
    }

    fn falls(&self) {
        let mut places: BTreeMap<(i32, i32, i32), BTreeMap<&str, u32>> = BTreeMap::new();
        for (at, shell) in self.logs.iter().flat_map(|l| &l.falls) {
            let cell = |v: f32, size: f32| (v / size).round() as i32;
            let place = (cell(at.x, 20.0), cell(at.y, 12.0), cell(at.z, 20.0));
            let who = places.entry(place).or_default();
            *who.entry(shell.spec().name).or_default() += 1;
        }
        let mut places: Vec<_> = places.into_iter().collect();
        places.sort_by_key(|(_, who)| std::cmp::Reverse(who.values().sum::<u32>()));
        println!("-- cars fell off here");
        for ((x, y, z), who) in places.iter().take(10) {
            let count: u32 = who.values().sum();
            let who: Vec<String> = who.iter().map(|(w, c)| format!("{w} {c}")).collect();
            println!(
                "   ({:4}, {:3}, {:4}) {count:3} times: {}",
                x * 20,
                y * 12,
                z * 20,
                who.join(", ")
            );
        }
    }

    fn costs(&self) {
        let mut costs: Vec<f32> = self.logs.iter().flat_map(|l| l.costs.clone()).collect();
        if costs.is_empty() {
            return;
        }
        costs.sort_by(f32::total_cmp);
        let at = |share: f32| costs[((costs.len() - 1) as f32 * share) as usize];
        println!(
            "-- cost per tick: middle {:.2} ms, mean {:.2} ms, 99% below {:.2} ms",
            at(0.5),
            costs.iter().sum::<f32>() / costs.len() as f32,
            at(0.99)
        );
    }
}

fn zone_name(index: usize) -> String {
    [
        NavZone::Floor,
        NavZone::Rug,
        NavZone::UnderBed,
        NavZone::Closet,
        NavZone::Drawers,
        NavZone::DresserTop,
        NavZone::BedTop,
        NavZone::Track,
        NavZone::Desk,
        NavZone::Bookshelf,
    ]
    .into_iter()
    .find(|z| bot_ai::roads::zone_index(*z) == index)
    .map_or_else(|| format!("zone {index}"), |z| format!("{z:?}"))
}
