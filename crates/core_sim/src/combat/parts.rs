//! Which part of a vehicle a hit lands on, and what it means to lose it.
//!
//! | Lost | Consequence |
//! | :-- | :-- |
//! | bumper, hood, topside, side | hits there do more damage; the item bolted to it goes with it |
//! | hub | its wheels run flat |
//! | main weapon, tactical item | gone until the next repair |

use super::tuning::*;
use super::types::{PartId, Parts, Status};
use crate::fx::FxCue;
use crate::loadout::{Drivetrain, Loadout, SecondaryWeapon};
use crate::vehicle::Vehicle;
use bevy::prelude::*;
use smallvec::SmallVec;

/// The body part nearest to a hit, in vehicle space.
pub fn part_at(vehicle: &Vehicle, local: Vec3) -> PartId {
    let spec = vehicle.spec();
    let half = spec.size / 2.0;
    let (x, y, z) = (local.x / half.x, local.y / spec.size.y, local.z / half.z);
    if y < 0.36 && x.abs() > 0.55 && z.abs() < 0.9 {
        return PartId::hub_at(local);
    }
    if z < -0.78 {
        return PartId::FrontBumper;
    }
    if z > 0.78 {
        return PartId::RearBumper;
    }
    if y > 0.8 {
        return if z < -0.3 {
            PartId::Hood
        } else {
            PartId::Topside
        };
    }
    if x.abs() > 0.62 {
        return if x < 0.0 {
            PartId::SideLeft
        } else {
            PartId::SideRight
        };
    }
    if z < -0.25 {
        PartId::Hood
    } else {
        PartId::Topside
    }
}

/// The same with the weapons: a hit close to a mounted weapon that is still there hits the weapon.
pub fn part_hit(vehicle: &Vehicle, item: SecondaryWeapon, parts: &Parts, local: Vec3) -> PartId {
    let spec = vehicle.spec();
    let from_gun = local - spec.primary_mount;
    let gun_height = -0.3 * spec.mount_scale..1.2 * spec.mount_scale;
    if !parts.is_lost(PartId::Primary)
        && from_gun.xz().length() < 1.1 * spec.mount_scale
        && gun_height.contains(&from_gun.y)
    {
        return PartId::Primary;
    }
    let from_item = local - item.mount(vehicle.shell);
    if !parts.is_lost(PartId::Secondary) && from_item.length() < 0.9 * spec.mount_scale {
        return PartId::Secondary;
    }
    part_at(vehicle, local)
}

/// How a hit is shared out: a nail dents one part, an explosion also its neighbours.
pub fn dents(
    vehicle: &Vehicle,
    item: SecondaryWeapon,
    parts: &Parts,
    local: Vec3,
    blast: bool,
) -> SmallVec<[(PartId, f32); 4]> {
    let main = part_hit(vehicle, item, parts, local);
    let mut shares = SmallVec::new();
    if !blast {
        shares.push((main, 1.0));
        return shares;
    }
    shares.push((main, BLAST_DENT_MAIN));
    // Step along the body in the three directions to find what is next to it.
    let step = vehicle.spec().size * 0.28;
    let inward = Vec3::new(-local.x.signum(), 1.0, -local.z.signum());
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let near = part_at(vehicle, local + axis * step * inward);
        if shares.iter().all(|(p, _)| *p != near) {
            shares.push((near, BLAST_DENT_NEXT));
        }
    }
    shares
}

/// Hit points of a part, as a share of the vehicle's.
pub fn toughness(part: PartId, item: SecondaryWeapon) -> f32 {
    match part {
        // The blade is made for being driven into things.
        PartId::Secondary if item == SecondaryWeapon::RamPlow => PLOW_TOUGHNESS,
        PartId::Primary | PartId::Secondary => WEAPON_TOUGHNESS,
        p if p.is_hub() => HUB_TOUGHNESS,
        _ => PART_TOUGHNESS,
    }
}

/// Damage multiplier for a hit on this part: the armour under it lies bare as it dents away.
pub fn exposure(parts: &Parts, part: PartId) -> f32 {
    1.0 + PART_EXPOSURE * (1.0 - parts.get(part))
}

/// The body part a tactical item is bolted to.
pub fn mount_part(item: SecondaryWeapon) -> PartId {
    match item {
        SecondaryWeapon::EmpShock | SecondaryWeapon::RamPlow => PartId::FrontBumper,
        SecondaryWeapon::HomingMissiles => PartId::Topside,
        SecondaryWeapon::CapMines
        | SecondaryWeapon::GlueDispenser
        | SecondaryWeapon::OilDispenser
        | SecondaryWeapon::SentryTrailer => PartId::RearBumper,
    }
}

/// Condition of the main weapon: 1 = new, 0 = shot off. Worn weapons scatter and fire slower.
pub fn primary_condition(parts: &Parts) -> f32 {
    if parts.is_lost(PartId::Primary) {
        0.0
    } else {
        parts.get(PartId::Primary)
    }
}

/// Whether the tactical item is still on the car.
pub fn secondary_works(parts: &Parts) -> bool {
    !parts.is_lost(PartId::Secondary)
}

/// Whether this build carries a plow.
pub fn has_plow(loadout: &Loadout) -> bool {
    loadout.secondary == SecondaryWeapon::RamPlow
}

/// Whether this vehicle has tyres that can go flat.
pub fn has_tyres(drivetrain: Drivetrain) -> bool {
    matches!(drivetrain, Drivetrain::Slick | Drivetrain::Knobby)
}

/// Lets the air out of one more tyre at this hub.
pub fn pop_tyre(
    vehicle: &Vehicle,
    hub: PartId,
    status: &mut Status,
    point: Vec3,
    fx: &mut MessageWriter<FxCue>,
) {
    let wheels = vehicle.spec().wheels.iter().enumerate();
    let whole = wheels
        .filter(|(_, w)| PartId::hub_at(w.pos) == hub)
        .find(|(i, _)| !status.is_popped(*i));
    if let Some((index, _)) = whole {
        status.popped |= 1 << index as u16;
        fx.write(FxCue::TirePopped {
            slot: vehicle.slot,
            wheel: index as u8,
            point,
        });
    }
}

/// Takes a part off with everything that hangs on it.
pub fn lose_part(
    part: PartId,
    vehicle: &Vehicle,
    loadout: &Loadout,
    parts: &mut Parts,
    status: &mut Status,
    point: Vec3,
    velocity: Vec3,
    fx: &mut MessageWriter<FxCue>,
) {
    parts.lose(part);
    fx.write(FxCue::PartLost {
        slot: vehicle.slot,
        part,
        point,
        velocity,
    });
    if part == mount_part(loadout.secondary) && !parts.is_lost(PartId::Secondary) {
        parts.lose(PartId::Secondary);
        fx.write(FxCue::PartLost {
            slot: vehicle.slot,
            part: PartId::Secondary,
            point,
            velocity: velocity * 0.8 + Vec3::Y * 4.0,
        });
    }
    if part.is_hub() && has_tyres(loadout.drivetrain) {
        // Every wheel that hangs on it: the rear hubs of the trucks carry two each. Once none is
        // whole there any more, this does nothing.
        for _ in 0..vehicle.spec().wheels.len() {
            pop_tyre(vehicle, part, status, point, fx);
        }
    }
}

/// Bolts everything back on and pumps up the tyres.
pub fn repair_parts(parts: &mut Parts, status: &mut Status) {
    *parts = Parts::default();
    status.popped = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    fn car(shell: Shell) -> Vehicle {
        Vehicle {
            slot: Default::default(),
            shell,
        }
    }

    #[test]
    fn every_part_of_every_shell_can_be_hit() {
        for shell in Shell::ALL {
            let vehicle = car(shell);
            let parts = Parts::default();
            let half = shell.spec().size / 2.0;
            let mut found = std::collections::HashSet::new();
            // Shots from all around land on the skin of the box.
            for x in -10..=10 {
                for y in 0..=10 {
                    for z in -10..=10 {
                        let on_skin = x == -10 || x == 10 || z == -10 || z == 10 || y == 10;
                        if !on_skin {
                            continue;
                        }
                        let local = Vec3::new(x as f32, y as f32 * 2.0, z as f32) / 10.0 * half;
                        for item in SecondaryWeapon::ALL {
                            found.insert(part_hit(&vehicle, item, &parts, local));
                        }
                    }
                }
            }
            for part in PartId::ALL {
                // The gun of a low car sits above its box and is hit through the roof.
                if part != PartId::Secondary {
                    assert!(found.contains(&part), "{}: {part:?}", shell.spec().name);
                }
            }
        }
    }

    #[test]
    fn a_hit_next_to_the_gun_hits_the_gun_while_it_is_there() {
        let vehicle = car(Shell::Brickhouse);
        let mut parts = Parts::default();
        let gun = Shell::Brickhouse.spec().primary_mount;
        let hit = |parts: &Parts| part_hit(&vehicle, SecondaryWeapon::CapMines, parts, gun);
        assert_eq!(hit(&parts), PartId::Primary);
        parts.lose(PartId::Primary);
        assert_eq!(hit(&parts), PartId::Topside);
    }

    #[test]
    fn explosions_dent_the_neighbours() {
        let vehicle = car(Shell::Longhaul);
        let nose = Vec3::new(0.4, 1.5, -5.4);
        let dent = |blast| {
            dents(
                &vehicle,
                SecondaryWeapon::HomingMissiles,
                &Parts::default(),
                nose,
                blast,
            )
        };
        assert_eq!(dent(false).len(), 1);
        assert!(dent(true).len() >= 2);
        assert_eq!(dent(true)[0].0, PartId::FrontBumper);
    }

    #[test]
    fn dented_parts_leave_the_armour_thinner() {
        let mut parts = Parts::default();
        assert_eq!(exposure(&parts, PartId::Hood), 1.0);
        parts.lose(PartId::Hood);
        assert!(exposure(&parts, PartId::Hood) > 1.2);
    }
}
