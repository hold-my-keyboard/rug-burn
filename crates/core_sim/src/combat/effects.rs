//! Everything a hit may cause, bundled: damage, pushes, status effects and cues.

use super::blast::Knock;
use super::field::Strike;
use super::types::*;
use crate::fx::FxCue;
use crate::vehicle::SlotId;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Puts a status effect on a vehicle. Applied in the same tick, after weapons and projectiles.
/// Shields, teams and EMP resistance are checked there, not by the writer.
#[derive(Message, Clone, Copy, Debug)]
pub struct Afflict {
    pub target: Entity,
    pub by: Option<SlotId>,
    pub what: Affliction,
}

/// Seconds of each effect. A longer one that is already running stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Affliction {
    Burn(f32),
    Emp(f32),
    Glue(f32),
    Oil(f32),
}

/// The message writers of the fighting rules. Explosions are written on their own, as
/// [`Blast`](super::Blast)s: they cause all of this in turn.
#[derive(SystemParam)]
pub struct Effects<'w> {
    pub damage: MessageWriter<'w, DealDamage>,
    pub knocks: MessageWriter<'w, Knock>,
    pub afflictions: MessageWriter<'w, Afflict>,
    pub fx: MessageWriter<'w, FxCue>,
}

impl Effects<'_> {
    /// Sparks, splinters or fluff where something was hit.
    pub fn impact(&mut self, weapon: DamageSource, strike: &Strike) {
        self.fx.write(FxCue::Impact {
            weapon,
            point: strike.point,
            normal: strike.normal,
            material: strike.material,
        });
    }

    /// Damage where a shot landed, if it landed on something that can take damage.
    pub fn hurt(&mut self, from: SlotId, source: DamageSource, strike: &Strike, amount: f32) {
        if strike.breakable() {
            self.damage.write(DealDamage {
                target: strike.entity,
                from: Some(from),
                source,
                amount,
                point: strike.target_point,
                direction: strike.target_direction,
            });
        }
    }
}
