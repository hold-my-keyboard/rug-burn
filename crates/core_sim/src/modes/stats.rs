//! Numbers kept for every seat during a match, for the results screen and its awards.

use crate::combat::DamageSource;
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Fewer shots than this say nothing about anybody's aim.
const MIN_SHOTS: u32 = 10;

/// What one weapon (or ramming, falling, hazards) did for a seat.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
pub struct WeaponTally {
    pub source: DamageSource,
    pub shots: u32,
    pub hits: u32,
    pub damage: f32,
    pub wrecks: u16,
}

/// Everything counted about one seat. Lives on the seat entity and goes away with it. Clients get it
/// at the end, inside the [`MatchResults`](super::MatchResults).
#[derive(Component, Clone, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct SeatStats {
    pub damage_dealt: f32,
    pub damage_taken: f32,
    /// Shots fired from the main weapon.
    pub shots: u32,
    /// Shots from the main weapon that hurt somebody.
    pub hits: u32,
    /// Units driven.
    pub distance: f32,
    /// Units driven on carpet.
    pub carpet: f32,
    /// Seconds in the air, bumps not counted.
    pub air_time: f32,
    pub longest_air: f32,
    /// Units/s.
    pub top_speed: f32,
    /// Longest time standing still with a working car, in seconds.
    pub longest_nap: f32,
    /// Seconds spent on the roof or a side.
    pub upside_down: f32,
    /// Things picked up, and in a race the reward for every wreck.
    pub pickups: u16,
    /// Times this seat fell out of the room or off the course.
    pub falls: u16,
    /// Times it had to be put back on the floor or the course.
    pub resets: u16,
    pub team_wrecks: u16,
    /// Seconds driving against the race course.
    pub wrong_way: f32,
    /// Whom this seat wrecked most, and how often.
    pub victim: Option<(SlotId, u16)>,
    pub weapons: Vec<WeaponTally>,
}

impl SeatStats {
    /// The tally of one weapon, started if this is the first time.
    pub fn tally(&mut self, source: DamageSource) -> &mut WeaponTally {
        let index = match self.weapons.iter().position(|w| w.source == source) {
            Some(index) => index,
            None => {
                self.weapons.push(WeaponTally {
                    source,
                    shots: 0,
                    hits: 0,
                    damage: 0.0,
                    wrecks: 0,
                });
                self.weapons.len() - 1
            }
        };
        &mut self.weapons[index]
    }

    /// Wrecks by one weapon or effect.
    pub fn wrecks_by(&self, source: DamageSource) -> u16 {
        self.weapons
            .iter()
            .find(|w| w.source == source)
            .map_or(0, |w| w.wrecks)
    }

    /// Share of the main weapon's shots that hurt somebody, 0..1. `None` when too few were fired.
    pub fn accuracy(&self) -> Option<f32> {
        (self.shots >= MIN_SHOTS).then(|| self.hits.min(self.shots) as f32 / self.shots as f32)
    }

    /// The weapon that wrecked the most, else the one that did the most damage.
    pub fn favourite(&self) -> Option<DamageSource> {
        self.weapons
            .iter()
            .filter(|w| w.wrecks > 0 || w.damage > 0.0)
            .max_by(|a, b| a.wrecks.cmp(&b.wrecks).then(a.damage.total_cmp(&b.damage)))
            .map(|w| w.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::{PrimaryWeapon, SecondaryWeapon};

    #[test]
    fn favourite_weapon_is_the_one_that_wrecked() {
        let mut stats = SeatStats::default();
        assert_eq!(stats.favourite(), None);
        let gatling = DamageSource::Primary(PrimaryWeapon::NailGatling);
        let mines = DamageSource::Secondary(SecondaryWeapon::CapMines);
        stats.tally(gatling).damage = 300.0;
        stats.tally(mines).damage = 60.0;
        assert_eq!(stats.favourite(), Some(gatling));
        stats.tally(mines).wrecks = 1;
        assert_eq!(stats.favourite(), Some(mines));
        assert_eq!(stats.weapons.len(), 2);
    }

    #[test]
    fn accuracy_needs_a_few_shots_and_never_passes_one() {
        let shooter = |shots, hits| SeatStats {
            shots,
            hits,
            ..default()
        };
        assert_eq!(shooter(4, 4).accuracy(), None);
        assert_eq!(shooter(20, 5).accuracy(), Some(0.25));
        assert_eq!(shooter(20, 30).accuracy(), Some(1.0));
    }
}
