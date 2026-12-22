//! A quick look at the balance: every stock build against every other, twice. The big version with
//! tables is `examples/balance`.

#[path = "support/driver.rs"]
mod driver;
#[path = "support/duel.rs"]
mod duel;
mod support;

use core_sim::prelude::*;
use duel::{Duel, run_all};
use std::collections::BTreeMap;

const SEEDS: u64 = 2;

#[test]
fn no_class_rules_the_room() {
    let mut duels = Vec::new();
    for (i, a) in Shell::ALL.into_iter().enumerate() {
        for b in Shell::ALL.into_iter().skip(i + 1) {
            if a.class() == b.class() {
                continue;
            }
            for seed in 0..SEEDS {
                duels.push(Duel {
                    builds: [Loadout::stock(a), Loadout::stock(b)],
                    seed: seed * 977 + i as u64,
                    tweaks: None,
                });
            }
        }
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 4);
    let outcomes = run_all(&duels, threads.max(2));

    // Average over the opposing classes, so that every counter weighs the same.
    let mut pairs: BTreeMap<(String, String), (f32, f32)> = BTreeMap::new();
    let (mut contact, mut decided) = (0.0, 0.0);
    for (duel, outcome) in duels.iter().zip(&outcomes) {
        let class = duel
            .builds
            .each_ref()
            .map(|b| format!("{:?}", b.shell.class()));
        for side in 0..2 {
            let points = match outcome.winner {
                Some(winner) => f32::from(u8::from(winner == side)),
                None => 0.5,
            };
            let key = (class[side].clone(), class[1 - side].clone());
            let entry = pairs.entry(key).or_default();
            entry.0 += points;
            entry.1 += 1.0;
        }
        if outcome.decided {
            contact += outcome.contact;
            decided += 1.0;
        }
    }
    let mut classes: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
    for ((class, _), (sum, count)) in &pairs {
        classes.entry(class).or_default().push(100.0 * sum / count);
    }
    let contact = contact / f32::max(decided, 1.0);
    println!("{contact:.1} s of contact until the kill");
    for (class, wins) in &classes {
        let mean = wins.iter().sum::<f32>() / wins.len() as f32;
        println!("{class}: {mean:.0} %");
        // The real target is 40 to 60 %, measured with many more seeds. With this few, chance alone
        // moves a class by up to 16 %, so only a clear winner or loser fails here.
        assert!((20.0..80.0).contains(&mean), "{class} wins {mean:.0} %");
    }
    // A duel shall have a story: the numbers are made for about 14 s, a quarter more than the first
    // build had. That one was held to 6 to 15 s here.
    assert!((8.0..19.0).contains(&contact), "{contact} s to kill");
    assert!(decided > duels.len() as f32 * 0.9, "{decided} decided");
}

#[test]
fn a_duel_replays_exactly() {
    let duel = Duel {
        builds: [
            Loadout::stock(Shell::Brickhouse),
            Loadout::stock(Shell::Ridgeback),
        ],
        seed: 5,
        tweaks: None,
    };
    let (a, b) = (duel.run(), duel.run());
    assert_eq!(a.dealt, b.dealt);
    assert_eq!(a.seconds, b.seconds);
}
