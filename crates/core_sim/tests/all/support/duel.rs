//! One duel: two builds in an empty room, until one is wrecked or the time is up.

// The quick test does not look at everything that the tables of the example need.
#![allow(dead_code)]

use crate::driver::{Driver, ROOM, Seen};
use crate::support::Range;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A duel that takes longer than this goes to whoever has more of their hit points left.
pub const TIME_LIMIT: f32 = 75.0;
/// Seconds without a hit after which the two are not in contact any more.
const CONTACT_GAP: f32 = 1.5;

/// Multipliers to try other numbers without compiling: hit points by shell and damage by what does
/// it. Everything goes through [`DealDamage`], so nothing escapes them.
#[derive(Resource, Clone, Debug)]
pub struct Tweaks {
    pub hit_points: [f32; 12],
    pub damage: BTreeMap<&'static str, f32>,
}

impl Default for Tweaks {
    fn default() -> Self {
        Self {
            hit_points: [1.0; 12],
            damage: BTreeMap::new(),
        }
    }
}

impl Tweaks {
    /// Reads lines like `Dustmite 1.2` or `HE Cannon 0.9`: a shell's hit points or a source's
    /// damage, times the number.
    pub fn parse(text: &str) -> Self {
        let mut tweaks = Self::default();
        for line in text.lines() {
            let Some((name, factor)) = line.trim().rsplit_once(' ') else {
                continue;
            };
            let Ok(factor) = factor.parse::<f32>() else {
                continue;
            };
            let name = name.trim();
            if let Some(shell) = Shell::ALL.into_iter().find(|s| s.spec().name == name) {
                tweaks.hit_points[shell as usize] = factor;
            } else {
                let label: &'static str = Box::leak(name.to_owned().into_boxed_str());
                tweaks.damage.insert(label, factor);
            }
        }
        tweaks
    }
}

fn scale_damage(tweaks: Res<Tweaks>, mut messages: ResMut<Messages<DealDamage>>) {
    let hits: Vec<_> = messages.drain().collect();
    for mut hit in hits {
        let scale = tweaks.damage.get(hit.source.label()).copied();
        hit.amount *= scale.unwrap_or(1.0);
        messages.write(hit);
    }
}

/// Bevy keeps messages for a second tick, and [`scale_damage`] would send them again.
fn forget_damage(mut messages: ResMut<Messages<DealDamage>>) {
    messages.clear();
}

#[derive(Clone)]
pub struct Duel {
    pub builds: [Loadout; 2],
    pub seed: u64,
    /// Nothing = the numbers of the game.
    pub tweaks: Option<Arc<Tweaks>>,
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// Who won, or `None` for a draw.
    pub winner: Option<usize>,
    /// Somebody was wrecked before the time was up.
    pub decided: bool,
    pub seconds: f32,
    /// Seconds in which somebody was being hit.
    pub contact: f32,
    /// Hit points each side took off the other.
    pub dealt: [f32; 2],
    /// The same by what did it.
    pub by: [BTreeMap<&'static str, f32>; 2],
}

fn look(range: &Range, car: Entity) -> Seen {
    Seen {
        shell: range.get::<Vehicle>(car).shell,
        position: range.position(car),
        rotation: range.get::<Rotation>(car).0,
        velocity: range.velocity(car),
        mass: range.get::<VehicleStats>(car).mass,
        state: *range.get(car),
        primary: *range.get(car),
        item: *range.get(car),
        status: *range.get(car),
        turret: *range.get(car),
    }
}

impl Duel {
    pub fn run(&self) -> Outcome {
        let mut range = Range::new();
        for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let wall = Vec3::new(x, 0.0, z);
            let size = Vec3::new(4.0 + 2.0 * ROOM * z.abs(), 40.0, 4.0 + 2.0 * ROOM * x.abs());
            range.wall(wall * (ROOM + 2.0) + Vec3::Y * 20.0, size);
        }
        let mut rng = core_sim::rng::SimRng::seeded(self.seed);
        let cars = [0, 1].map(|side: usize| {
            let z = if side == 0 { 70.0 } else { -70.0 };
            let at = Vec3::new(rng.range(-30.0, 30.0), 0.3, z);
            let yaw = if side == 0 { 0.0 } else { std::f32::consts::PI };
            let yaw = yaw + rng.range(-0.5, 0.5);
            range.car(side as u8, self.builds[side].clone(), at, yaw)
        });
        if let Some(tweaks) = &self.tweaks {
            range.app.insert_resource((**tweaks).clone()).add_systems(
                FixedPostUpdate,
                (
                    scale_damage
                        .after(SimPostSet::Impacts)
                        .before(SimPostSet::Damage),
                    forget_damage.in_set(SimPostSet::Death),
                ),
            );
            for car in cars {
                let factor = tweaks.hit_points[range.get::<Vehicle>(car).shell as usize];
                range.change::<Health>(car, |h| *h = Health::full(h.max * factor));
            }
        }
        let full = cars.map(|car| range.get::<Health>(car).max);
        let mut drivers = [0, 1].map(|side: usize| {
            Driver::new(self.builds[side].clone(), self.seed * 2 + side as u64 + 1)
        });
        let mut outcome = Outcome::default();
        let mut last_hit = f32::NEG_INFINITY;
        for tick in 0..(TIME_LIMIT * TICK_HZ as f32) as usize {
            let time = tick as f32 / TICK_HZ as f32;
            let seen = cars.map(|car| look(&range, car));
            for side in 0..2 {
                let input = drivers[side].decide(&seen[side], &seen[1 - side], time);
                range.drive(cars[side], |i| *i = input);
            }
            range.step();
            outcome.seconds = time;
            let mut over = false;
            for cue in range.cues() {
                let FxCue::Hit {
                    victim,
                    source,
                    amount,
                    killed,
                    ..
                } = cue
                else {
                    continue;
                };
                let by = 1 - usize::from(victim.0).min(1);
                outcome.dealt[by] += amount;
                *outcome.by[by].entry(source.label()).or_default() += amount;
                last_hit = time;
                over |= killed;
            }
            if time - last_hit < CONTACT_GAP {
                outcome.contact += 1.0 / TICK_HZ as f32;
            }
            if over {
                outcome.decided = true;
                break;
            }
        }
        let share = |side: usize| 1.0 - outcome.dealt[1 - side] / full[side];
        let (a, b) = (share(0), share(1));
        outcome.winner = if (a - b).abs() < 0.02 {
            None
        } else {
            Some(usize::from(b > a))
        };
        outcome
    }
}

/// Runs many duels on several threads. The results come in the order of the duels and do not
/// depend on the number of threads.
pub fn run_all(duels: &[Duel], threads: usize) -> Vec<Outcome> {
    let next = AtomicUsize::new(0);
    let mut results: Vec<(usize, Outcome)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(duel) = duels.get(index) else {
                            return done;
                        };
                        done.push((index, duel.run()));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("a duel panicked"))
            .collect()
    });
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, outcome)| outcome).collect()
}
