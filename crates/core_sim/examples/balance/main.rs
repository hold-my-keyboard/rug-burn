//! Balance in numbers: lets builds fight each other thousands of times and prints who wins.
//!
//! ```text
//! cargo run --profile play -p core_sim --example balance -- matrix 20     # stock builds, 20 seeds
//! cargo run --profile play -p core_sim --example balance -- builds        # every legal build
//! cargo run --profile play -p core_sim --example balance -- fight thimble dustmite 3
//! cargo run --profile play -p core_sim --example balance -- search 8       # look for better numbers
//! ```
//!
//! `BALANCE_THREADS` sets the number of threads (default: a third of the machine).
//! `BALANCE_TWEAKS` names a file with trial numbers, one `Dustmite 1.2` or `HE Cannon 0.9` per line.

#[path = "../../tests/all/support/driver.rs"]
mod driver;
#[path = "../../tests/all/support/duel.rs"]
mod duel;
mod report;
mod search;
#[path = "../../tests/all/support/mod.rs"]
mod support;

use core_sim::prelude::*;
use duel::{Duel, Outcome, Tweaks, run_all};
use std::sync::Arc;
use std::time::Instant;

fn threads() -> usize {
    std::env::var("BALANCE_THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| {
            let all = std::thread::available_parallelism().map_or(4, |n| n.get());
            (all / 3).max(1)
        })
}

/// Trial numbers from the file that `BALANCE_TWEAKS` names, see [`Tweaks::parse`].
fn tweaks() -> Option<Arc<Tweaks>> {
    let path = std::env::var("BALANCE_TWEAKS").ok()?;
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(Arc::new(Tweaks::parse(&text))),
        Err(error) => {
            eprintln!("{path}: {error}");
            None
        }
    }
}

/// Every pair of stock builds, `seeds` times.
fn matrix(seeds: u64) {
    let tweaks = tweaks();
    let mut duels = Vec::new();
    for (i, a) in Shell::ALL.into_iter().enumerate() {
        for b in Shell::ALL.into_iter().skip(i + 1) {
            for seed in 0..seeds {
                duels.push(Duel {
                    builds: [Loadout::stock(a), Loadout::stock(b)],
                    seed: seed * 7919 + i as u64,
                    tweaks: tweaks.clone(),
                });
            }
        }
    }
    let start = Instant::now();
    let outcomes = run_all(&duels, threads());
    report::matrix(&duels, &outcomes);
    let simulated: f32 = outcomes.iter().map(|o| o.seconds).sum();
    println!(
        "\n{} duels, {:.0} s of fighting, in {:.1} s on {} threads",
        duels.len(),
        simulated,
        start.elapsed().as_secs_f32(),
        threads()
    );
}

/// Every legal combination of parts.
fn legal_builds() -> Vec<Loadout> {
    let mut builds = Vec::new();
    for shell in Shell::ALL {
        for drivetrain in Drivetrain::ALL {
            for primary in PrimaryWeapon::ALL {
                for secondary in SecondaryWeapon::ALL {
                    for core in PowerCore::ALL {
                        let build = Loadout {
                            drivetrain,
                            primary,
                            secondary,
                            core,
                            ..Loadout::stock(shell)
                        };
                        if build.is_legal() {
                            builds.push(build);
                        }
                    }
                }
            }
        }
    }
    builds
}

/// Every legal build against all twelve stock builds, then the best ones again with more seeds.
fn gauntlet(stride: usize) {
    let builds: Vec<_> = legal_builds().into_iter().step_by(stride.max(1)).collect();
    println!("{} builds against 12 stock builds", builds.len());
    let tweaks = tweaks();
    let start = Instant::now();
    let against_all = |builds: &[Loadout], seeds: u64| -> Vec<Vec<Outcome>> {
        let duels: Vec<_> = builds
            .iter()
            .flat_map(|build| {
                let tweaks = &tweaks;
                (0..seeds).flat_map(move |seed| {
                    Shell::ALL.into_iter().map(move |foe| Duel {
                        builds: [build.clone(), Loadout::stock(foe)],
                        seed: seed * 104_729 + foe as u64,
                        tweaks: tweaks.clone(),
                    })
                })
            })
            .collect();
        let per_build = 12 * seeds as usize;
        run_all(&duels, threads())
            .chunks(per_build)
            .map(<[Outcome]>::to_vec)
            .collect()
    };
    let first = against_all(&builds, 1);
    report::parts(&builds, &first);
    let best = report::best_and_worst(&builds, &first, 24);
    println!("\nThe best of them again, 6 seeds:");
    let again = against_all(&best, 6);
    report::best_and_worst(&best, &again, 24);
    println!("\n{:.1} s", start.elapsed().as_secs_f32());
}

fn shell_named(name: &str) -> Option<Shell> {
    let name = name.to_lowercase();
    Shell::ALL.into_iter().find(|s| {
        s.spec()
            .name
            .to_lowercase()
            .replace(' ', "")
            .contains(&name)
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| args.get(i).map(String::as_str).unwrap_or_default();
    match word(0) {
        "search" => search::run(
            &legal_builds(),
            word(1).parse().unwrap_or(6),
            word(2).parse().unwrap_or(1200),
            threads(),
        ),
        "builds" => gauntlet(word(1).parse().unwrap_or(1)),
        "fight" => {
            let (Some(a), Some(b)) = (shell_named(word(1)), shell_named(word(2))) else {
                eprintln!("which shells?");
                return;
            };
            for seed in 0..word(3).parse().unwrap_or(3) {
                let duel = Duel {
                    builds: [Loadout::stock(a), Loadout::stock(b)],
                    seed,
                    tweaks: tweaks(),
                };
                println!("{:#?}", duel.run());
            }
        }
        other => matrix(other.parse().or(word(1).parse()).unwrap_or(12)),
    }
}
