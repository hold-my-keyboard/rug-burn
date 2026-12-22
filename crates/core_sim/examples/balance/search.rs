//! Looks for numbers with which every shell and every part wins about half of its fights.
//!
//! Random legal builds fight each other. Shells that win too often lose hit points, weapons that win
//! too often lose damage, and all damage is scaled until a kill takes [`CONTACT`] seconds. A few
//! rounds of that settle. The result is a list of multipliers to work into the tables by hand,
//! where the character of a class or a weapon has a say too.

use crate::duel::{Duel, Tweaks, run_all};
use crate::report::points;
use core_sim::prelude::*;
use core_sim::rng::SimRng;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Seconds of contact a kill should take.
const CONTACT: f32 = 14.0;
/// How strongly one round reacts to what it saw.
const RATE: f32 = 1.3;

/// Everything that can win or lose a fight: shells and parts, by name.
fn names(build: &Loadout) -> [&'static str; 5] {
    [
        build.shell.spec().name,
        build.primary.label(),
        build.secondary.label(),
        build.drivetrain.label(),
        build.core.label(),
    ]
}

pub fn run(builds: &[Loadout], rounds: usize, fights: usize, threads: usize) {
    let by_shell: Vec<Vec<&Loadout>> = Shell::ALL
        .into_iter()
        .map(|s| builds.iter().filter(|b| b.shell == s).collect())
        .collect();
    let mut tweaks = Tweaks::default();
    let mut rng = SimRng::seeded(20);
    for round in 0..rounds {
        let numbers = Arc::new(tweaks.clone());
        // Every shell fights equally often, whatever number of builds it allows.
        let duels: Vec<Duel> = (0..fights)
            .map(|i| {
                let first = i % 12;
                let second = (first + 1 + rng.index(11)) % 12;
                let mut pick = |shell: usize| by_shell[shell][rng.index(by_shell[shell].len())];
                Duel {
                    builds: [pick(first).clone(), pick(second).clone()],
                    seed: (round * fights + i) as u64,
                    tweaks: Some(numbers.clone()),
                }
            })
            .collect();
        let outcomes = run_all(&duels, threads);

        let mut wins: BTreeMap<&str, (f32, f32)> = BTreeMap::new();
        let (mut contact, mut decided) = (0.0, 0.0);
        for (duel, outcome) in duels.iter().zip(&outcomes) {
            if outcome.decided {
                contact += outcome.contact;
                decided += 1.0;
            }
            for (side, build) in duel.builds.iter().enumerate() {
                for name in names(build) {
                    let entry = wins.entry(name).or_default();
                    entry.0 += points(outcome, side);
                    entry.1 += 1.0;
                }
            }
        }
        let share = |name: &str| wins.get(name).map_or(0.5, |(sum, count)| sum / count);
        let contact = contact / f32::max(decided, 1.0);
        println!(
            "\nround {}: {contact:.1} s of contact, {:.0} % decided",
            round + 1,
            100.0 * decided / fights as f32
        );
        for shell in Shell::ALL {
            let name = shell.spec().name;
            let factor = &mut tweaks.hit_points[shell as usize];
            print!("  {name} {:.0} % x{factor:.2}", share(name) * 100.0);
            *factor *= (RATE * (0.5 - share(name))).exp();
        }
        println!();
        let faster = (contact / CONTACT).powf(0.6);
        let guns = PrimaryWeapon::ALL.map(PrimaryWeapon::label);
        let items = SecondaryWeapon::ALL.map(SecondaryWeapon::label);
        for name in guns.into_iter().chain(items) {
            let factor = tweaks.damage.entry(name).or_insert(1.0);
            print!("  {name} {:.0} % x{factor:.2}", share(name) * 100.0);
            *factor *= (RATE * (0.5 - share(name))).exp() * faster;
        }
        println!();
        for source in ["Ramming", "Crushing", "Fire"] {
            *tweaks.damage.entry(source).or_insert(1.0) *= faster;
        }
        let rest = Drivetrain::ALL
            .map(Drivetrain::label)
            .into_iter()
            .chain(PowerCore::ALL.map(PowerCore::label));
        for name in rest {
            print!("  {name} {:.0} %", share(name) * 100.0);
        }
        println!();
    }
    println!("\nhit points:");
    for shell in Shell::ALL {
        let spec = shell.spec();
        let factor = tweaks.hit_points[shell as usize];
        println!(
            "  {:<11} {:>5.0} -> {:>5.0}  (x{factor:.2})",
            spec.name,
            spec.hit_points,
            spec.hit_points * factor
        );
    }
    println!("damage: {:#.2?}", tweaks.damage);
}
