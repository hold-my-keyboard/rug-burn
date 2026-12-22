//! Hand-made builds for bot seats, read from `builds.ron`.
//!
//! A bot does not get a random pile of parts. It gets one of a few builds that somebody thought
//! about, each with its own paint, so a grid of twelve looks like twelve different toys.

use super::config::BotSkill;
use crate::loadout::{
    Decal, DecalArt, DecalFace, Drivetrain, Loadout, PaintJob, PowerCore, PrimaryWeapon,
    SecondaryWeapon, StripePattern,
};
use crate::rng::SimRng;
use crate::shells::Shell;
use bevy::prelude::*;
use serde::Deserialize;
use std::sync::OnceLock;

const TABLE: &str = include_str!("builds.ron");

/// Clear coat on every bot's paint.
const CLEARCOAT: u8 = 230;
/// Where the sticker sits on the doors, as bytes of the face.
const STICKER: Decal = Decal {
    art: DecalArt::None,
    face: DecalFace::Sides,
    u: 128,
    v: 110,
    size: 120,
    turn: 0,
    color: [0; 3],
};

#[derive(Clone, Debug, Deserialize)]
pub struct Build {
    pub name: String,
    pub shell: Shell,
    pub drivetrain: Drivetrain,
    pub primary: PrimaryWeapon,
    pub secondary: SecondaryWeapon,
    pub core: PowerCore,
    /// The lowest skill that gets the best out of this build.
    pub demand: BotSkill,
    pub base: [u8; 3],
    pub accent: [u8; 3],
    pub stripes: StripePattern,
    pub flake: u8,
    pub roughness: u8,
    pub weathering: u8,
    pub decal: DecalArt,
}

impl Build {
    /// The build as the garage would save it. The race number is left for the grid to hand out.
    pub fn loadout(&self) -> Loadout {
        Loadout {
            name: self.name.clone(),
            shell: self.shell,
            drivetrain: self.drivetrain,
            primary: self.primary,
            secondary: self.secondary,
            core: self.core,
            paint: PaintJob {
                base: self.base,
                accent: self.accent,
                flake: self.flake,
                roughness: self.roughness,
                clearcoat: CLEARCOAT,
                weathering: self.weathering,
                stripes: self.stripes,
                number: 0,
                decals: [
                    Decal {
                        art: self.decal,
                        color: self.accent,
                        ..STICKER
                    },
                    Decal::default(),
                    Decal::default(),
                    Decal::default(),
                ],
            },
        }
    }
}

/// Every hand-made build.
pub fn all() -> &'static [Build] {
    static BUILDS: OnceLock<Vec<Build>> = OnceLock::new();
    BUILDS.get_or_init(|| {
        ron::from_str(TABLE).unwrap_or_else(|error| {
            error!("builds.ron does not parse, bots drive stock builds: {error}");
            Vec::new()
        })
    })
}

/// The skill a bot's builds are measured against: even the best bots do not all need the fiddliest
/// builds, they just stop taking the forgiving ones.
fn ideal_demand(skill: BotSkill) -> BotSkill {
    skill.min(BotSkill::Veteran)
}

/// A build for a bot of this skill on this shell. Builds that ask for more skill than the bot has
/// (by more than one step) are left out, and the ones already on the grid are unlikely.
pub fn pick(
    shell: Shell,
    skill: BotSkill,
    on_grid: &[String],
    rng: &mut SimRng,
) -> Option<&'static Build> {
    let weight = |build: &Build| -> f32 {
        if build.demand > skill && (build.demand as u8 - skill as u8) > 1 {
            return 0.0;
        }
        let gap = (build.demand as i8 - ideal_demand(skill) as i8).abs();
        let fit = match gap {
            0 => 4.0,
            1 => 2.0,
            _ => 1.0,
        };
        if on_grid.contains(&build.name) {
            fit * 0.1
        } else {
            fit
        }
    };
    let candidates: Vec<(&Build, f32)> = all()
        .iter()
        .filter(|b| b.shell == shell)
        .map(|b| (b, weight(b)))
        .collect();
    // A shell that has only demanding builds still has to be driven by somebody.
    let total: f32 = candidates.iter().map(|(_, w)| w).sum();
    if total <= 0.0 {
        return candidates
            .iter()
            .min_by_key(|(b, _)| b.demand)
            .map(|(b, _)| *b);
    }
    let mut roll = rng.range(0.0, total);
    for (build, w) in &candidates {
        if roll < *w {
            return Some(build);
        }
        roll -= w;
    }
    candidates.last().map(|(b, _)| *b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::VehicleClass;

    #[test]
    fn the_table_parses_and_every_build_is_legal() {
        assert!(all().len() >= 40, "{} builds", all().len());
        for build in all() {
            let loadout = build.loadout();
            assert!(
                loadout.is_legal(),
                "modes/builds.ron: \"{}\" ({:?}) is not legal any more: {:?}, it uses {:?} of {:?}. \
                 After a change of part costs, give it another core or weapon there.",
                build.name,
                build.shell,
                loadout.issues(),
                loadout.used(),
                loadout.limit()
            );
            assert!(build.name.len() <= super::super::names::MAX_NAME);
            assert_eq!(loadout.clone().sanitized(), loadout, "{}", build.name);
        }
    }

    #[test]
    fn names_are_unique_and_every_shell_has_choices() {
        let names: Vec<&str> = all().iter().map(|b| b.name.as_str()).collect();
        for (i, name) in names.iter().enumerate() {
            assert!(!names[..i].contains(name), "{name} twice");
        }
        for shell in Shell::ALL {
            let own: Vec<_> = all().iter().filter(|b| b.shell == shell).collect();
            assert!(
                own.len() >= 3,
                "{} has {} builds",
                shell.spec().name,
                own.len()
            );
            let paints: std::collections::HashSet<_> = own.iter().map(|b| b.base).collect();
            assert_eq!(
                paints.len(),
                own.len(),
                "{} repeats a colour",
                shell.spec().name
            );
        }
    }

    #[test]
    fn every_class_has_variety_in_wheels_weapons_and_skill() {
        for class in VehicleClass::ALL {
            let builds: Vec<_> = all().iter().filter(|b| b.shell.class() == class).collect();
            let kinds = |f: fn(&Build) -> u8| {
                builds
                    .iter()
                    .map(|b| f(b))
                    .collect::<std::collections::HashSet<_>>()
                    .len()
            };
            assert!(kinds(|b| b.primary as u8) >= 3, "{class:?} primaries");
            assert!(kinds(|b| b.secondary as u8) >= 3, "{class:?} secondaries");
            assert!(kinds(|b| b.demand as u8) >= 2, "{class:?} skill spread");
            assert!(
                builds.iter().any(|b| b.demand <= BotSkill::Regular),
                "{class:?} has nothing for a rookie"
            );
        }
        let drivetrains: std::collections::HashSet<_> =
            all().iter().map(|b| b.drivetrain as u8).collect();
        assert!(drivetrains.len() >= 4);
    }

    #[test]
    fn rookies_avoid_fiddly_builds_and_veterans_take_them() {
        let mut rng = SimRng::seeded(1);
        let mut count = |skill, shell| {
            (0..400)
                .filter_map(|_| pick(shell, skill, &[], &mut rng))
                .filter(|b| b.demand == BotSkill::Veteran)
                .count()
        };
        for shell in [Shell::Dustmite, Shell::Nightshift, Shell::Skiff] {
            assert_eq!(count(BotSkill::Rookie, shell), 0, "{shell:?}");
            assert!(count(BotSkill::Veteran, shell) > 40, "{shell:?}");
        }
    }

    #[test]
    fn a_pick_is_a_pure_function_of_the_seed() {
        let go = |seed| {
            let mut rng = SimRng::seeded(seed);
            (0..20)
                .map(|i| {
                    pick(Shell::ALL[i % 12], BotSkill::Regular, &[], &mut rng)
                        .map(|b| b.name.clone())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(go(3), go(3));
        assert_ne!(go(3), go(4));
    }
}
