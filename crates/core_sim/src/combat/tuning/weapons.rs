//! Numbers of the five main weapons.

use crate::loadout::PrimaryWeapon;

/// What a main weapon does, as far as bots, the HUD and the tests need to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimarySpec {
    /// One hit, before armour and the damage table.
    pub damage: f32,
    /// Seconds between shots at full rate (gatling: fully spun up).
    pub interval: f32,
    /// Heat per shot.
    pub heat: f32,
    /// How far it reaches, or for flying shots, how far it is worth shooting.
    pub range: f32,
    /// Full damage up to here; from here to `range` it falls to the share `far_damage`.
    pub near: f32,
    pub far_damage: f32,
    /// Half-angle of the scatter of a cold weapon, radians. Torch: half-angle of the flame.
    pub spread: f32,
    /// Scatter added at full heat (and full spin), radians.
    pub spread_growth: f32,
    /// Seconds to spin up or charge. 0 = fires at once.
    pub warm_up: f32,
    /// Speed kick for the shooter per shot, units/s on a car of [`KICK_MASS`](super::KICK_MASS).
    /// Goes with the square root of the mass: heavy cars barely notice, light ones are thrown back.
    pub recoil: f32,
    /// The same for whatever is hit.
    pub knock: f32,
}

const GATLING: PrimarySpec = PrimarySpec {
    damage: 3.2,
    interval: 0.07,
    heat: 0.022,
    range: 150.0,
    near: 60.0,
    far_damage: 0.45,
    spread: 0.014,
    spread_growth: 0.032,
    warm_up: 0.6,
    recoil: 0.08,
    knock: 0.1,
};

// One big thump every two seconds. It reaches several cars at once, so in a crowd it does far more
// than the number says.
const CANNON: PrimarySpec = PrimarySpec {
    damage: 70.0,
    interval: 1.9,
    heat: 0.26,
    range: 260.0,
    near: 260.0,
    far_damage: 1.0,
    spread: 0.004,
    spread_growth: 0.006,
    warm_up: 0.0,
    recoil: 6.0,
    knock: 4.5,
};

const RAIL: PrimarySpec = PrimarySpec {
    damage: 42.0,
    interval: 1.0,
    heat: 0.38,
    range: 420.0,
    near: 420.0,
    far_damage: 1.0,
    spread: 0.0,
    spread_growth: 0.0,
    warm_up: 1.0,
    recoil: 3.5,
    knock: 3.0,
};

const TORCH: PrimarySpec = PrimarySpec {
    damage: 2.65,
    interval: 0.1,
    heat: 0.030,
    range: 26.0,
    near: 14.0,
    far_damage: 0.5,
    spread: 0.22,
    spread_growth: 0.0,
    warm_up: 0.0,
    recoil: 0.0,
    knock: 0.0,
};

const SAW: PrimarySpec = PrimarySpec {
    damage: 16.0,
    interval: 0.75,
    heat: 0.13,
    range: 600.0,
    near: 600.0,
    far_damage: 1.0,
    spread: 0.006,
    spread_growth: 0.01,
    warm_up: 0.8,
    recoil: 1.2,
    knock: 2.4,
};

impl PrimaryWeapon {
    /// Holding the trigger builds up a charge, and letting go fires it.
    pub fn charges(self) -> bool {
        matches!(self, Self::RailZapper | Self::SawLauncher)
    }

    pub fn spec(self) -> &'static PrimarySpec {
        match self {
            Self::NailGatling => &GATLING,
            Self::Mortar => &CANNON,
            Self::RailZapper => &RAIL,
            Self::Torch => &TORCH,
            Self::SawLauncher => &SAW,
        }
    }
}

/// The pivot of the gun above its mount point, and the muzzle in front of the pivot, both times the
/// mount scale of the shell. The weapon models are built to these two numbers.
pub const GUN_HEIGHT: f32 = 0.45;
pub const GUN_LENGTH: f32 = 1.6;
/// How fast [`PrimaryState::recoil`](super::super::PrimaryState::recoil) falls back to 0, per
/// second.
pub const RECOIL_RECOVERY: f32 = 5.0;
/// A main weapon that is about to come off scatters and waits this much more, as a share.
pub const WORN_WEAPON: f32 = 0.6;

/// Nails: chance that a hit on a wheel lets the air out.
pub const NAIL_POP_CHANCE: f32 = 0.05;
/// Saw blades: the same, for each blade that cuts a wheel.
pub const SAW_POP_CHANCE: f32 = 0.40;
/// Gatling: the barrels spin at this share of the full rate before the first nail leaves.
pub const GATLING_MIN_SPIN: f32 = 0.25;
/// Gatling: the rate at the start of the spin-up, as a share of the full rate.
pub const GATLING_SLOW_RATE: f32 = 0.35;
/// Gatling: how fast the barrels slow down after the trigger is released, per second.
pub const GATLING_SPIN_DOWN: f32 = 1.4;

/// Cannon: blast radius.
pub const CANNON_BLAST: f32 = 12.0;
/// Cannon: muzzle speed on light shells (lobbed), middle shells and tanks (flat).
pub const CANNON_SPEED_LIGHT: f32 = 130.0;
pub const CANNON_SPEED_MIDDLE: f32 = 170.0;
pub const CANNON_SPEED_TANK: f32 = 240.0;
/// Cannon: extra damage a tank gun does over the same shell from a mortar.
pub const CANNON_TANK_BONUS: f32 = 1.25;
/// How shells, blades, mines and globs fall, units/s². A little harder than cars do, which keeps the
/// arcs flat and quick.
pub const SHELL_GRAVITY: f32 = 55.0;
/// A shell that has flown this long without hitting anything bursts.
pub const SHELL_LIFE: f32 = 6.0;

/// Rail: shots below this charge only fizzle.
pub const RAIL_MIN_CHARGE: f32 = 0.35;
/// Rail: damage at the minimum charge, as a share of full.
pub const RAIL_MIN_DAMAGE: f32 = 0.35;
/// Rail: heat per second while a full charge is held. An overheated coil loses its charge.
pub const RAIL_HOLD_HEAT: f32 = 0.45;
/// Rail: damage and reach of the arc to a second target.
pub const RAIL_ARC_SHARE: f32 = 0.55;
pub const RAIL_ARC_REACH: f32 = 30.0;
/// Rail: it goes through this many props of up to this many hit points; stronger things stop it.
pub const RAIL_PIERCES: usize = 3;
pub const RAIL_PIERCE_HIT_POINTS: f32 = 400.0;

/// Torch: seconds a vehicle burns after the last flame touched it, and burn damage per second.
pub const TORCH_BURN_SECONDS: f32 = 2.5;
pub const BURN_DPS: f32 = 4.5;
/// Seconds between two bites of a fire.
pub const BURN_PULSE: f32 = 0.1;

/// Saw: launch speed of a tap, and of a full charge, which crosses the room. A charge buys distance and no
/// damage. How it falls, units/s² (flatter than a shell: it is thin and spins), seconds it lasts, bounces it survives, radius of the blade.
pub const SAW_SPEED: [f32; 2] = [220.0, 480.0];
pub const SAW_GRAVITY: f32 = 34.0;
pub const SAW_LIFE: f32 = 4.6;
pub const SAW_BOUNCES: u8 = 7;
pub const SAW_RADIUS: f32 = 1.1;
/// Saw: how thick it is for whoever it flies past, as a share of its radius, in the air and on its rim.
pub const SAW_REACH: [f32; 2] = [1.0, 0.5];
/// Saw: how far below its rim a blade that already rolls still finds the ground, and the steepest ground it climbs (the
/// upward part of the ground's normal).
pub const SAW_GROUND_SNAP: f32 = 0.6;
pub const SAW_STEEPEST: f32 = 0.6;
/// Saw: speed lost per second on the ground, the speed it never falls below, and the share it keeps
/// when it bounces off something or cuts somebody.
pub const SAW_DRAG: f32 = 90.0;
pub const SAW_SLOWEST: f32 = 70.0;
pub const SAW_BOUNCE_KEEP: f32 = 0.9;
pub const SAW_CUT_SLOWDOWN: f32 = 0.82;
/// Saw: seconds before it may cut the same vehicle again.
pub const SAW_REHIT: f32 = 0.7;

/// Seconds in which a shot cannot hit the car it came from.
pub const OWNER_GRACE: f32 = 0.25;
/// The most projectiles in the arena. Beyond it the oldest disappear.
pub const PROJECTILE_CAP: usize = 160;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_has_sane_numbers() {
        for weapon in PrimaryWeapon::ALL {
            let spec = weapon.spec();
            assert!(spec.damage > 0.0 && spec.interval > 0.0 && spec.range > 0.0);
            assert!(spec.near <= spec.range && spec.far_damage <= 1.0);
            assert!(spec.heat > 0.0 && spec.heat < 0.6, "{weapon:?}");
        }
    }
}
