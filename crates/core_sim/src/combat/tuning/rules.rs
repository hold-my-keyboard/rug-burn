//! Numbers of the rules that hold for every weapon: explosions, parts, ramming, who counters whom.

use crate::combat::DamageSource;
use crate::loadout::{PrimaryWeapon, SecondaryWeapon};
use crate::shells::VehicleClass;

/// Blast: the shooter's own share of the damage.
pub const BLAST_SELF: f32 = 0.5;
/// Blast: speed kick at the centre on a car of [`KICK_MASS`], and how much of it goes upward.
pub const BLAST_KICK: f32 = 10.0;
pub const BLAST_LIFT: f32 = 0.30;
/// The same kick for loose toys. They may fly; nobody has to drive them.
pub const BLAST_TOSS: f32 = 18.0;
/// The mass that speed kicks are written for. Four times the mass gets half the kick.
pub const KICK_MASS: f32 = 60.0;
/// The most speed one push may give a car and anything else, units/s.
pub const KNOCK_MAX_SPEED: [f32; 2] = [24.0, 50.0];
/// Pushes off the centre turn a car, and anything else, by this share of what physics says, and at most
/// this fast in radians/s. Cars that roll over at every hit are funny once.
pub const KNOCK_LEVER: [f32; 2] = [0.20, 0.35];
pub const KNOCK_MAX_SPIN: [f32; 2] = [1.0, 3.0];
/// The mass a prop counts with when a shot nudges it.
pub const PROP_KNOCK_MASS: f32 = 12.0;
/// The pop of a wreck: shoves what is near and lights oil, hurts nobody.
pub const WRECK_BLAST_RADIUS: f32 = 11.0;
pub const WRECK_BLAST_KICK: f32 = 0.5;

/// Overcharge: damage multiplier.
pub const OVERCHARGE_FACTOR: f32 = 1.5;
/// A supercharged main weapon makes no heat. Pause between two shots as a share of the usual one, and how
/// much faster a charge builds up.
pub const SUPER_PAUSE: f32 = 0.5;
pub const SUPER_CHARGING: f32 = 3.0;
/// Supercharged cannon and saw: this many shells or blades at once, this far apart, radians.
pub const SUPER_FAN: usize = 3;
pub const SUPER_FAN_ANGLE: f32 = 0.07;
/// Supercharged torch: reach and damage of the flame. The rail's damage.
pub const SUPER_FLAME: f32 = 2.0;
pub const SUPER_BURN: f32 = 1.5;
pub const SUPER_RAIL: f32 = 1.4;
/// A supercharged item uses up no ammo and waits this share of the usual pause, and hits this much harder.
pub const SUPER_ITEM_PAUSE: f32 = 0.45;
pub const SUPER_POWER: f32 = 1.75;
/// It also locks this much faster, and pulses, puddles and shoves are this much bigger.
pub const SUPER_LOCK: f32 = 4.0;
pub const SUPER_SIZE: f32 = 1.7;
/// Seconds of the shield from a pickup.
pub const SHIELD_PICKUP_SECONDS: f32 = 6.0;
/// A fall, a fire or an own mine this soon after a hit counts for whoever hit.
pub const CREDIT_SECONDS: f32 = 6.0;

/// Parts: damage equal to this share of a vehicle's hit points takes a body part off. Hubs and
/// weapons are smaller and break sooner.
pub const PART_TOUGHNESS: f32 = 0.42;
pub const HUB_TOUGHNESS: f32 = 0.30;
pub const WEAPON_TOUGHNESS: f32 = 0.45;
pub const PLOW_TOUGHNESS: f32 = 1.1;
/// Damage on a spot gets this much worse as the part there goes from whole to gone.
pub const PART_EXPOSURE: f32 = 0.35;
/// How an explosion is shared out: the part it hits and each neighbour.
pub const BLAST_DENT_MAIN: f32 = 0.6;
pub const BLAST_DENT_NEXT: f32 = 0.25;
/// Speed at which a lost part flies off, on top of the car's own.
pub const PART_FLING: f32 = 8.0;

/// Collisions slower than this are not worth looking at, units/s.
pub const CRASH_SPEED: f32 = 4.8;
/// One crash takes several ticks; for this long only its hardest moment counts.
pub const CRASH_MEMORY: f32 = 0.35;
/// Ramming: how much faster a victim leaves than an equal push would make it.
pub const RAM_BOUNCE: f32 = 1.1;
/// Ramming: speed changes up to this one are free, and damage per unit/s beyond it.
pub const RAM_FREE_JOLT: f32 = 6.0;
pub const RAM_DAMAGE: f32 = 1.9;
/// Ramming: the share of the damage a car takes that did nothing to cause the crash. The one that
/// did takes the same share back.
pub const RAM_OWN_SHARE: f32 = 0.35;
/// Ramming: the largest share of its hit points a car loses in one crash with somebody who is not
/// heavy enough to crush it.
pub const RAM_WORST_SHARE: f32 = 0.2;
/// Crushing: heavier by [`CRUSH_RATIO`](super::super::CRUSH_RATIO) and a jolt beyond this one.
pub const CRUSH_JOLT: f32 = 7.2;
/// Crushing: damage multiplier, what each further step of the mass ratio adds, and up to how many.
pub const CRUSH_BASE: f32 = 2.6;
pub const CRUSH_PER_RATIO: f32 = 0.45;
pub const CRUSH_RATIO_CAP: f32 = 4.0;
/// Somebody who drives over a car without running into it first does this share of a crash.
pub const CRUSH_ROLLED: f32 = 0.5;
/// Crushing by something that cannot climb: how much it dents the body flat, the speed kick it
/// throws the victim with, how much of it goes upward, and the closing speed for the full throw.
pub const CRUSH_SQUASH: f32 = 0.45;
pub const CRUSH_LAUNCH: f32 = 18.0;
pub const CRUSH_LIFT: f32 = 0.45;
pub const CRUSH_FULL_LAUNCH: f32 = 42.0;
/// A squash from here on is flat: other cars drive over it.
pub const FLAT_FROM: f32 = 0.6;
/// How fast a squashed body springs back, per second.
pub const SQUASH_RECOVERY: f32 = 0.9;
/// Under a heavy car: damage per second when it weighs [`STOMP_RATIO`] times as much as whoever
/// lies below. More weight does more, up to [`STOMP_CAP`] times that, less weight does less.
pub const STOMP_DPS: f32 = 126.0;
pub const STOMP_RATIO: f32 = 4.0;
pub const STOMP_CAP: f32 = 1.5;
/// Under a heavy car: seconds between two bites, speed kept per tick.
pub const STOMP_PULSE: f32 = 0.1;
pub const PINNED_DRAG: f32 = 0.85;

/// Driving into breakable props: speed from which it hurts them, and damage per unit/s beyond.
pub const PROP_BREAK_SPEED: f32 = 8.5;
pub const PROP_RAM_DAMAGE: f32 = 2.0;
/// Props that fly into cars: speed change that is free, and damage per unit/s beyond it.
pub const PROP_FREE_JOLT: f32 = 4.5;
pub const PROP_DAMAGE: f32 = 1.4;
/// A prop hit at this speed belongs to the driver for a while: what it hits is their doing.
pub const PROP_FLING_SPEED: f32 = 6.0;
pub const FLUNG_SECONDS: f32 = 4.0;

/// Falling: speeds up to this one are free (about the height of the bed), damage per unit/s
/// beyond it, and the largest share of the hit points one landing may take.
pub const FALL_FREE_SPEED: f32 = 54.0;
pub const FALL_DAMAGE: f32 = 0.6;
pub const FALL_WORST_SHARE: f32 = 0.2;

/// How much a hit of one kind hurts one class: the counters the game is built on.
pub fn class_factor(source: DamageSource, class: VehicleClass) -> f32 {
    use DamageSource::{Fire, Primary, Secondary};
    use PrimaryWeapon as P;
    use SecondaryWeapon as S;
    use VehicleClass as C;
    match (source, class) {
        // Nails shred light plastic and bounce off tank plate.
        (Primary(P::NailGatling) | Secondary(S::SentryTrailer), C::Buggy) => 1.25,
        (Primary(P::NailGatling) | Secondary(S::SentryTrailer), C::Crawler) => 0.9,
        (Primary(P::NailGatling) | Secondary(S::SentryTrailer), C::BigRig) => 0.8,
        (Primary(P::NailGatling) | Secondary(S::SentryTrailer), C::Tank) => 0.62,
        // The rail coil is the answer to armour.
        (Primary(P::RailZapper), C::Tank) => 1.6,
        (Primary(P::RailZapper), C::BigRig) => 1.25,
        (Primary(P::RailZapper), C::Crawler) => 1.1,
        (Primary(P::RailZapper), C::Buggy) => 0.9,
        // Fire eats thin plastic. Thick plate only gets hot, but there is a crew behind it.
        (Primary(P::Torch) | Fire, C::Buggy) => 1.2,
        (Primary(P::Torch) | Fire, C::Muscle) => 1.1,
        // Blades cut tyres and soft bodies, not plate.
        (Primary(P::SawLauncher), C::Tank) => 0.9,
        (Primary(P::SawLauncher), C::BigRig) => 0.9,
        (Primary(P::SawLauncher), C::Buggy) => 1.1,
        // Missiles are general purpose; plate takes a little off.
        (Secondary(S::HomingMissiles), C::Tank) => 0.95,
        (Secondary(S::HomingMissiles), C::Buggy) => 1.1,
        // Steel does not give: what bursts or rams against it does its full work. A light car is
        // carried along by the blast instead: slow shells are the wrong tool against buggies.
        (Primary(P::Mortar) | Secondary(S::CapMines), C::Tank) => 1.15,
        (Primary(P::Mortar), C::Buggy) => 0.8,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_is_the_tank_answer_and_nails_are_the_buggy_answer() {
        let rail = |c| class_factor(DamageSource::Primary(PrimaryWeapon::RailZapper), c);
        let nails = |c| class_factor(DamageSource::Primary(PrimaryWeapon::NailGatling), c);
        assert!(rail(VehicleClass::Tank) > rail(VehicleClass::Buggy) * 1.5);
        assert!(nails(VehicleClass::Buggy) > nails(VehicleClass::Tank) * 2.0);
    }

    #[test]
    fn slow_shells_do_least_to_a_buggy() {
        let shell = |c| class_factor(DamageSource::Primary(PrimaryWeapon::Mortar), c);
        let least = VehicleClass::ALL.map(shell).into_iter().fold(1.0, f32::min);
        assert_eq!(shell(VehicleClass::Buggy), least);
        assert!(shell(VehicleClass::Tank) > shell(VehicleClass::Buggy));
    }
}
