//! A car that was pressed flat: for as long as something heavy stands on it, it is pinned and
//! loses hit points.

use super::roster::Roster;
use super::status::on_the_beat;
use super::tuning::*;
use super::types::*;
use crate::modes::Ghost;
use crate::stats::VehicleStats;
use crate::vehicle::{SlotId, Vehicle};
use avian3d::prelude::*;
use bevy::prelude::*;

type Flattened<'a> = (
    Entity,
    &'a Vehicle,
    &'a VehicleStats,
    &'a Position,
    &'a Rotation,
    &'a mut LinearVelocity,
    &'a Health,
    &'a mut Status,
);

/// What the weight on a flattened car takes off it per second, by how many times heavier it is.
fn stomp_dps(ratio: f32) -> f32 {
    STOMP_DPS * (ratio / STOMP_RATIO).min(STOMP_CAP)
}

/// A car pressed flat lies under whoever rolls over it: other cars pass over it (see
/// `vehicle::trample`), it is pinned and takes damage for as long as the weight is on it, then
/// springs back.
pub fn hold_flat(
    time: Res<Time>,
    roster: Roster,
    mut cars: Query<Flattened, Without<Ghost>>,
    mut damage: MessageWriter<DealDamage>,
) {
    let pulse = on_the_beat(&time, STOMP_PULSE);
    let heavies: Vec<(SlotId, f32, Vec3, Quat, Vec3)> = cars
        .iter()
        .filter(|c| c.6.alive() && c.7.squash < FLAT_FROM)
        .map(|(_, v, stats, at, turn, ..)| (v.slot, stats.mass, at.0, turn.0, v.spec().size / 2.0))
        .collect();
    for (entity, vehicle, stats, at, turn, mut velocity, health, mut status) in &mut cars {
        let flat = status.squash >= FLAT_FROM && health.alive();
        if flat {
            let half = vehicle.spec().size / 2.0;
            let on_top = heavies.iter().find(|(slot, mass, over, heading, size)| {
                *slot != vehicle.slot
                    && *mass / stats.mass >= CRUSH_RATIO
                    // A friend who parks on top does not hold him down.
                    && roster.can_hurt(Some(*slot), vehicle.slot)
                    && overlaps((at.0, turn.0, half), (*over, *heading, *size))
            });
            if let Some((by, mass, over, ..)) = on_top {
                status.squash = 1.0;
                velocity.0 *= PINNED_DRAG;
                if pulse {
                    damage.write(DealDamage {
                        target: entity,
                        from: Some(*by),
                        source: DamageSource::Crush,
                        amount: stomp_dps(mass / stats.mass) * STOMP_PULSE,
                        point: at.0 + Vec3::Y * half.y * 1.8 + (over - at.0) * 0.1,
                        direction: Vec3::NEG_Y,
                    });
                }
            }
        }
    }
}

/// Whether two boxes standing on their positions share ground, seen from above, and are at about
/// the same height.
fn overlaps(a: (Vec3, Quat, Vec3), b: (Vec3, Quat, Vec3)) -> bool {
    if (a.0.y - b.0.y).abs() > a.2.y + b.2.y {
        return false;
    }
    let offset = (b.0 - a.0).xz();
    // Separating axes: the length and width of both boxes.
    let axes = |turn: Quat| [(turn * Vec3::X).xz(), (turn * Vec3::Z).xz()];
    let reach = |turn: Quat, half: Vec3, axis: Vec2| {
        let [x, z] = axes(turn);
        half.x * x.dot(axis).abs() + half.z * z.dot(axis).abs()
    };
    axes(a.1).into_iter().chain(axes(b.1)).all(|axis| {
        let axis = axis.normalize_or_zero();
        offset.dot(axis).abs() < reach(a.1, a.2, axis) + reach(b.1, b.2, axis)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::Loadout;
    use crate::shells::Shell;

    #[test]
    fn more_weight_on_a_flattened_car_does_more() {
        let mass = |shell| VehicleStats::from_loadout(&Loadout::stock(shell)).mass;
        let ratio = |by, on| mass(by) / mass(on);
        let on_buggy = stomp_dps(ratio(Shell::Thimble, Shell::Dustmite));
        let on_street = stomp_dps(ratio(Shell::Thimble, Shell::Brickhouse));
        let by_crawler = stomp_dps(ratio(Shell::BigGulch, Shell::Dustmite));
        assert!(on_buggy > on_street && on_street > by_crawler);
        assert!(by_crawler > STOMP_DPS * 0.6, "{by_crawler}");
        assert_eq!(on_buggy, STOMP_DPS * STOMP_CAP);
    }

    #[test]
    fn boxes_overlap_when_they_should() {
        let half = Vec3::new(2.0, 1.0, 4.0);
        let here = (Vec3::ZERO, Quat::IDENTITY, half);
        let at =
            |x: f32, z: f32, turn: f32| (Vec3::new(x, 0.0, z), Quat::from_rotation_y(turn), half);
        assert!(overlaps(here, at(3.0, 0.0, 0.0)));
        assert!(!overlaps(here, at(4.5, 0.0, 0.0)));
        // Turned across, it reaches further to the side.
        assert!(overlaps(here, at(5.0, 0.0, std::f32::consts::FRAC_PI_2)));
        assert!(!overlaps(here, (Vec3::Y * 9.0, Quat::IDENTITY, half)));
    }
}
