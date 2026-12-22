//! Tables out of many duels.

use crate::duel::{Duel, Outcome};
use core_sim::loadout::Budget;
use core_sim::prelude::*;
use std::collections::BTreeMap;

const CLASSES: [VehicleClass; 6] = [
    VehicleClass::Buggy,
    VehicleClass::Muscle,
    VehicleClass::Crawler,
    VehicleClass::BigRig,
    VehicleClass::Tank,
    VehicleClass::Loader,
];

/// Points of one side of a duel: 1 for a win, a half for a draw.
pub fn points(outcome: &Outcome, side: usize) -> f32 {
    match outcome.winner {
        Some(winner) => f32::from(u8::from(winner == side)),
        None => 0.5,
    }
}

#[derive(Clone, Copy, Default)]
struct Mean {
    sum: f32,
    count: f32,
}

impl Mean {
    fn add(&mut self, value: f32) {
        self.sum += value;
        self.count += 1.0;
    }

    fn get(self) -> f32 {
        self.sum / self.count
    }
}

fn row(label: &str, cells: impl Iterator<Item = Mean>, digits: usize) {
    print!("{label:<12}");
    for cell in cells {
        if cell.count > 0.0 {
            print!("{:>9.digits$}", cell.get());
        } else {
            print!("{:>9}", "-");
        }
    }
    println!();
}

/// Wins and times by class and by shell, and what did the damage.
pub fn matrix(duels: &[Duel], outcomes: &[Outcome]) {
    let mut wins = [[Mean::default(); 6]; 6];
    let mut contact = [[Mean::default(); 6]; 6];
    let mut shells = [[Mean::default(); 12]; 12];
    let mut undecided = Mean::default();
    let mut all_contact = Mean::default();
    let mut sources: BTreeMap<(String, &str), f32> = BTreeMap::new();
    let mut fought: BTreeMap<String, f32> = BTreeMap::new();
    for (duel, outcome) in duels.iter().zip(outcomes) {
        undecided.add(if outcome.decided { 0.0 } else { 100.0 });
        if outcome.decided {
            all_contact.add(outcome.contact);
        }
        for side in 0..2 {
            let (me, foe) = (&duel.builds[side], &duel.builds[1 - side]);
            let score = points(outcome, side) * 100.0;
            shells[me.shell as usize][foe.shell as usize].add(score);
            let at = |b: &Loadout| {
                CLASSES
                    .iter()
                    .position(|c| *c == b.shell.class())
                    .unwrap_or(0)
            };
            if me.shell.class() != foe.shell.class() {
                wins[at(me)][at(foe)].add(score);
            }
            // Time to kill counts for whoever did the killing.
            if outcome.decided && outcome.winner == Some(side) {
                contact[at(me)][at(foe)].add(outcome.contact);
            }
            let name = me.shell.spec().name.to_owned();
            *fought.entry(name.clone()).or_default() += outcome.contact.max(1.0);
            for (source, amount) in &outcome.by[side] {
                *sources.entry((name.clone(), source)).or_default() += amount;
            }
        }
    }
    let header = |title: &str| {
        print!("\n{title}\n{:<12}", "");
        for class in CLASSES {
            print!("{:>9}", format!("{class:?}"));
        }
    };
    header("Wins in % of the class on the left against the class on top");
    println!("{:>9}", "overall");
    for (i, class) in CLASSES.iter().enumerate() {
        let overall = wins[i].iter().fold(Mean::default(), |mut a, b| {
            if b.count > 0.0 {
                a.add(b.get());
            }
            a
        });
        row(
            &format!("{class:?}"),
            wins[i].iter().copied().chain([overall]),
            0,
        );
    }
    header("Seconds of contact until the class on top is wrecked by the class on the left");
    println!();
    for (i, class) in CLASSES.iter().enumerate() {
        row(&format!("{class:?}"), contact[i].iter().copied(), 1);
    }
    println!("\nWins in % by stock build");
    print!("{:<12}", "");
    for shell in Shell::ALL {
        print!(
            "{:>9}",
            &shell.spec().name[..shell.spec().name.len().min(8)]
        );
    }
    println!("{:>9}", "overall");
    for a in Shell::ALL {
        let cells = shells[a as usize];
        let overall = cells.iter().fold(Mean::default(), |mut sum, c| {
            if c.count > 0.0 {
                sum.add(c.get());
            }
            sum
        });
        row(a.spec().name, cells.into_iter().chain([overall]), 0);
    }
    println!("\nDamage per second of contact, by what did it");
    for shell in Shell::ALL {
        let name = shell.spec().name.to_owned();
        let time = fought.get(&name).copied().unwrap_or(1.0);
        print!("{name:<12}");
        for ((who, source), amount) in &sources {
            if *who == name {
                print!("  {source} {:.1}", amount / time);
            }
        }
        println!();
    }
    println!(
        "\naverage contact until the kill: {:.1} s, {:.0} % not decided in time",
        all_contact.get(),
        undecided.get()
    );
}

fn describe(build: &Loadout) -> String {
    format!(
        "{:<11}{:<20}{:<20}{:<24}{:<20}",
        build.shell.spec().name,
        build.drivetrain.label(),
        build.primary.label(),
        build.secondary.label(),
        build.core.label()
    )
}

fn wins(outcomes: &[Outcome]) -> f32 {
    let sum: f32 = outcomes.iter().map(|o| points(o, 0)).sum();
    100.0 * sum / outcomes.len().max(1) as f32
}

/// What each part is worth: average wins with it, damage per second, and damage per unit of the
/// budget it takes.
pub fn parts(builds: &[Loadout], outcomes: &[Vec<Outcome>]) {
    let mut table: BTreeMap<(u8, &str), (Mean, Mean, Budget)> = BTreeMap::new();
    for (build, results) in builds.iter().zip(outcomes) {
        let score = wins(results);
        let contact: f32 = results.iter().map(|o| o.contact.max(1.0)).sum();
        let of = |label: &str| -> f32 {
            let sum: f32 = results.iter().filter_map(|o| o.by[0].get(label)).sum();
            sum / contact
        };
        let mut note = |group, label, cost, damage| {
            let entry =
                table
                    .entry((group, label))
                    .or_insert((Mean::default(), Mean::default(), cost));
            entry.0.add(score);
            entry.1.add(damage);
        };
        let (d, p, s, c) = (build.drivetrain, build.primary, build.secondary, build.core);
        note(0, build.shell.spec().name, build.limit(), 0.0);
        note(1, d.label(), d.cost(), 0.0);
        note(2, p.label(), p.cost(), of(p.label()));
        note(3, s.label(), s.cost(), of(s.label()));
        note(4, c.label(), c.cost(), 0.0);
    }
    println!(
        "\n{:<24}{:>8}{:>8}{:>10}{:>10}{:>10}",
        "part", "wins %", "DPS", "/weight", "/power", "/heat"
    );
    for ((_, label), (score, damage, cost)) in &table {
        let dps = damage.get();
        let per = |slot: f32| if slot > 0.0 { dps / slot } else { f32::NAN };
        println!(
            "{label:<24}{:>8.1}{dps:>8.2}{:>10.2}{:>10.2}{:>10.2}",
            score.get(),
            per(cost.weight),
            per(cost.power),
            per(cost.heat)
        );
    }
}

/// Prints the builds that win most and least, and returns the best ones.
pub fn best_and_worst(builds: &[Loadout], outcomes: &[Vec<Outcome>], count: usize) -> Vec<Loadout> {
    let mut order: Vec<(f32, usize)> = outcomes.iter().map(|o| wins(o)).zip(0..).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    println!("\nbest builds");
    for (score, index) in order.iter().take(count) {
        println!("{score:>5.0} %  {}", describe(&builds[*index]));
    }
    if order.len() > count {
        println!("worst builds");
        for (score, index) in order.iter().rev().take(8) {
            println!("{score:>5.0} %  {}", describe(&builds[*index]));
        }
    }
    order
        .iter()
        .take(count)
        .map(|(_, index)| builds[*index].clone())
        .collect()
}
