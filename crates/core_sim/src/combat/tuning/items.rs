//! Numbers of the seven tactical items.

use crate::loadout::SecondaryWeapon;
use bevy::math::Vec3;

/// What a tactical item does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondarySpec {
    /// A full magazine. The plow uses none up.
    pub ammo: u8,
    /// Seconds between two uses.
    pub cooldown: f32,
    /// Seconds until the magazine has one more round.
    pub reload: f32,
    /// Seconds the item works after the button: rack open, coil discharging, plow thrusting.
    pub active: f32,
    /// Heat per use.
    pub heat: f32,
    /// Damage of one blast, one sentry nail or one shove.
    pub damage: f32,
    /// Blast radius, puddle radius or pulse radius.
    pub radius: f32,
    /// Lock range for missiles, reach of the plow, the EMP and the sentry's gun.
    pub range: f32,
    /// Speed of what it launches.
    pub speed: f32,
    /// Seconds a missile flies, a mine or a puddle lies, a sentry stands.
    pub life: f32,
}

const MISSILES: SecondarySpec = SecondarySpec {
    ammo: 4,
    cooldown: 0.6,
    reload: 10.0,
    active: 0.5,
    heat: 0.04,
    damage: 10.5,
    radius: 8.0,
    range: 280.0,
    speed: 150.0,
    life: 3.4,
};

const MINES: SecondarySpec = SecondarySpec {
    ammo: 4,
    cooldown: 0.9,
    reload: 8.0,
    active: 0.3,
    heat: 0.0,
    damage: 56.0,
    radius: 11.0,
    range: 0.0,
    speed: 0.0,
    life: 70.0,
};

const GLUE: SecondarySpec = SecondarySpec {
    ammo: 3,
    cooldown: 1.2,
    reload: 6.0,
    active: 0.3,
    heat: 0.02,
    damage: 0.0,
    radius: 10.0,
    range: 60.0,
    speed: 26.0,
    life: 12.0,
};

const OIL: SecondarySpec = SecondarySpec {
    ammo: 3,
    cooldown: 1.2,
    reload: 6.0,
    active: 0.3,
    heat: 0.02,
    damage: 0.0,
    radius: 10.0,
    range: 60.0,
    speed: 26.0,
    life: 14.0,
};

const EMP: SecondarySpec = SecondarySpec {
    ammo: 2,
    cooldown: 5.0,
    reload: 14.0,
    active: 0.4,
    heat: 0.15,
    damage: 6.0,
    radius: 32.0,
    range: 32.0,
    speed: 0.0,
    life: 0.0,
};

const PLOW: SecondarySpec = SecondarySpec {
    ammo: 1,
    cooldown: 3.2,
    reload: 1.0,
    active: 0.35,
    heat: 0.05,
    damage: 4.0,
    radius: 0.0,
    range: 6.0,
    speed: 0.0,
    life: 0.0,
};

const SENTRY: SecondarySpec = SecondarySpec {
    ammo: 1,
    cooldown: 2.0,
    reload: 35.0,
    active: 1.0,
    heat: 0.0,
    damage: 0.68,
    radius: 100.0,
    range: 100.0,
    speed: 0.0,
    life: 30.0,
};

impl SecondaryWeapon {
    pub fn spec(self) -> &'static SecondarySpec {
        match self {
            Self::HomingMissiles => &MISSILES,
            Self::CapMines => &MINES,
            Self::GlueDispenser => &GLUE,
            Self::OilDispenser => &OIL,
            Self::EmpShock => &EMP,
            Self::RamPlow => &PLOW,
            Self::SentryTrailer => &SENTRY,
        }
    }
}

/// Lock-on: half-angle of the cone around the driver's view in radians, seconds to a full lock,
/// and how fast a lock fades per second when the target slips out of the cone.
pub const LOCK_CONE: f32 = 0.30;
pub const LOCK_TIME: f32 = 0.8;
pub const LOCK_DECAY: f32 = 1.6;
/// Lock-on: a lock that has faded to this share counts as lost. Until then it is no news when it is
/// complete again: targets drive past table legs all the time.
pub const LOCK_LOST: f32 = 0.5;

/// Missile: speed out of the tube, and seconds until it flies at full speed.
pub const MISSILE_LAUNCH_SPEED: f32 = 70.0;
pub const MISSILE_BURN_TIME: f32 = 0.5;
/// Missile: upward slope at launch. The tubes of the rack point up by about 25 degrees.
pub const MISSILE_CLIMB: f32 = 0.466;
/// Missile: seconds until the seeker steers.
pub const MISSILE_ARM_TIME: f32 = 0.18;
/// Missile: how fast the nose turns, radians/s, and the share left while the target boosts.
pub const MISSILE_TURN_RATE: f32 = 3.4;
pub const MISSILE_BOOST_DODGE: f32 = 0.5;
/// Missile: gain of the navigation, and of simply turning towards the target.
pub const MISSILE_NAV_GAIN: f32 = 3.6;
pub const MISSILE_PURSUIT: f32 = 2.4;
/// Missile: how high above the target it aims per unit of distance, and at most.
pub const MISSILE_CRUISE: f32 = 0.10;
pub const MISSILE_CRUISE_MAX: f32 = 7.0;
/// Missile: how close to the target it bursts, and how long it keeps chasing without seeing it.
pub const MISSILE_PROXIMITY: f32 = 1.6;
pub const MISSILE_BLIND_TIME: f32 = 0.45;
/// Missile: the seeker looks this wide (half-angle, radians) around the flight direction.
pub const MISSILE_SEEKER_CONE: f32 = 0.95;
/// Missile: push of its blast.
pub const MISSILE_KICK: f32 = 0.8;

/// Mines: seconds until a dropped mine can go off, and the fuse after somebody comes near.
pub const MINE_ARM_TIME: f32 = 0.9;
pub const MINE_FUSE: f32 = 0.13;
/// Mines: distance at which a car sets it off, and at which it starts to beep, how often.
pub const MINE_TRIGGER: f32 = 4.5;
pub const MINE_WARNING: f32 = 16.0;
pub const MINE_BEEP_PERIOD: f32 = 0.4;
/// Mines: the most one driver may have out.
pub const MINE_LIMIT: usize = 5;
/// Mines: share of the car's speed a dropped mine keeps, and its own speed backwards.
pub const MINE_CARRY: f32 = 0.3;
pub const MINE_TOSS: f32 = 12.0;
/// Mines: push of the blast.
pub const MINE_KICK: f32 = 1.3;
/// Mines: a blast sets off mines in this share of its radius, after this fuse.
pub const MINE_CHAIN_REACH: f32 = 1.0;
pub const MINE_CHAIN_FUSE: f32 = 0.12;
/// Mines: how close a nail or beam, a flame and a blade must pass to set one off.
pub const MINE_SHOT_RADIUS: f32 = 1.3;
pub const MINE_FLAME_RADIUS: f32 = 4.0;
pub const MINE_SAW_RADIUS: f32 = 2.4;

/// Globs: share of the car's speed they keep, upward speed, seconds of effect on a direct hit.
pub const GLOB_CARRY: f32 = 0.35;
pub const GLOB_LIFT: f32 = 14.0;
pub const GLOB_HIT_SECONDS: f32 = 2.4;
/// Puddles: vehicles keep the effect this long after they leave, seconds.
pub const PATCH_LINGER: f32 = 1.0;
/// Puddles: a wheel this far above or below still stands in it.
pub const PATCH_HEIGHT: f32 = 2.0;
/// Puddles: the most one driver may have out.
pub const PATCH_LIMIT: usize = 3;
/// Burning oil: seconds a puddle burns, damage per second in it, seconds a car burns after leaving.
pub const OIL_FIRE_SECONDS: f32 = 6.0;
pub const OIL_FIRE_DPS: f32 = 19.0;
pub const OIL_BURN_SECONDS: f32 = 1.5;
/// Burning oil: seconds until the fire spreads to a puddle that touches it.
pub const OIL_SPREAD_DELAY: f32 = 0.5;

/// EMP: seconds of short circuit at the edge and at the coil.
pub const EMP_MIN: f32 = 0.6;
pub const EMP_MAX: f32 = 1.8;
/// EMP: share of the pulse that gets around cover.
pub const EMP_COVER: f32 = 0.35;
/// EMP: afterwards the electronics take only this share of the next pulse, for this many seconds.
pub const EMP_GUARD_SHARE: f32 = 0.35;
pub const EMP_GUARD_SECONDS: f32 = 3.0;
/// EMP: share of the boost tank it drains.
pub const EMP_BOOST_DRAIN: f32 = 0.5;

/// Plow: speed of the lunge, and the speed kick on whoever is shoved, thrown up at this slope.
pub const SHOVE_LUNGE: f32 = 16.0;
pub const SHOVE_KICK: f32 = 38.0;
pub const SHOVE_LIFT: f32 = 0.35;
/// Plow: multiplier on ramming with the nose. Part of
/// [`VehicleStats::ram_power`](crate::stats::VehicleStats::ram_power).
pub const PLOW_RAM: f32 = 1.2;

/// Sentry: half the size of its box, mass, hit points.
pub const SENTRY_HALF: Vec3 = Vec3::new(1.6, 1.5, 2.4);
pub const SENTRY_MASS: f32 = 70.0;
pub const SENTRY_HEALTH: f32 = 60.0;
/// Sentry: height of the gun above the ground, seconds until it stands and shoots, seconds between
/// shots, scatter in radians, turning speed in radians/s.
pub const SENTRY_GUN_HEIGHT: f32 = 2.9;
pub const SENTRY_SETUP: f32 = 1.2;
pub const SENTRY_INTERVAL: f32 = 0.12;
pub const SENTRY_SPREAD: f32 = 0.03;
pub const SENTRY_TURN: f32 = 3.2;
/// Sentry: seconds an EMP switches it off, and the size of the bang when it is shot apart.
pub const SENTRY_EMP: f32 = 3.5;
pub const SENTRY_BLAST: f32 = 9.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_sane_numbers() {
        for item in SecondaryWeapon::ALL {
            let spec = item.spec();
            assert!(spec.ammo >= 1 && spec.cooldown > 0.0, "{item:?}");
            assert!(
                spec.reload > 0.0 && spec.active <= spec.cooldown,
                "{item:?}"
            );
        }
    }

    #[test]
    fn a_mine_can_reach_what_sets_it_off() {
        assert!(MINE_TRIGGER < SecondaryWeapon::CapMines.spec().radius);
        const { assert!(MINE_TRIGGER < MINE_WARNING) };
    }
}
