//! What weapons are good at, for choosing targets and distances.

use core_sim::combat::aim::{best_distance, effective_range};
use core_sim::prelude::*;

/// Distances of one weapon on one shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// Farthest sensible shot.
    pub far: f32,
    /// The distance one wants to fight at.
    pub best: f32,
}

pub fn reach(weapon: PrimaryWeapon, shell: Shell) -> Reach {
    let tank = shell.class() == VehicleClass::Tank;
    // Long shots with flying or scattering weapons only waste heat.
    let sensible = match weapon {
        PrimaryWeapon::NailGatling => 115.0,
        PrimaryWeapon::Mortar if tank => 210.0,
        PrimaryWeapon::Mortar => 130.0,
        PrimaryWeapon::SawLauncher => 120.0,
        PrimaryWeapon::Torch => 23.0,
        PrimaryWeapon::RailZapper => 330.0,
    };
    let far = effective_range(weapon, shell).min(sensible);
    let best = if tank && weapon == PrimaryWeapon::Mortar {
        95.0
    } else {
        best_distance(weapon)
    };
    Reach {
        far,
        best: best.min(far * 0.8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_wants_to_be_in_its_own_range() {
        for shell in Shell::ALL {
            for weapon in PrimaryWeapon::ALL {
                let reach = reach(weapon, shell);
                assert!(reach.best < reach.far && reach.best > 8.0, "{weapon:?}");
            }
        }
    }
}
