//! How the person at this computer likes the cars to drive.
//!
//! Everything is a multiplier on numbers that were tuned to go together, so 1 is always the game as it
//! is meant to be. It holds for every car in the match, bots included: otherwise the sliders would be a
//! way to cheat, and a bot that is twice as fast is no fun either. Online everybody has to drive by the
//! same rules, so there the client leaves it alone.

use crate::loadout::Loadout;
use crate::stats::VehicleStats;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Resource, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
pub struct Feel {
    /// Top speed, pull and boost.
    pub speed: f32,
    /// How well the tyres hold.
    pub grip: f32,
    /// How fast a car turns, and how quickly the wheels follow the keys.
    pub steering: f32,
    /// How heavily the cars sit on the ground and come back down to it.
    pub weight: f32,
    /// How much crashes, shots and blasts throw them around. 0 = not at all.
    pub bounce: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            speed: 1.0,
            grip: 1.0,
            steering: 1.0,
            weight: 1.0,
            bounce: 1.0,
        }
    }
}

impl Feel {
    /// The numbers of a build, the way this person likes them.
    pub fn fit(&self, stats: VehicleStats) -> VehicleStats {
        // Turning keeps up with the speed, or a quicker car would need twice the room.
        let turn = self.steering * self.speed.sqrt();
        VehicleStats {
            top_speed: stats.top_speed * self.speed,
            acceleration: stats.acceleration * self.speed,
            drive_force: stats.drive_force * self.speed,
            boost_thrust: stats.boost_thrust * self.speed,
            braking: stats.braking * self.speed,
            grip: stats.grip * self.grip,
            steer: if stats.drive == crate::shells::DriveKind::Wheeled {
                stats.steer
            } else {
                stats.steer * turn
            },
            turn: stats.turn.map(|rate| rate * turn),
            tight: stats.tight * turn,
            quick: stats.quick * self.steering,
            weight: stats.weight * self.weight,
            bounce: stats.bounce * self.bounce,
            ..stats
        }
    }
}

/// Every car that appears gets it, and all of them when a slider moves.
fn fit_cars(feel: Res<Feel>, mut cars: Query<(&Loadout, &mut VehicleStats)>) {
    let usual = *feel == Feel::default();
    let moved = feel.is_changed() && !(feel.is_added() && usual);
    if usual && !moved {
        return;
    }
    for (loadout, mut stats) in &mut cars {
        if moved || stats.is_added() {
            *stats = feel.fit(VehicleStats::from_loadout(loadout));
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<Feel>()
        .init_resource::<Feel>()
        .add_systems(
            FixedUpdate,
            fit_cars
                .after(crate::schedule::SimSet::Flow)
                .before(crate::schedule::SimSet::Status),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::Shell;

    #[test]
    fn one_changes_nothing() {
        for shell in Shell::ALL {
            let stats = VehicleStats::from_loadout(&Loadout::stock(shell));
            assert_eq!(Feel::default().fit(stats), stats, "{shell:?}");
        }
    }

    #[test]
    fn each_slider_does_what_it_says() {
        let stats = VehicleStats::from_loadout(&Loadout::stock(Shell::Brickhouse));
        let fast = Feel {
            speed: 1.3,
            ..default()
        }
        .fit(stats);
        assert!(fast.top_speed > stats.top_speed && fast.acceleration > stats.acceleration);
        assert_eq!(fast.weight, stats.weight);
        let calm = Feel {
            steering: 0.7,
            bounce: 0.0,
            ..default()
        }
        .fit(stats);
        assert!(calm.turn[0] < stats.turn[0] && calm.quick < stats.quick);
        assert_eq!((calm.bounce, calm.top_speed), (0.0, stats.top_speed));
    }
}
