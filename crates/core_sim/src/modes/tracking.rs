//! Watches how everybody drives, for the statistics and the less serious awards.

use super::book::SeatBook;
use super::state::{Combatant, MatchPhase, MatchState, Score};
use super::stats::SeatStats;
use crate::combat::Health;
use crate::surface::GroundSurface;
use crate::units::TICK;
use crate::vehicle::{Vehicle, VehicleState, Wheels};
use avian3d::prelude::*;
use bevy::prelude::*;

/// A longer step than this in one tick was no driving.
const JUMP: f32 = 6.0;
/// Wheels leave the ground on every bump. Only what lasts longer than this is air time.
const BUMP: f32 = 0.15;
/// Slower than this is standing still.
const STANDING: f32 = 1.0;

/// Whether a car lies on its roof or side.
pub(super) fn is_tipped(rotation: Quat, velocity: Vec3) -> bool {
    (rotation * Vec3::Y).y < 0.35 && velocity.length() < 12.0
}

pub(super) fn track_cars(
    state: Res<MatchState>,
    cars: Query<(
        &Vehicle,
        &Position,
        &Rotation,
        &LinearVelocity,
        &VehicleState,
        &Wheels,
        &Health,
    )>,
    mut seats: Query<(&Combatant, &Score, &mut SeatStats, &mut SeatBook)>,
) {
    let live = state.phase == MatchPhase::Live;
    for (seat, score, mut stats, mut book) in &mut seats {
        let car = cars
            .iter()
            .find(|c| c.0.slot == seat.slot && c.6.alive() && live && score.finish == 0);
        let Some((_, position, rotation, velocity, motion, wheels, _)) = car else {
            book.last_pos = None;
            continue;
        };
        let here = position.0;
        let speed = velocity.length();
        let tipped = is_tipped(rotation.0, velocity.0);
        if let Some(step) = book.last_pos.map(|from| from.distance(here))
            && step < JUMP
        {
            stats.distance += step;
            let on_carpet = wheels
                .each
                .iter()
                .any(|w| w.contact && w.surface == GroundSurface::Carpet);
            if on_carpet {
                stats.carpet += step;
            }
        }
        book.last_pos = Some(here);
        if motion.grounded > 0 {
            stats.top_speed = stats.top_speed.max(speed);
        }

        if motion.grounded == 0 && !tipped {
            book.airborne += TICK;
            if book.airborne > BUMP {
                stats.air_time += TICK;
                stats.longest_air = stats.longest_air.max(book.airborne);
            }
        } else {
            book.airborne = 0.0;
        }
        if speed < STANDING {
            book.idle += TICK;
            stats.longest_nap = stats.longest_nap.max(book.idle);
        } else {
            book.idle = 0.0;
        }
        if tipped {
            stats.upside_down += TICK;
        }
        if score.wrong_way {
            stats.wrong_way += TICK;
        }
    }
}
