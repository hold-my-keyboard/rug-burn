//! The main weapon: when it fires, and what leaves the muzzle.
//!
//! [`pull_trigger`] decides *when* and is a pure function of the weapon's own state. What a shot does
//! is in [`instant`] for weapons that hit at once and in
//! [`projectiles`](super::projectiles) for those that fly.

mod instant;

use super::aim::{Barrel, barrel, effective_range, lob, muzzle_speed};
use super::blast::{Knock, kick};
use super::effects::Effects;
use super::field::{Field, Loose};
use super::parts::primary_condition;
use super::projectiles::launch;
use super::tuning::*;
use super::types::*;
use crate::fx::FxCue;
use crate::loadout::{Loadout, PrimaryWeapon};
use crate::modes::Ghost;
use crate::schedule::SimRole;
use crate::shells::VehicleClass;
use crate::stats::VehicleStats;
use crate::units::TICK;
use crate::vehicle::{DriveInput, Simulated, SlotId, Turret, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;

/// What the driver and the condition of the car allow the weapon to do this tick.
#[derive(Clone, Copy, Debug)]
pub struct Pull {
    /// The trigger is down.
    pub held: bool,
    /// Not overheated, not shot off, no short circuit.
    pub able: bool,
    /// Seconds between two shots on this car.
    pub interval: f32,
    /// How many times as fast it spins up or charges.
    pub quick: f32,
}

/// Runs spin-up, charge and cooldown for one tick. Returns the strength of the shot that leaves
/// now (1 = full), if one does.
pub fn pull_trigger(weapon: PrimaryWeapon, gun: &mut PrimaryState, pull: Pull) -> Option<f32> {
    let spec = weapon.spec();
    let left = gun.cooldown - TICK;
    let ready = left <= 0.0;
    gun.cooldown = left.max(0.0);
    gun.recoil = (gun.recoil - TICK * RECOIL_RECOVERY).max(0.0);
    let on = pull.held && pull.able;
    let released = gun.trigger && !pull.held;
    gun.trigger = pull.held;

    let shot = match weapon {
        PrimaryWeapon::NailGatling => {
            let spin = if on {
                TICK * pull.quick / spec.warm_up
            } else {
                -TICK * GATLING_SPIN_DOWN
            };
            gun.charge = (gun.charge + spin).clamp(0.0, 1.0);
            gun.firing = on && gun.charge >= GATLING_MIN_SPIN;
            (gun.firing && ready).then_some(1.0)
        }
        PrimaryWeapon::Mortar => {
            gun.firing = false;
            (on && ready).then_some(1.0)
        }
        PrimaryWeapon::SawLauncher if on && ready => {
            // Full is full: it may be held for as long as one likes.
            gun.charge = (gun.charge + TICK * pull.quick / spec.warm_up).min(1.0);
            gun.firing = true;
            None
        }
        PrimaryWeapon::SawLauncher => {
            let stored = std::mem::take(&mut gun.charge);
            gun.firing = false;
            (released && pull.able && stored > 0.0).then_some(stored)
        }
        PrimaryWeapon::Torch => {
            gun.firing = on;
            (on && ready).then_some(1.0)
        }
        PrimaryWeapon::RailZapper if on && ready => {
            gun.charge = (gun.charge + TICK * pull.quick / spec.warm_up).min(1.0);
            gun.firing = true;
            None
        }
        PrimaryWeapon::RailZapper => {
            // Let go, or cut off: what is stored leaves through the muzzle or is lost.
            let stored = std::mem::take(&mut gun.charge);
            gun.firing = false;
            let fires = released && pull.able && stored >= RAIL_MIN_CHARGE;
            fires.then(|| {
                let above = (stored - RAIL_MIN_CHARGE) / (1.0 - RAIL_MIN_CHARGE);
                RAIL_MIN_DAMAGE + (1.0 - RAIL_MIN_DAMAGE) * above
            })
        }
    };
    if shot.is_some() {
        let rate = if weapon == PrimaryWeapon::NailGatling {
            GATLING_SLOW_RATE + (1.0 - GATLING_SLOW_RATE) * gun.charge
        } else {
            1.0
        };
        // Carry the fraction of a tick over, or fast weapons would lose shots to rounding.
        gun.cooldown = pull.interval / rate + left.max(-TICK);
        gun.recoil = 1.0;
        gun.barrel = gun.barrel.wrapping_add(1);
    }
    shot
}

/// Position of the muzzle and direction of the barrel in the world.
pub fn muzzle(vehicle: &Vehicle, turret: &Turret, position: Vec3, rotation: Quat) -> (Vec3, Vec3) {
    let gun = barrel(vehicle.shell, turret, position, rotation);
    (gun.muzzle, gun.direction)
}

/// The ways of all shots that leave together: one, or a flat fan of them.
fn fan(direction: Vec3, supercharged: bool) -> impl Iterator<Item = Vec3> {
    let count = if supercharged { SUPER_FAN } else { 1 };
    (0..count).map(move |n| {
        let off = n as f32 - (count - 1) as f32 / 2.0;
        Quat::from_rotation_y(off * SUPER_FAN_ANGLE) * direction
    })
}

/// One shot on its way out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shot {
    pub shooter: Entity,
    pub slot: SlotId,
    pub weapon: PrimaryWeapon,
    pub from: Vec3,
    pub direction: Vec3,
    /// Damage multiplier: charge and overcharge.
    pub power: f32,
}

impl Shot {
    pub fn source(&self) -> DamageSource {
        DamageSource::Primary(self.weapon)
    }
}

type Shooter<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    &'a VehicleStats,
    &'a DriveInput,
    &'a Turret,
    &'a Parts,
    &'a Position,
    &'a Rotation,
    &'a ComputedMass,
    &'a mut Status,
    &'a mut PrimaryState,
    &'a mut VehicleState,
);

/// Fires every main weapon. On a network client it runs for the player's own car only and causes
/// nothing but cues, heat and recoil; the server decides what was hit.
pub fn fire_primaries(
    mut commands: Commands,
    role: Res<SimRole>,
    field: Field,
    mut shooters: Query<Shooter, (With<Simulated>, Without<Ghost>)>,
    mut patches: Query<(&Position, &mut GroundPatch), Loose>,
    mut mines: Query<(&Position, &mut Projectile), Loose>,
    mut out: Effects,
) {
    let decides = *role == SimRole::Authority;
    for (
        entity,
        vehicle,
        loadout,
        stats,
        input,
        turret,
        parts,
        at,
        rotation,
        mass,
        mut status,
        mut gun,
        mut state,
    ) in &mut shooters
    {
        let weapon = loadout.primary;
        let spec = weapon.spec();
        // A shot-up weapon scatters wider and cycles slower.
        let condition = primary_condition(parts);
        let worn = 1.0 + WORN_WEAPON * (1.0 - condition);
        let was_firing = gun.firing;
        let supercharged = status.super_gun > 0.0;
        let shot = pull_trigger(
            weapon,
            &mut gun,
            Pull {
                held: input.fire_primary,
                able: condition > 0.0 && status.emp <= 0.0 && !state.overheated,
                interval: spec.interval
                    * stats.fire_interval
                    * worn
                    * match weapon {
                        // Three shells at a time are enough of a change.
                        PrimaryWeapon::Mortar => 1.0,
                        _ if supercharged => SUPER_PAUSE,
                        _ => 1.0,
                    },
                quick: if supercharged { SUPER_CHARGING } else { 1.0 },
            },
        );
        gun.spread = (spec.spread + spec.spread_growth * state.heat.max(gun.charge * 0.6)) * worn;
        let mut heat = 0.0;
        if weapon == PrimaryWeapon::RailZapper && gun.charge >= 1.0 {
            // Holding a full charge cooks the coil.
            heat += RAIL_HOLD_HEAT * TICK;
        }
        if gun.firing || shot.is_some() {
            end_spawn_shield(&mut status);
        }
        if let Some(strength) = shot {
            heat += spec.heat;
            let overcharged = status.overcharge > 0.0;
            let gun_at = barrel(vehicle.shell, turret, at.0, rotation.0);
            let shot = Shot {
                shooter: entity,
                slot: vehicle.slot,
                weapon,
                from: clear_muzzle(&field, entity, &gun_at),
                direction: gun_at.direction,
                // The charge of a saw is speed, not damage.
                power: if weapon == PrimaryWeapon::SawLauncher {
                    1.0
                } else {
                    strength
                } * if overcharged { OVERCHARGE_FACTOR } else { 1.0 }
                    * match weapon {
                        PrimaryWeapon::Torch if supercharged => SUPER_BURN,
                        PrimaryWeapon::RailZapper if supercharged => SUPER_RAIL,
                        _ => 1.0,
                    },
            };
            let jitter = shot_jitter(vehicle.slot, gun.barrel) * gun.spread;
            let direction = match weapon {
                PrimaryWeapon::NailGatling => {
                    let direction = scatter(shot.direction, jitter);
                    let nail = Shot { direction, ..shot };
                    instant::nail(&field, &nail, &mut mines, decides, &mut out);
                    direction
                }
                PrimaryWeapon::RailZapper => {
                    instant::rail(&field, &shot, &mut mines, decides, &mut out);
                    shot.direction
                }
                PrimaryWeapon::Torch => {
                    if decides {
                        let reach = if supercharged { SUPER_FLAME } else { 1.0 };
                        instant::flame(&field, &shot, reach, &mut patches, &mut mines, &mut out);
                    }
                    shot.direction
                }
                PrimaryWeapon::Mortar => {
                    let arc = arc_to_aim(&field, &shot, vehicle, rotation.0);
                    let direction = scatter(arc, jitter);
                    if decides {
                        let speed = muzzle_speed(weapon, vehicle.shell, 1.0).unwrap_or(0.0);
                        let bonus = if vehicle.spec().class == VehicleClass::Tank {
                            CANNON_TANK_BONUS
                        } else {
                            1.0
                        };
                        let shell =
                            Projectile::new(ProjectileKind::Shell, shot.slot, shot.power * bonus);
                        for way in fan(direction, supercharged) {
                            launch(&mut commands, shell, shot.from, way * speed);
                        }
                    }
                    direction
                }
                PrimaryWeapon::SawLauncher => {
                    let direction = scatter(shot.direction, jitter);
                    if decides {
                        let blade = Projectile::new(ProjectileKind::Saw, shot.slot, shot.power);
                        // Supercharged, a tap is as good as a full charge.
                        let charge = if supercharged { 1.0 } else { strength };
                        let speed = muzzle_speed(weapon, vehicle.shell, charge).unwrap_or(0.0);
                        for way in fan(direction, supercharged) {
                            launch(&mut commands, blade, shot.from, way * speed);
                        }
                    }
                    direction
                }
            };
            // The torch is a loop; one cue when it starts is enough.
            if weapon != PrimaryWeapon::Torch || !was_firing {
                out.fx.write(FxCue::Fired {
                    slot: shot.slot,
                    weapon: shot.source(),
                    muzzle: shot.from,
                    direction,
                });
            }
            if spec.recoil > 0.0 {
                out.knocks.write(Knock {
                    target: entity,
                    impulse: -direction * kick(spec.recoil * strength, mass.value()),
                    point: shot.from,
                });
            }
        }
        if heat > 0.0 && !supercharged {
            state.heat = (state.heat + heat).min(1.0);
            // The status tick cools before it looks, so it would never see a full gauge.
            state.overheated |= state.heat >= 1.0;
        }
    }
}

/// Spawn protection is for getting away, not for free shots.
pub(super) fn end_spawn_shield(status: &mut Status) {
    if !status.star {
        status.shielded = 0.0;
    }
}

/// Where the shot starts: at the muzzle, or at the pivot when the barrel pokes into something, so
/// that nobody shoots through the wall they lean against.
fn clear_muzzle(field: &Field, shooter: Entity, gun: &Barrel) -> Vec3 {
    let length = gun.pivot.distance(gun.muzzle);
    match field.ray(gun.pivot, gun.direction, length, &[shooter]) {
        Some(_) => gun.pivot,
        None => gun.muzzle,
    }
}

/// A point in the unit disc that depends only on who shoots and on the number of the shot, so the
/// server and the shooter's own computer scatter it the same way.
fn shot_jitter(slot: SlotId, shot: u8) -> Vec2 {
    let mut state = (u64::from(slot.0) << 8 | u64::from(shot)) + 1;
    let mut unit = || {
        // SplitMix64.
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((bits ^ (bits >> 31)) >> 40) as f32 / (1u32 << 24) as f32
    };
    Vec2::from_angle(unit() * std::f32::consts::TAU) * unit().sqrt()
}

fn scatter(direction: Vec3, jitter: Vec2) -> Vec3 {
    let side = direction.any_orthonormal_vector();
    (direction + side * jitter.x + direction.cross(side) * jitter.y).normalize_or(direction)
}

/// The launch direction that brings a shell down where the gun points, flat or lobbed depending on
/// the distance.
fn arc_to_aim(field: &Field, shot: &Shot, vehicle: &Vehicle, rotation: Quat) -> Vec3 {
    let reach = effective_range(shot.weapon, vehicle.shell);
    let distance = field
        .ray(shot.from, shot.direction, reach, &[shot.shooter])
        .map_or(reach, |hit| hit.distance);
    lob(
        vehicle.shell,
        shot.from,
        shot.from + shot.direction * distance,
        rotation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds the trigger as `held` says for `seconds` and returns the shots with their times.
    fn run(weapon: PrimaryWeapon, seconds: f32, held: impl Fn(f32) -> bool) -> Vec<(f32, f32)> {
        let mut gun = PrimaryState::default();
        let mut shots = Vec::new();
        for tick in 0..(seconds / TICK) as u32 {
            let time = tick as f32 * TICK;
            let pull = Pull {
                held: held(time),
                able: true,
                interval: weapon.spec().interval,
                quick: 1.0,
            };
            if let Some(power) = pull_trigger(weapon, &mut gun, pull) {
                shots.push((time, power));
            }
        }
        shots
    }

    #[test]
    fn the_gatling_spins_up_to_its_full_rate() {
        let spec = PrimaryWeapon::NailGatling.spec();
        let shots = run(PrimaryWeapon::NailGatling, 5.0, |_| true);
        let early = shots.iter().filter(|(t, _)| *t < 0.5).count() as f32;
        let late = shots.iter().filter(|(t, _)| *t >= 4.0).count() as f32;
        assert!(shots[0].0 > 0.05, "no shot before the barrels turn");
        assert!(early < late * 0.4, "{early} then {late}");
        assert!(
            (late - 1.0 / spec.interval).abs() <= 1.0,
            "{late} per second"
        );
    }

    #[test]
    fn a_rail_fires_when_released_and_stronger_with_more_charge() {
        let held_for = |seconds: f32| {
            let shots = run(PrimaryWeapon::RailZapper, 4.0, |t| t < seconds);
            assert!(shots.len() <= 1);
            shots.first().map(|s| s.1)
        };
        assert_eq!(held_for(0.1), None);
        let (half, full) = (held_for(0.6).unwrap(), held_for(2.0).unwrap());
        assert!(half < full && (full - 1.0).abs() < 1e-3, "{half} {full}");
    }

    #[test]
    fn slow_guns_keep_their_interval() {
        let weapon = PrimaryWeapon::Mortar;
        let shots = run(weapon, 10.0, |_| true);
        let expected = 10.0 / weapon.spec().interval;
        assert!((shots.len() as f32 - expected).abs() <= 1.0);
    }

    #[test]
    fn a_saw_waits_for_the_finger_and_charges_until_it_is_full() {
        let held_for = |seconds: f32| {
            let shots = run(PrimaryWeapon::SawLauncher, 6.0, |t| t < seconds);
            assert!(shots.len() <= 1, "one press, one blade");
            shots.first().map(|s| s.1)
        };
        assert!(held_for(0.03).unwrap() < 0.1, "a tap fires as well");
        let half = held_for(0.4).unwrap();
        assert!((0.4..0.6).contains(&half), "{half}");
        assert_eq!(held_for(0.9), Some(1.0));
        assert_eq!(held_for(4.0), Some(1.0), "and stays full");
        assert_eq!(held_for(9.0), None, "still held");
    }

    #[test]
    fn nothing_fires_while_the_gun_is_out_of_order() {
        for weapon in PrimaryWeapon::ALL {
            let mut gun = PrimaryState::default();
            for tick in 0..300 {
                let pull = Pull {
                    held: tick % 90 != 0,
                    able: false,
                    interval: 0.1,
                    quick: 1.0,
                };
                assert_eq!(pull_trigger(weapon, &mut gun, pull), None);
                assert!(!gun.firing);
            }
        }
    }
}
