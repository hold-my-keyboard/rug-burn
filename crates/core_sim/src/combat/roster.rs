//! Who may hurt whom, and how much: teams, friendly fire, the shooter's own blast, races.

use crate::modes::{Combatant, MatchConfig};
use crate::vehicle::SlotId;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Looks up the seats of the running match.
#[derive(SystemParam)]
pub struct Roster<'w, 's> {
    seats: Query<'w, 's, &'static Combatant>,
    config: Res<'w, MatchConfig>,
}

impl Roster<'_, '_> {
    /// The team of a seat, if the seat exists.
    pub fn team(&self, slot: SlotId) -> Option<u8> {
        self.seats.iter().find(|c| c.slot == slot).map(|c| c.team)
    }

    /// Whether damage from `from` may land on `to`. Teammates are safe unless friendly fire is on;
    /// nobody is safe from themselves; damage without a culprit always lands.
    pub fn can_hurt(&self, from: Option<SlotId>, to: SlotId) -> bool {
        let Some(from) = from else {
            return true;
        };
        if from == to || !self.config.has_teams() || self.config.friendly_fire {
            return true;
        }
        match (self.team(from), self.team(to)) {
            (Some(a), Some(b)) => a != b,
            _ => true,
        }
    }

    /// The share of the damage between cars that counts in this mode: guns do not decide a race.
    pub fn damage_share(&self) -> f32 {
        self.config.damage_share()
    }

    /// An enemy for targeting purposes: somebody else who may be hurt.
    pub fn hostile(&self, from: SlotId, other: SlotId) -> bool {
        from != other && self.can_hurt(Some(from), other)
    }
}
